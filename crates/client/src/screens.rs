//! 対戦以外の画面。

use arena_core::bot::{Bot, Level};
use arena_core::consts::TICK_RATE;
use arena_core::{Ability, MapKind, Phase, Sim};
use arena_net::{Online, Status};
use macroquad::prelude::*;

use crate::arena_view::{ability_color, draw_map, draw_scene, ArenaView, Scene};
use crate::battle::{Battle, Outcome};
use crate::fx::Fx;
use crate::gfx::{alpha, palette, Align, Gfx, H, W};
use crate::platform::{self, NetStatus};
use crate::ui::{Look, Pointers, Ui};

const ROOM_DIGITS: usize = 6;

enum Screen {
    Title,
    CpuSetup,
    HostSetup,
    Hosting { code: u32, copied: bool, online: Option<Online> },
    JoinCode { digits: String },
    Joining { online: Online },
    Abilities { selected: usize },
    HowTo,
    Battle(Box<Battle>),
}

pub struct App {
    screen: Screen,
    demo: Demo,
    map: MapKind,
    level: Level,
}

impl App {
    pub fn new() -> App {
        let screen = match platform::invited_room() {
            Some(code) => join(code),
            None => Screen::Title,
        };
        App { screen, demo: Demo::new(), map: MapKind::Fortress, level: Level::Normal }
    }

    pub fn wants_cursor(&self) -> bool {
        !matches!(self.screen, Screen::Battle(_))
    }

    pub fn frame(&mut self, g: &Gfx, p: &Pointers) {
        let ui = Ui { g, p };
        if let Screen::Battle(b) = &mut self.screen {
            if matches!(b.frame(g, p), Outcome::ToTitle) {
                self.screen = Screen::Title;
            }
            return;
        }
        self.demo.frame(g);
        g.shade(if matches!(self.screen, Screen::Title) { 0.55 } else { 0.86 });
        let next = match &mut self.screen {
            Screen::Title => title(&ui),
            Screen::CpuSetup => cpu_setup(&ui, &mut self.map, &mut self.level),
            Screen::HostSetup => host_setup(&ui, &mut self.map),
            Screen::Hosting { code, copied, online } => hosting(&ui, *code, copied, online, self.map),
            Screen::JoinCode { digits } => join_code(&ui, digits),
            Screen::Joining { online } => joining(&ui, online),
            Screen::Abilities { selected } => abilities(&ui, selected),
            Screen::HowTo => how_to(&ui),
            Screen::Battle(_) => None,
        };
        if let Some(s) = next {
            self.screen = s;
        }
    }
}

/// タイトルの後ろで流すCPU同士の対戦
struct Demo {
    sim: Sim,
    bots: [Bot; 2],
    fx: Fx,
    acc: f32,
}

impl Demo {
    fn new() -> Demo {
        let seed = platform::random_seed();
        let map = MapKind::ALL[seed as usize % 3];
        let bots = [0, 1].map(|i| Bot::new(i, Level::Hard, seed + i as u64));
        Demo { sim: Sim::new(map, seed), bots, fx: Fx::silent(), acc: 0.0 }
    }
    fn frame(&mut self, g: &Gfx) {
        let tick = 1.0 / TICK_RATE as f32;
        self.acc = (self.acc + get_frame_time()).min(tick * 4.0);
        while self.acc >= tick {
            self.acc -= tick;
            let inputs = [self.bots[0].think(&self.sim), self.bots[1].think(&self.sim)];
            self.sim.step(inputs);
            for e in &self.sim.events {
                self.fx.on_event(e, 0, &self.sim);
            }
        }
        self.fx.update(get_frame_time());
        if matches!(self.sim.phase, Phase::MatchOver { .. }) && self.sim.phase_time > 60 {
            *self = Demo::new();
        }
        let scene = Scene { sim: &self.sim, me: 0, t: self.acc / tick, foe_offset: Vec2::ZERO, spectating: true };
        draw_scene(g, &ArenaView::full(), &scene, &self.fx);
    }
}

