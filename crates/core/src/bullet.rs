use crate::consts::*;
use crate::map::Wall;
use crate::math::V2;

/// 弾の特殊効果のビットフラグ
pub mod flags {
    pub const DRAIN: u8 = 1;
    pub const POISON: u8 = 1 << 1;
    pub const COLD: u8 = 1 << 2;
    pub const GHOST: u8 = 1 << 3;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bullet {
    pub pos: V2,
    /// 1フレーム前の位置(描画の補間用)
    pub prev: V2,
    pub vel: V2,
    pub radius: f32,
    pub damage: i32,
    pub owner: u8,
    pub flags: u8,
    pub bounces_left: u8,
    pub age: u16,
    pub life: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contact {
    None,
    Bounced,
    Stopped,
}

impl Bullet {
    pub fn is_ghosting(&self) -> bool {
        self.flags & flags::GHOST != 0 && self.age <= GHOST_TIME
    }

    /// 高速弾が壁や敵をすり抜けないよう、1フレームの移動を細かく分ける回数
    pub fn substeps(&self) -> u32 {
        (self.vel.len() / 5.0).ceil().max(1.0) as u32
    }

    /// `1/n`フレーム進め、外枠と壁に対する反射・消滅を処理する。
    pub fn advance(&mut self, n: u32, walls: &[Wall]) -> Contact {
        self.pos += self.vel * (1.0 / n as f32);
        let out_x = (self.pos.x < 0.0 && self.vel.x < 0.0) || (self.pos.x > ARENA_W && self.vel.x > 0.0);
        let out_y = (self.pos.y < 0.0 && self.vel.y < 0.0) || (self.pos.y > ARENA_H && self.vel.y > 0.0);
        if out_x || out_y {
            self.pos.x = self.pos.x.clamp(0.0, ARENA_W);
            self.pos.y = self.pos.y.clamp(0.0, ARENA_H);
            return self.bounce(out_x, out_y);
        }
        if self.is_ghosting() {
            return Contact::None;
        }
        let reach = self.radius + WALL_HALF_THICKNESS;
        for w in walls {
            let d = self.pos - w.closest_point(self.pos);
            if d.len_sq() >= reach * reach {
                continue;
            }
            // 面なら法線方向、端なら離れている方の軸で跳ね返す
            let flip_x = if d == V2::default() { !w.is_horizontal() } else { d.x.abs() > d.y.abs() };
            let approaching = if flip_x { d.x * self.vel.x <= 0.0 } else { d.y * self.vel.y <= 0.0 };
            // 跳ね返って離れていく途中の弾を、同じ壁でもう一度反射させない
            if approaching {
                return self.bounce(flip_x, !flip_x);
            }
        }
        Contact::None
    }

    fn bounce(&mut self, x: bool, y: bool) -> Contact {
        if self.bounces_left == 0 {
            return Contact::Stopped;
        }
        self.bounces_left -= 1;
        if x {
            self.vel.x = -self.vel.x;
        }
        if y {
            self.vel.y = -self.vel.y;
        }
        Contact::Bounced
    }
}
