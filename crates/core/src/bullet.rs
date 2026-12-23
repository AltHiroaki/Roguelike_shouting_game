use crate::consts::*;
use crate::map::Wall;
use crate::math::V2;

/// 弾の特殊効果のビットフラグ
pub mod flags {
    pub const DRAIN: u16 = 1;
    pub const POISON: u16 = 1 << 1;
    pub const COLD: u16 = 1 << 2;
    /// 壁を貫通する
    pub const GHOST: u16 = 1 << 3;
    /// 飛ぶほど加速して威力が上がる
    pub const ACCEL: u16 = 1 << 4;
    /// 壁に当たると爆発し、当たった相手を吹き飛ばす
    pub const BLAST: u16 = 1 << 5;
    /// 減速して空中に残る
    pub const MINE: u16 = 1 << 6;
    /// 跳ね返るたびに威力が上がる
    pub const RICOCHET: u16 = 1 << 7;
    /// 最初に跳ね返ったときに分裂する
    pub const SPLIT: u16 = 1 << 8;
    /// 当たった相手を押し返す
    pub const KNOCK: u16 = 1 << 9;

    // ここから下は、飛んでいる間の状態
    /// 壁の中を通っている
    pub const IN_WALL: u16 = 1 << 10;
    /// 壁を抜けて強くなった
    pub const PHASED: u16 = 1 << 11;
    /// 相手の体のすぐ近くを通っている
    pub const NEAR: u16 = 1 << 12;
    /// かすった回数を1つの弾で2度数えない
    pub const GRAZED: u16 = 1 << 13;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bullet {
    pub pos: V2,
    /// 1フレーム前の位置(描画の補間用)
    pub prev: V2,
    pub vel: V2,
    pub radius: f32,
    pub damage: f32,
    pub owner: u8,
    pub flags: u16,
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
    pub fn has(&self, flag: u16) -> bool {
        self.flags & flag != 0
    }

    /// 撃った直後の弾と、機雷になる弾は、撃った本人に当たらない
    pub fn can_hit_owner(&self) -> bool {
        self.age > BULLET_SAFE_TIME && !self.has(flags::MINE)
    }

    /// 1フレーム分の加速や減速
    pub fn change_speed(&mut self) {
        if self.has(flags::MINE) {
            self.vel = self.vel * MINE_KEEP;
        } else if self.has(flags::ACCEL) && self.age <= ACCEL_TIME {
            self.vel = self.vel * ACCEL_SPEED;
            self.damage *= ACCEL_DAMAGE;
        }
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
        let reach = self.radius + WALL_HALF_THICKNESS;
        if self.has(flags::GHOST) {
            if walls.iter().any(|w| (self.pos - w.closest_point(self.pos)).len_sq() < reach * reach) {
                self.flags |= flags::IN_WALL;
            } else if self.has(flags::IN_WALL) && !self.has(flags::PHASED) {
                self.flags |= flags::PHASED;
                self.damage *= GHOST_DAMAGE;
            }
            return Contact::None;
        }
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
        if self.has(flags::RICOCHET) {
            self.damage *= BOUNCE_DAMAGE;
        }
        if x {
            self.vel.x = -self.vel.x;
        }
        if y {
            self.vel.y = -self.vel.y;
        }
        Contact::Bounced
    }
}