fn title(ui: &Ui) -> Option<Screen> {
    let g = ui.g;
    g.title("VECTOR ARENA", vec2(W / 2.0 + 3.0, 195.0), 124.0, alpha(palette::ME, 0.6), Align::Center);
    g.title("VECTOR ARENA", vec2(W / 2.0, 192.0), 124.0, palette::WALL, Align::Center);
    g.text("負けるほど強くなる、1対1の撃ち合い", vec2(W / 2.0, 248.0), 28.0, palette::TEXT, Align::Center);

    let mut next = None;
    if ui.button(Rect::new(W / 2.0 - 330.0, 300.0, 660.0, 96.0), "ひとりで練習 (CPU対戦)", 36.0, Look::Primary) {
        next = Some(Screen::CpuSetup);
    }
    let online = platform::net_status() != NetStatus::Unsupported;
    let look = if online { Look::Normal } else { Look::Disabled };
    if ui.button(Rect::new(W / 2.0 - 330.0, 412.0, 322.0, 96.0), "友達と対戦: 部屋を作る", 27.0, look) {
        next = Some(Screen::HostSetup);
    }
    if ui.button(Rect::new(W / 2.0 + 8.0, 412.0, 322.0, 96.0), "友達と対戦: 部屋に入る", 27.0, look) {
        next = Some(Screen::JoinCode { digits: String::new() });
    }
    let row = |i: f32| Rect::new(W / 2.0 - 330.0 + i * 168.0, 524.0, 156.0, 72.0);
    if ui.button(row(0.0), "遊び方", 24.0, Look::Normal) {
        next = Some(Screen::HowTo);
    }
    if ui.button(row(1.0), "能力図鑑", 24.0, Look::Normal) {
        next = Some(Screen::Abilities { selected: 0 });
    }
    let muted = platform::muted();
    if ui.button(row(2.0), if muted { "音: オフ" } else { "音: オン" }, 24.0, Look::Normal) {
        platform::set_muted(!muted);
    }
    if ui.button(row(3.0), "全画面", 24.0, Look::Normal) {
        platform::toggle_fullscreen();
    }
    if !online {
        g.text("オンライン対戦はブラウザ版で遊べます", vec2(W / 2.0, 640.0), 20.0, palette::DIM, Align::Center);
    }
    g.title(concat!("v", env!("CARGO_PKG_VERSION")), vec2(W - 74.0, H - 24.0), 20.0, palette::DIM, Align::Right);
    next
}

fn map_picker(ui: &Ui, y: f32, map: &mut MapKind) {
    let g = ui.g;
    for (i, m) in MapKind::ALL.into_iter().enumerate() {
        let r = Rect::new(W / 2.0 - 528.0 + i as f32 * 360.0, y, 336.0, 236.0);
        if ui.panel_button(r, if *map == m { Look::Selected } else { Look::Normal }) {
            *map = m;
        }
        let k = 312.0 / arena_core::consts::ARENA_W;
        draw_map(g, m, &ArenaView { origin: vec2(r.x + 12.0, r.y + 12.0), k });
        g.text(m.name(), vec2(r.x + r.w / 2.0, r.y + 222.0), 26.0, palette::TEXT, Align::Center);
    }
}

fn cpu_setup(ui: &Ui, map: &mut MapKind, level: &mut Level) -> Option<Screen> {
    ui.heading("ひとりで練習");
    map_picker(ui, 130.0, map);
    for (i, l) in Level::ALL.into_iter().enumerate() {
        let r = Rect::new(W / 2.0 - 528.0 + i as f32 * 360.0, 400.0, 336.0, 78.0);
        if ui.button(r, &format!("CPU: {}", l.name()), 28.0, if *level == l { Look::Selected } else { Look::Normal }) {
            *level = l;
        }
    }
    if ui.button(Rect::new(W / 2.0 - 230.0, 530.0, 460.0, 100.0), "対戦開始", 38.0, Look::Primary) {
        return Some(Screen::Battle(Box::new(Battle::vs_cpu(*map, *level))));
    }
    ui.back().then_some(Screen::Title)
}

