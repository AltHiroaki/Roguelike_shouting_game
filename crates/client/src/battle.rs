//! 対戦1回分。相手がCPUでもオンラインでも、画面側からは同じように扱う。

use arena_core::bot::{Bot, Level};
use arena_core::consts::*;
use arena_core::{Ability, Event, Input, MapKind, Phase, Sim};
use arena_net::{EndReason, Online, Status};
use macroquad::prelude::*;

use crate::arena_view::{ability_color, draw_hud, draw_scene, ArenaView, Scene};
use crate::controls::{Controls, Targets};
use crate::fx::Fx;
use crate::gfx::{alpha, palette, Align, Gfx, W};
use crate::platform::{self, NetStatus};
use crate::ui::{Look, Pointers, Ui};

const TICK: f32 = 1.0 / TICK_RATE as f32;

enum Opponent {
    Cpu { sim: Box<Sim>, bot: Bot },
    Online(Box<Online>),
}

pub enum Outcome {
    Continue,
    ToTitle,
}

pub struct Battle {
    opponent: Opponent,
    controls: Controls,
    fx: Fx,
    acc: f32,
    choice: u8,
    rematch: bool,
    menu: bool,
    foe_offset: Vec2,
    level: Option<Level>,
}

impl Battle {
    pub fn vs_cpu(map: MapKind, level: Level) -> Battle {
        let seed = platform::random_seed();
        let sim = Box::new(Sim::new(map, seed));
        Battle::new(Opponent::Cpu { sim, bot: Bot::new(1, level, seed ^ 0xB07) }, 0, Some(level))
    }
    pub fn online(o: Online) -> Battle {
        let slot = o.session().map_or(0, |s| s.local_slot());
        Battle::new(Opponent::Online(Box::new(o)), slot, None)
    }
    fn new(opponent: Opponent, slot: usize, level: Option<Level>) -> Battle {
        Battle {
            opponent,
            controls: Controls::new(if slot == 0 { 0.0 } else { std::f32::consts::PI }),
            fx: Fx::default(),
            acc: 0.0,
            choice: 0,
            rematch: false,
            menu: false,
            foe_offset: Vec2::ZERO,
            level,
        }
    }

