//! 指とマウスの両方で使えるボタンなど。

use macroquad::prelude::*;

use crate::gfx::{alpha, palette, Align, Gfx};
use crate::platform::{self, Sound};

/// 画面に触れている指、またはマウス
#[derive(Clone, Copy, Debug)]
pub struct Finger {
    pub id: u64,
    pub start: Vec2,
    pub pos: Vec2,
    /// このフレームで触れ始めた
    pub began: bool,
    /// このフレームで離れた。短いタップでは`began`と同時に立つ
    pub ended: bool,
}

#[derive(Default)]
pub struct Pointers {
    pub fingers: Vec<Finger>,
    /// マウスカーソルの位置
    pub mouse: Vec2,
    /// 直近の操作がタッチか
    pub touch: bool,
}

const MOUSE: u64 = u64::MAX;

impl Pointers {
    pub fn new() -> Pointers {
        simulate_mouse_with_touch(false);
        Pointers { touch: platform::prefers_touch(), ..Default::default() }
    }

    pub fn update(&mut self, g: &Gfx) {
        self.fingers.retain(|f| !f.ended);
        self.fingers.iter_mut().for_each(|f| f.began = false);
        let dpi = screen_dpi_scale();
        for t in touches() {
            self.touch = true;
            let pos = g.to_virtual(t.position / dpi);
            let ended = matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled);
            match self.fingers.iter_mut().find(|f| f.id == t.id) {
                Some(f) => {
                    f.pos = pos;
                    f.ended = ended;
                }
                None => self.fingers.push(Finger { id: t.id, start: pos, pos, began: true, ended }),
            }
        }
        self.mouse = g.to_virtual(mouse_position().into());
        if is_mouse_button_pressed(MouseButton::Left) {
            self.touch = false;
            self.fingers.retain(|f| f.id != MOUSE);
            self.fingers.push(Finger { id: MOUSE, start: self.mouse, pos: self.mouse, began: true, ended: false });
        }
        if let Some(f) = self.fingers.iter_mut().find(|f| f.id == MOUSE) {
            f.pos = self.mouse;
            f.ended = !is_mouse_button_down(MouseButton::Left);
        }
        if get_last_key_pressed().is_some() {
            self.touch = false;
        }
    }

    /// 同じ場所で押して離したか
    pub fn tapped(&self, r: Rect) -> bool {
        self.fingers.iter().any(|f| f.ended && r.contains(f.start) && r.contains(f.pos))
    }
    pub fn holding(&self, r: Rect) -> bool {
        self.fingers.iter().any(|f| !f.ended && r.contains(f.start) && r.contains(f.pos))
    }
    fn hover(&self, r: Rect) -> bool {
        !self.touch && r.contains(self.mouse)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Primary,
    Normal,
    Selected,
    Disabled,
}

pub struct Ui<'a> {
    pub g: &'a Gfx,
    pub p: &'a Pointers,
}

impl Ui<'_> {
    /// 枠だけを描き、押されたら`true`
    pub fn panel_button(&self, r: Rect, look: Look) -> bool {
        let active = look != Look::Disabled;
        let hot = active && (self.p.hover(r) || self.p.holding(r));
        let (fill, line) = match look {
            Look::Primary => (palette::WALL, palette::WALL),
            Look::Selected => (Color::new(0.10, 0.24, 0.34, 1.0), palette::WALL),
            Look::Normal => (palette::PANEL, palette::LINE),
            Look::Disabled => (alpha(palette::PANEL, 0.5), alpha(palette::LINE, 0.5)),
        };
        self.g.fill(r, if hot && look == Look::Primary { WHITE } else { fill });
        self.g.frame(r, if hot || look == Look::Selected { 3.0 } else { 1.5 }, if hot { palette::WALL } else { line });
        let hit = active && self.p.tapped(r);
        if hit {
            platform::play(Sound::Click);
        }
        hit
    }

    pub fn button(&self, r: Rect, label: &str, size: f32, look: Look) -> bool {
        let hit = self.panel_button(r, look);
        let color = match look {
            Look::Primary => palette::BG,
            Look::Disabled => alpha(palette::DIM, 0.6),
            _ => palette::TEXT,
        };
        self.g.text(label, vec2(r.x + r.w / 2.0, r.y + r.h / 2.0 + size * 0.36), size, color, Align::Center);
        hit
    }

    /// 画面左上の「戻る」。Escキーでも戻れる
    pub fn back(&self) -> bool {
        let r = Rect::new(40.0, 32.0, 130.0, 60.0);
        self.button(r, "戻る", 24.0, Look::Normal) || is_key_pressed(KeyCode::Escape)
    }

    pub fn heading(&self, s: &str) {
        self.g.text(s, vec2(crate::gfx::W / 2.0, 76.0), 38.0, palette::TEXT, Align::Center);
    }
}
