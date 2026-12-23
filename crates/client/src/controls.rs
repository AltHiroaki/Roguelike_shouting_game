//! キーボード+マウスと、タッチ操作を[`Input`]に変換する。

use arena_core::bot::angle_diff;
use arena_core::player::Player;
use arena_core::Input;
use macroquad::prelude::*;

use crate::gfx::{alpha, palette, Align, Gfx, Sprite, H, W};
use crate::ui::{Finger, Pointers};

const STICK_R: f32 = 78.0;
/// 右スティックをこの割合より深く倒すと撃つ
const FIRE_AT: f32 = 0.5;
/// タッチ操作では細かく狙えないため、このずれ(ラジアン)までは相手に吸い付かせる
const AIM_ASSIST: f32 = 0.13;

#[derive(Default)]
pub struct Controls {
    aim: f32,
    move_id: Option<u64>,
    aim_id: Option<u64>,
    guard_id: Option<u64>,
    reload_id: Option<u64>,
    shot_wait: u16,
    /// 描画の間隔が1/60秒より長くても、短いクリックを取りこぼさないための記録
    clicked: bool,
    guard_clicked: bool,
}

struct Layout {
    /// 触れていないときにスティックを描く位置。実際には触れた場所が中心になる
    move_rest: Vec2,
    aim_rest: Vec2,
    guard: Vec2,
    reload: Vec2,
}

const GUARD_R: f32 = 66.0;
const RELOAD_R: f32 = 44.0;

fn layout(g: &Gfx) -> Layout {
    // 切り欠きや角の丸みを避けて端から少し離しつつ、できるだけ盤面の外に置く
    let (left, right) = (g.view.x, g.view.x + g.view.w);
    Layout {
        move_rest: vec2(left + 112.0, H - 130.0),
        aim_rest: vec2(right - 112.0, H - 130.0),
        guard: vec2(right - 104.0, H - 312.0),
        reload: vec2(right - 96.0, H - 440.0),
    }
}

/// 自分と相手の見えている位置(仮想座標)
pub struct Targets {
    pub me: Vec2,
    pub foe: Option<Vec2>,
}

impl Controls {
    pub fn new(aim: f32) -> Controls {
        Controls { aim, ..Default::default() }
    }

    /// 毎描画フレームに1回呼ぶ
    pub fn collect(&mut self, g: &Gfx, p: &Pointers) {
        self.clicked |= is_mouse_button_pressed(MouseButton::Left);
        self.guard_clicked |= is_mouse_button_pressed(MouseButton::Right);

        let l = layout(g);
        for id in [&mut self.move_id, &mut self.aim_id, &mut self.guard_id, &mut self.reload_id] {
            if !p.fingers.iter().any(|f| Some(f.id) == *id && !f.ended) {
                *id = None;
            }
        }
        if !p.touch {
            return;
        }
        self.guard_clicked |= p.fingers.iter().any(|f| f.began && on_guard(&l, f));
        for f in p.fingers.iter().filter(|f| !f.ended) {
            let used = [self.move_id, self.aim_id, self.guard_id, self.reload_id].contains(&Some(f.id));
            // 上端のメニューボタン付近は操作に使わない
            if used || f.start.y < 74.0 {
                continue;
            }
            if on_guard(&l, f) {
                self.guard_id = Some(f.id);
            } else if f.start.distance(l.reload) < RELOAD_R + 10.0 {
                self.reload_id = Some(f.id);
            } else if f.start.x < W / 2.0 {
                self.move_id.get_or_insert(f.id);
            } else {
                self.aim_id.get_or_insert(f.id);
            }
        }
    }

    /// 1/60秒ごとに1回呼ぶ
    pub fn sample(&mut self, p: &Pointers, me: &Player, t: &Targets) -> Input {
        let mut i = Input::default();
        if p.touch {
            self.sample_touch(p, me, t, &mut i);
        } else {
            self.sample_desktop(p, t, &mut i);
        }
        self.clicked = false;
        self.guard_clicked = false;
        i.set_aim(self.aim);
        i
    }

    fn sample_desktop(&mut self, p: &Pointers, t: &Targets, i: &mut Input) {
        let any = |keys: &[KeyCode]| keys.iter().any(|&k| is_key_down(k));
        i.set(Input::UP, any(&[KeyCode::W, KeyCode::Up]));
        i.set(Input::DOWN, any(&[KeyCode::S, KeyCode::Down]));
        i.set(Input::LEFT, any(&[KeyCode::A, KeyCode::Left]));
        i.set(Input::RIGHT, any(&[KeyCode::D, KeyCode::Right]));
        i.set(Input::FIRE, self.clicked);
        i.set(Input::GUARD, self.guard_clicked || is_mouse_button_down(MouseButton::Right) || any(&[KeyCode::Space]));
        i.set(Input::RELOAD, any(&[KeyCode::R]));
        let d = p.mouse - t.me;
        if d.length_squared() > 4.0 {
            self.aim = d.y.atan2(d.x);
        }
    }