    fn sim(&self) -> &Sim {
        match &self.opponent {
            Opponent::Cpu { sim, .. } => sim,
            Opponent::Online(o) => o.session().expect("対戦の開始後に作られる").sim(),
        }
    }
    fn me(&self) -> usize {
        match &self.opponent {
            Opponent::Cpu { .. } => 0,
            Opponent::Online(o) => o.session().map_or(0, |s| s.local_slot()),
        }
    }
    fn scene(&self) -> Scene<'_> {
        Scene {
            sim: self.sim(),
            me: self.me(),
            t: (self.acc / TICK).clamp(0.0, 1.0),
            foe_offset: self.foe_offset,
            spectating: false,
        }
    }

    pub fn frame(&mut self, g: &Gfx, p: &Pointers) -> Outcome {
        let now = platform::now_ms();
        if let Opponent::Online(o) = &mut self.opponent {
            while let Some(d) = platform::net_recv() {
                o.receive(&d, now);
            }
        }
        self.controls.collect(g, p);
        self.run_ticks(p, now);
        self.fx.update(get_frame_time());
        self.draw(g, p, now)
    }

    fn run_ticks(&mut self, p: &Pointers, now: f64) {
        let pace = match &self.opponent {
            // CPU対戦では、メニューを開いている間は止める
            Opponent::Cpu { .. } if self.menu => return,
            Opponent::Cpu { .. } => 1.0,
            Opponent::Online(o) => o.pace(),
        };
        // 長く止まった後に一気に進めると操作できないので、追いかける量を制限する
        self.acc = (self.acc + get_frame_time() * pace).min(TICK * 6.0);
        while self.acc >= TICK {
            self.acc -= TICK;
            let input = self.next_input(p);
            self.tick(input, now);
        }
    }

    fn next_input(&mut self, p: &Pointers) -> Input {
        let view = ArenaView::full();
        let (me, phase) = (self.me(), self.sim().phase);
        let scene = self.scene();
        let foe = &scene.sim.players[1 - me];
        let targets = Targets {
            me: view.at(scene.pos_of(me)),
            foe: (foe.invisible == 0).then(|| view.at(scene.pos_of(1 - me))),
        };
        let player = scene.sim.players[me];
        let mut input = self.controls.sample(p, &player, &targets);
        if self.menu {
            input.buttons = 0;
        }
        match phase {
            Phase::Select { loser, .. } if loser as usize == me => input.choice = self.choice,
            _ => self.choice = 0,
        }
        if matches!(phase, Phase::MatchOver { .. }) {
            input.set(Input::REMATCH, self.rematch);
        } else {
            self.rematch = false;
        }
        input
    }

    fn tick(&mut self, input: Input, now: f64) {
        let me = self.me();
        let old = self.sim().players[1 - me].pos;
        let events: Vec<Event> = match &mut self.opponent {
            Opponent::Cpu { sim, bot } => {
                let theirs = bot.think(sim);
                sim.step([input, theirs]);
                sim.events.clone()
            }
            Opponent::Online(o) => {
                let events = o.tick(input, now);
                for d in o.drain_outbox() {
                    platform::net_send(&d);
                }
                events
            }
        };

        let sim = self.sim();
        let foe = &sim.players[1 - me];
        let jump = vec2(old.x - foe.prev.x, old.y - foe.prev.y);
        let playing = sim.phase == Phase::Playing;
        self.foe_offset = (self.foe_offset + jump) * 0.8;
        if !playing || self.foe_offset.length() > 120.0 {
            self.foe_offset = Vec2::ZERO;
        }
        let mut fx = std::mem::take(&mut self.fx);
        for e in &events {
            fx.on_event(e, me as u8, self.sim());
        }
        self.fx = fx;
    }

    fn draw(&mut self, g: &Gfx, p: &Pointers, now: f64) -> Outcome {
        let ui = Ui { g, p };
        let me = self.me();
        let mut view = ArenaView::full();
        view.origin += self.fx.shake_offset();
        draw_scene(g, &view, &self.scene(), &self.fx);
        let mut names = ["相手"; 2];
        names[me] = "あなた";
        if let Some(l) = self.level {
            names[1 - me] = match l {
                Level::Easy => "CPU よわい",
                Level::Normal => "CPU ふつう",
                Level::Hard => "CPU つよい",
            };
        }
        draw_hud(g, &self.scene(), names);
        self.draw_link(g, now);

        let phase = self.sim().phase;
        if matches!(phase, Phase::Playing | Phase::Countdown) && !self.menu {
            self.controls.draw(g, p, &self.sim().players[me]);
        }

        if let Opponent::Online(o) = &self.opponent {
            let reason = match o.status() {
                Status::Ended(r) => Some(r),
                _ if platform::net_status() != NetStatus::Open => Some(EndReason::PeerLeft),
                _ => None,
            };
            if let Some(r) = reason {
                return self.draw_ended(&ui, r);
            }
        }

        match phase {
            Phase::Countdown => {
                let left = COUNTDOWN.saturating_sub(self.sim().phase_time) / 30 + 1;
                g.title(&left.min(3).to_string(), vec2(W / 2.0, 330.0), 150.0, palette::YELLOW, Align::Center);
                let side = if me == 0 { "左上" } else { "右下" };
                g.text(&format!("あなたは{side}からスタート"), vec2(W / 2.0, 400.0), 26.0, palette::TEXT, Align::Center);
            }
            Phase::Playing => {
                if self.sim().phase_time < 40 {
                    g.title("FIGHT!", vec2(W / 2.0, 330.0), 110.0, palette::WALL, Align::Center);
                }
            }
            Phase::RoundEnd { winner } => {
                let (s, c) = match winner {
                    None => ("相打ち! やり直し", palette::TEXT),
                    Some(w) if w as usize == me => ("ラウンド勝利!", palette::YELLOW),
                    Some(_) => ("ラウンド敗北…", palette::FOE),
                };
                g.fill(Rect::new(g.view.x, 252.0, g.view.w, 112.0), Color::new(0.02, 0.03, 0.06, 0.7));
                g.text(s, vec2(W / 2.0, 330.0), 64.0, c, Align::Center);
            }
            Phase::Select { loser, offers } => self.draw_select(&ui, loser as usize == me, offers),
            Phase::MatchOver { winner } => {
                if self.draw_result(&ui, winner as usize == me) {
                    return self.quit();
                }
            }
        }
        if self.draw_menu(&ui) {
            return self.quit();
        }
        Outcome::Continue
    }

    fn quit(&mut self) -> Outcome {
        if let Opponent::Online(o) = &mut self.opponent {
            o.leave();
            for d in o.drain_outbox() {
                platform::net_send(&d);
            }
            platform::net_close();
        }
        Outcome::ToTitle
    }

    /// 中央上部に通信状態を出す
    fn draw_link(&self, g: &Gfx, now: f64) {
        let Opponent::Online(o) = &self.opponent else { return };
        if o.desynced {
            g.text("同期ずれ", vec2(W / 2.0, 62.0), 16.0, palette::FOE, Align::Center);
        } else if let Some(ms) = o.rtt_ms() {
            let c = match ms as u32 {
                0..=80 => palette::GREEN,
                81..=160 => palette::YELLOW,
                _ => palette::FOE,
            };
            g.title(&format!("{ms:.0} ms"), vec2(W / 2.0, 62.0), 16.0, c, Align::Center);
        }
        if o.is_unstable(now) {
            g.text("相手の通信を待っています…", vec2(W / 2.0, 130.0), 30.0, palette::YELLOW, Align::Center);
        }
    }

    fn draw_select(&mut self, ui: &Ui, mine: bool, offers: [Ability; 3]) {
        let g = ui.g;
        let time = self.sim().phase_time;
        g.shade(0.78);
        let left = SELECT_LIMIT.saturating_sub(time) as u32 / TICK_RATE + 1;
        if !mine {
            g.text("ラウンド勝利!", vec2(W / 2.0, 290.0), 54.0, palette::YELLOW, Align::Center);
            let s = format!("相手が能力を選んでいます… 残り{left}秒");
            g.text(&s, vec2(W / 2.0, 370.0), 30.0, palette::TEXT, Align::Center);
            return;
        }
        g.text("能力を1つ選んで逆転しよう", vec2(W / 2.0, 100.0), 42.0, palette::TEXT, Align::Center);
        g.text(&format!("残り{left}秒"), vec2(W / 2.0, 142.0), 24.0, palette::DIM, Align::Center);
        let keys = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3];
        for (i, a) in offers.into_iter().enumerate() {
            let (w, gap) = (372.0, 24.0);
            let r = Rect::new((W - w * 3.0 - gap * 2.0) / 2.0 + i as f32 * (w + gap), 172.0, w, 500.0);
            let picked = self.choice as usize == i + 1;
            let hit = ui.panel_button(r, if picked { Look::Selected } else { Look::Normal });
            draw_card(g, r, a);
            // 撃ち合いの勢いで押してしまうのを防ぐため、出た直後は受け付けない
            if (hit || is_key_pressed(keys[i])) && time > 25 && self.choice == 0 {
                self.choice = i as u8 + 1;
            }
        }
    }

    /// 結果画面。タイトルへ戻るなら`true`
    fn draw_result(&mut self, ui: &Ui, won: bool) -> bool {
        let g = ui.g;
        g.shade(0.78);
        let (big, c, s) = if won {
            ("VICTORY", palette::YELLOW, "完全勝利! おめでとう!")
        } else {
            ("DEFEAT", palette::DIM, "完全敗北… ドンマイ!")
        };
        g.title(big, vec2(W / 2.0, 260.0), 130.0, c, Align::Center);
        g.text(s, vec2(W / 2.0, 330.0), 34.0, palette::TEXT, Align::Center);
        let sim = self.sim();
        let score = format!("{} - {}", sim.players[self.me()].wins, sim.players[1 - self.me()].wins);
        g.title(&score, vec2(W / 2.0, 390.0), 44.0, palette::TEXT, Align::Center);

        let again = Rect::new(W / 2.0 - 340.0, 450.0, 320.0, 90.0);
        if self.rematch {
            ui.button(again, "相手の返事待ち…", 28.0, Look::Disabled);
        } else if ui.button(again, "もう一度戦う", 32.0, Look::Primary) {
            self.rematch = true;
        }
        if self.level.is_none() && !self.rematch && self.sim().wants_rematch(1 - self.me()) {
            g.text("相手が再戦を希望しています!", vec2(W / 2.0, 590.0), 28.0, palette::YELLOW, Align::Center);
        }
        ui.button(Rect::new(W / 2.0 + 20.0, 450.0, 320.0, 90.0), "タイトルへ", 32.0, Look::Normal)
    }

    fn draw_ended(&mut self, ui: &Ui, r: EndReason) -> Outcome {
        let g = ui.g;
        g.shade(0.8);
        let s = match r {
            EndReason::PeerLeft => "相手が退出しました",
            EndReason::Timeout => "相手との通信が切れました",
            EndReason::VersionMismatch => "ゲームの版が相手と違います",
        };
        g.text(s, vec2(W / 2.0, 320.0), 46.0, palette::TEXT, Align::Center);
        if ui.button(Rect::new(W / 2.0 - 170.0, 400.0, 340.0, 90.0), "タイトルへ", 32.0, Look::Primary) {
            return self.quit();
        }
        Outcome::Continue
    }

    /// 上部中央のメニュー。対戦をやめるなら`true`
    fn draw_menu(&mut self, ui: &Ui) -> bool {
        let g = ui.g;
        if is_key_pressed(KeyCode::Escape) {
            self.menu = !self.menu;
        }
        if !self.menu {
            let r = Rect::new(W / 2.0 - 40.0, 8.0, 80.0, 36.0);
            if ui.panel_button(r, Look::Normal) {
                self.menu = true;
            }
            for i in 0..3 {
                draw_rectangle(W / 2.0 - 14.0, 17.0 + i as f32 * 8.0, 28.0, 3.0, palette::TEXT);
            }
            return false;
        }
        g.shade(0.75);
        let online = self.level.is_none();
        g.text("メニュー", vec2(W / 2.0, 180.0), 46.0, palette::TEXT, Align::Center);
        if online {
            g.text("オンライン対戦は止まりません", vec2(W / 2.0, 222.0), 22.0, palette::DIM, Align::Center);
        }
        let row = |i: f32| Rect::new(W / 2.0 - 190.0, 250.0 + i * 100.0, 380.0, 80.0);
        if ui.button(row(0.0), "対戦に戻る", 30.0, Look::Primary) {
            self.menu = false;
        }
        let muted = platform::muted();
        if ui.button(row(1.0), if muted { "効果音: オフ" } else { "効果音: オン" }, 30.0, Look::Normal) {
            platform::set_muted(!muted);
        }
        ui.button(row(2.0), "対戦をやめる", 30.0, Look::Normal)
    }
}

