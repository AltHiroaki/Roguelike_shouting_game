use std::f32::consts::TAU;

/// 1フレーム分の操作。通信ではこれだけをやり取りする(4バイト)。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Input {
    pub buttons: u8,
    /// カード選択。0は未選択、1〜3はカード番号
    pub choice: u8,
    /// 照準の向き。1周を65536分割した値
    pub aim: u16,
}

impl Input {
    pub const UP: u8 = 1;
    pub const DOWN: u8 = 1 << 1;
    pub const LEFT: u8 = 1 << 2;
    pub const RIGHT: u8 = 1 << 3;
    pub const FIRE: u8 = 1 << 4;
    pub const GUARD: u8 = 1 << 5;
    pub const RELOAD: u8 = 1 << 6;
    pub const REMATCH: u8 = 1 << 7;

    pub fn has(self, button: u8) -> bool {
        self.buttons & button != 0
    }
    pub fn set(&mut self, button: u8, on: bool) {
        if on {
            self.buttons |= button;
        } else {
            self.buttons &= !button;
        }
    }
    pub fn set_aim(&mut self, radians: f32) {
        self.aim = (radians.rem_euclid(TAU) / TAU * 65536.0) as u32 as u16;
    }
    pub fn aim_radians(self) -> f32 {
        self.aim as f32 / 65536.0 * TAU
    }
    pub fn to_bytes(self) -> [u8; 4] {
        let [a, b] = self.aim.to_le_bytes();
        [self.buttons, self.choice, a, b]
    }
    pub fn from_bytes(b: [u8; 4]) -> Input {
        Input { buttons: b[0], choice: b[1], aim: u16::from_le_bytes([b[2], b[3]]) }
    }
    /// まだ届いていない次フレームの予測。押しっぱなしは続くとみなすが、決定操作は予測しない。
    pub fn predict_next(self) -> Input {
        Input { buttons: self.buttons & !Input::REMATCH, choice: 0, aim: self.aim }
    }
}