    fn sample_touch(&mut self, p: &Pointers, me: &Player, t: &Targets, i: &mut Input) {
        let find = |id: Option<u64>| p.fingers.iter().find(|f| Some(f.id) == id);
        if let Some(d) = find(self.move_id).map(tilt).filter(|d| d.length() > 0.25) {
            let n = d.normalize();
            // 22.5度ごとに区切って8方向にする
            let edge = 0.383;
            i.set(Input::LEFT, n.x < -edge);
            i.set(Input::RIGHT, n.x > edge);
            i.set(Input::UP, n.y < -edge);
            i.set(Input::DOWN, n.y > edge);
        }
        self.shot_wait = self.shot_wait.saturating_sub(1);
        if let Some(d) = find(self.aim_id).map(tilt).filter(|d| d.length() > 0.2) {
            self.aim = d.y.atan2(d.x);
            if let Some(foe) = t.foe {
                let to = foe - t.me;
                let want = to.y.atan2(to.x);
                if angle_diff(self.aim, want).abs() < AIM_ASSIST {
                    self.aim = want;
                }
            }
            if d.length() > FIRE_AT && self.shot_wait == 0 {
                i.set(Input::FIRE, true);
                self.shot_wait = me.stats.fire_interval.max(2);
            }
        }
        i.set(Input::GUARD, self.guard_clicked || self.guard_id.is_some());
        i.set(Input::RELOAD, self.reload_id.is_some());
    }

    pub fn draw(&self, g: &Gfx, p: &Pointers, me: &Player) {
        if !p.touch {
            let m = p.mouse;
            g.sprite(Sprite::Ring, m, 13.0, palette::TEXT);
            g.sprite(Sprite::Disc, m, 2.5, palette::TEXT);
            return;
        }
        let l = layout(g);
        let rest = [l.move_rest, l.aim_rest];
        for ((id, rest), color) in [self.move_id, self.aim_id].into_iter().zip(rest).zip([palette::TEXT, palette::YELLOW]) {
            let f = p.fingers.iter().find(|f| Some(f.id) == id);
            let (base, d) = f.map_or((rest, Vec2::ZERO), |f| (f.start, tilt(f)));
            let a = if f.is_some() { 0.6 } else { 0.22 };
            g.sprite(Sprite::Ring, base, STICK_R, alpha(color, a));
            let firing = color == palette::YELLOW && d.length() > FIRE_AT;
            g.sprite(Sprite::Disc, base + d * STICK_R, 32.0, alpha(color, if firing { 0.9 } else { a }));
        }

        let ready = me.guard_wait == 0;
        let c = if ready { palette::WALL } else { palette::DIM };
        g.sprite(Sprite::Disc, l.guard, GUARD_R, alpha(c, if self.guard_id.is_some() { 0.5 } else { 0.2 }));
        g.sprite(Sprite::Ring, l.guard, GUARD_R, alpha(c, 0.9));
        if ready {
            g.text("ガード", l.guard + vec2(0.0, 9.0), 25.0, palette::TEXT, Align::Center);
        } else {
            let sec = me.guard_wait as f32 / arena_core::consts::TICK_RATE as f32;
            g.title(&format!("{sec:.1}"), l.guard + vec2(0.0, 11.0), 32.0, palette::TEXT, Align::Center);
        }
        let c = if me.is_reloading() { palette::DIM } else { palette::YELLOW };
        g.sprite(Sprite::Disc, l.reload, RELOAD_R, alpha(c, if self.reload_id.is_some() { 0.5 } else { 0.18 }));
        g.sprite(Sprite::Ring, l.reload, RELOAD_R, alpha(c, 0.8));
        g.title(&me.ammo.to_string(), l.reload + vec2(0.0, 2.0), 28.0, palette::TEXT, Align::Center);
        g.text("装填", l.reload + vec2(0.0, 24.0), 18.0, palette::TEXT, Align::Center);
    }
}

fn on_guard(l: &Layout, f: &Finger) -> bool {
    f.start.distance(l.guard) < GUARD_R + 14.0
}

/// スティックの倒れ具合(長さは最大1)
fn tilt(f: &Finger) -> Vec2 {
    ((f.pos - f.start) / STICK_R).clamp_length_max(1.0)
}