pub fn draw_card(g: &Gfx, r: Rect, a: Ability) {
    let info = a.info();
    let c = ability_color(a);
    let cx = r.x + r.w / 2.0;
    let pad = 24.0;
    let w = r.w - pad * 2.0;
    g.fill(Rect::new(r.x, r.y, r.w, 8.0), c);
    g.text(info.category.name(), vec2(cx, r.y + 44.0), 20.0, c, Align::Center);
    g.text(info.title, vec2(cx, r.y + 98.0), 42.0, palette::TEXT, Align::Center);
    g.title(info.name, vec2(cx, r.y + 130.0), 22.0, palette::DIM, Align::Center);
    draw_rectangle(r.x + pad, r.y + 150.0, w, 1.5, alpha(palette::LINE, 0.8));
    let mut y = r.y + 188.0;
    g.text("長所", vec2(r.x + pad, y), 18.0, palette::GOOD, Align::Left);
    y = g.paragraph(info.merit, vec2(r.x + pad + 52.0, y), w - 52.0, 23.0, palette::GOOD, Align::Left) + 6.0;
    g.text("短所", vec2(r.x + pad, y), 18.0, palette::BAD, Align::Left);
    y = g.paragraph(info.demerit, vec2(r.x + pad + 52.0, y), w - 52.0, 23.0, palette::BAD, Align::Left) + 10.0;
    g.paragraph(info.detail, vec2(r.x + pad, y), w, 21.0, palette::TEXT, Align::Left);
}