fn host_setup(ui: &Ui, map: &mut MapKind) -> Option<Screen> {
    ui.heading("部屋を作る");
    ui.g.text("マップを選んでください", vec2(W / 2.0, 150.0), 26.0, palette::DIM, Align::Center);
    map_picker(ui, 190.0, map);
    if ui.button(Rect::new(W / 2.0 - 230.0, 490.0, 460.0, 100.0), "部屋を作る", 38.0, Look::Primary) {
        return Some(host());
    }
    ui.back().then_some(Screen::Title)
}

fn host() -> Screen {
    let code = (platform::random_seed() % 900_000) as u32 + 100_000;
    platform::net_host(code);
    Screen::Hosting { code, copied: false, online: None }
}

fn join(code: u32) -> Screen {
    platform::net_join(code);
    Screen::Joining { online: Online::guest() }
}

/// 接続できた後、対戦が始まるまでの確認をやり取りする。始まったら`true`
fn handshake(o: &mut Online) -> bool {
    let now = platform::now_ms();
    while let Some(d) = platform::net_recv() {
        o.receive(&d, now);
    }
    if o.status() == Status::Handshake {
        o.tick(Default::default(), now);
    }
    for d in o.drain_outbox() {
        platform::net_send(&d);
    }
    o.status() == Status::Playing
}

fn hosting(ui: &Ui, code: u32, copied: &mut bool, online: &mut Option<Online>, map: MapKind) -> Option<Screen> {
    let g = ui.g;
    let status = platform::net_status();
    if status == NetStatus::Open {
        let o = online.get_or_insert_with(|| Online::host(map, platform::random_seed()));
        if handshake(o) {
            return online.take().map(|o| Screen::Battle(Box::new(Battle::online(o))));
        }
    }
    if status == NetStatus::Waiting {
        *online = None;
    }
    ui.heading("部屋を作る");
    let mid = W / 2.0;
    if let Some(s) = trouble(status, online.as_ref()) {
        g.paragraph(s, vec2(mid, 300.0), 900.0, 30.0, palette::BAD, Align::Center);
        if ui.button(Rect::new(mid - 170.0, 430.0, 340.0, 88.0), "もう一度", 32.0, Look::Primary) {
            platform::net_close();
            return Some(host());
        }
    } else {
        g.text("部屋番号", vec2(mid, 170.0), 26.0, palette::DIM, Align::Center);
        g.title(&format!("{:03} {:03}", code / 1000, code % 1000), vec2(mid, 280.0), 116.0, palette::YELLOW, Align::Center);
        if ui.button(Rect::new(mid - 230.0, 330.0, 460.0, 96.0), "招待リンクを送る", 34.0, Look::Primary) {
            *copied = platform::share_room(code);
        }
        let note = if *copied { "リンクをコピーしました。相手に送ってください" } else { "相手はリンクを開くか、部屋番号を入れると参加できます" };
        g.text(note, vec2(mid, 476.0), 24.0, palette::TEXT, Align::Center);
        let s = match status {
            NetStatus::Waiting => "相手を待っています",
            NetStatus::Open => "相手が見つかりました",
            _ => "準備しています",
        };
        g.text(&format!("{s}{}", dots()), vec2(mid, 570.0), 30.0, palette::WALL, Align::Center);
    }
    leave_room(ui)
}

fn joining(ui: &Ui, online: &mut Online) -> Option<Screen> {
    let g = ui.g;
    let status = platform::net_status();
    if status == NetStatus::Open && handshake(online) {
        let o = std::mem::replace(online, Online::guest());
        return Some(Screen::Battle(Box::new(Battle::online(o))));
    }
    ui.heading("部屋に入る");
    let mid = W / 2.0;
    if let Some(s) = trouble(status, Some(online)) {
        g.paragraph(s, vec2(mid, 300.0), 900.0, 30.0, palette::BAD, Align::Center);
        if ui.button(Rect::new(mid - 210.0, 430.0, 420.0, 88.0), "部屋番号を入れ直す", 30.0, Look::Primary) {
            platform::net_close();
            return Some(Screen::JoinCode { digits: String::new() });
        }
    } else {
        g.text(&format!("部屋につないでいます{}", dots()), vec2(mid, 350.0), 36.0, palette::WALL, Align::Center);
    }
    leave_room(ui)
}

fn leave_room(ui: &Ui) -> Option<Screen> {
    ui.back().then(|| {
        platform::net_close();
        Screen::Title
    })
}

fn trouble(s: NetStatus, o: Option<&Online>) -> Option<&'static str> {
    if let Some(Status::Ended(r)) = o.map(|o| o.status()) {
        return Some(match r {
            arena_net::EndReason::VersionMismatch => "ゲームの版が相手と違います。両方の端末でページを再読み込みしてください",
            _ => "相手との通信が切れました",
        });
    }
    match s {
        NetStatus::RoomNotFound => Some("部屋が見つかりません。番号が合っているか、相手が部屋を開いているか確かめてください"),
        NetStatus::RoomFull => Some("この部屋はもう埋まっています"),
        NetStatus::NoSignal => Some("相手を探すためのサーバーにつながりません。通信環境を確かめてください"),
        NetStatus::Blocked => Some("相手と直接つながりません。別のWi-Fiやモバイル回線で試してください"),
        NetStatus::Closed => Some("相手との通信が切れました"),
        NetStatus::Unsupported => Some("オンライン対戦はブラウザ版で遊べます"),
        _ => None,
    }
}

fn dots() -> &'static str {
    ["", ".", "..", "..."][(get_time() * 2.0) as usize % 4]
}

fn join_code(ui: &Ui, digits: &mut String) -> Option<Screen> {
    let g = ui.g;
    ui.heading("部屋に入る");
    let mid = W / 2.0;
    g.text("相手の部屋番号を入れてください", vec2(mid - 260.0, 200.0), 26.0, palette::TEXT, Align::Center);
    for i in 0..ROOM_DIGITS {
        let r = Rect::new(mid - 530.0 + i as f32 * 90.0 + if i >= 3 { 20.0 } else { 0.0 }, 240.0, 78.0, 104.0);
        g.fill(r, palette::PANEL);
        g.frame(r, 2.0, if i == digits.len() { palette::WALL } else { palette::LINE });
        if let Some(d) = digits.get(i..i + 1) {
            g.title(d, vec2(r.x + r.w / 2.0, r.y + 76.0), 66.0, palette::YELLOW, Align::Center);
        }
    }
    let mut push = |s: &str| {
        if digits.len() < ROOM_DIGITS {
            digits.push_str(s);
        }
    };
    let key = |col: f32, row: f32| Rect::new(mid + 130.0 + col * 128.0, 150.0 + row * 112.0, 116.0, 100.0);
    for n in 0..9 {
        let s = (n + 1).to_string();
        if ui.button(key((n % 3) as f32, (n / 3) as f32), &s, 40.0, Look::Normal) {
            push(&s);
        }
    }
    if ui.button(key(1.0, 3.0), "0", 40.0, Look::Normal) {
        push("0");
    }
    while let Some(c) = get_char_pressed() {
        if c.is_ascii_digit() {
            push(&c.to_string());
        }
    }
    if ui.button(key(0.0, 3.0), "消す", 28.0, Look::Normal) || is_key_pressed(KeyCode::Backspace) {
        digits.pop();
    }
    let ready = digits.len() == ROOM_DIGITS;
    let go = Rect::new(mid - 480.0, 400.0, 440.0, 100.0);
    let hit = ui.button(go, "この部屋に入る", 34.0, if ready { Look::Primary } else { Look::Disabled });
    if ready && (hit || is_key_pressed(KeyCode::Enter)) {
        if let Ok(code) = digits.parse() {
            return Some(join(code));
        }
    }
    ui.back().then_some(Screen::Title)
}

fn abilities(ui: &Ui, selected: &mut usize) -> Option<Screen> {
    let g = ui.g;
    ui.heading("能力図鑑");
    const COLS: usize = 6;
    let (w, h) = (194.0, 62.0);
    for (i, &a) in Ability::ALL.iter().enumerate() {
        let r = Rect::new(40.0 + (i % COLS) as f32 * (w + 7.2), 112.0 + (i / COLS) as f32 * (h + 8.0), w, h);
        if ui.panel_button(r, if i == *selected { Look::Selected } else { Look::Normal }) {
            *selected = i;
        }
        g.fill(Rect::new(r.x, r.y, 6.0, r.h), ability_color(a));
        g.text(a.info().title, vec2(r.x + r.w / 2.0 + 3.0, r.y + 40.0), 23.0, palette::TEXT, Align::Center);
    }
    let a = Ability::ALL[*selected];
    let info = a.info();
    let r = Rect::new(40.0, 472.0, 1200.0, 222.0);
    g.fill(r, palette::PANEL);
    g.fill(Rect::new(r.x, r.y, 8.0, r.h), ability_color(a));
    g.text(info.title, vec2(74.0, 526.0), 38.0, palette::TEXT, Align::Left);
    g.title(info.name, vec2(74.0, 560.0), 24.0, palette::DIM, Align::Left);
    g.text(info.category.name(), vec2(74.0, 598.0), 20.0, ability_color(a), Align::Left);
    let x = 330.0;
    g.text(&format!("長所: {}", info.merit), vec2(x, 518.0), 23.0, palette::GOOD, Align::Left);
    g.text(&format!("短所: {}", info.demerit), vec2(x + 440.0, 518.0), 23.0, palette::BAD, Align::Left);
    let y = g.paragraph(info.detail, vec2(x, 562.0), 880.0, 22.0, palette::TEXT, Align::Left);
    g.paragraph(info.tips, vec2(x, y + 4.0), 880.0, 22.0, palette::DIM, Align::Left);
    ui.back().then_some(Screen::Title)
}

fn how_to(ui: &Ui) -> Option<Screen> {
    let g = ui.g;
    ui.heading("遊び方");
    let col = |x: f32, title: &str, rows: &[(&str, &str)]| {
        let r = Rect::new(x, 126.0, 584.0, 292.0);
        g.fill(r, palette::PANEL);
        g.text(title, vec2(x + 28.0, 172.0), 27.0, palette::WALL, Align::Left);
        for (i, (k, v)) in rows.iter().enumerate() {
            let y = 222.0 + i as f32 * 44.0;
            g.text(k, vec2(x + 28.0, y), 23.0, palette::YELLOW, Align::Left);
            g.text(v, vec2(x + 260.0, y), 23.0, palette::TEXT, Align::Left);
        }
    };
    col(48.0, "スマホ・タブレット", &[
        ("左側をドラッグ", "移動"),
        ("右側をドラッグ", "狙う"),
        ("右側を大きく倒す", "撃つ"),
        ("ガード", "ダメージを90%防ぐ"),
        ("装填", "弾を補充する"),
    ]);
    col(648.0, "パソコン", &[
        ("W A S D", "移動"),
        ("マウス", "狙う"),
        ("左クリック", "撃つ (1回に1発)"),
        ("右クリック / Space", "ガード"),
        ("R", "弾を補充する"),
    ]);
    let r = Rect::new(48.0, 436.0, 1184.0, 246.0);
    g.fill(r, palette::PANEL);
    let rules = [
        "相手のHPを0にするとラウンド勝利。先に5ラウンド取ると試合に勝ちます。",
        "ラウンドに負けた人は、能力カードを1つ選んで強くなります。",
        "ガードは1秒間続き、もう一度使えるまで5秒かかります。",
        "ガードした瞬間に発動する能力もあります。",
        "撃ってから少し経つと、跳ね返った自分の弾にも当たります。",
    ];
    for (i, s) in rules.iter().enumerate() {
        g.text(s, vec2(76.0, 482.0 + i as f32 * 43.0), 23.0, palette::TEXT, Align::Left);
    }
    ui.back().then_some(Screen::Title)
}
