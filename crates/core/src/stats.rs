use crate::ability::{Ability, Loadout};
use crate::bullet::flags;
use crate::consts::*;

/// 持っている能力から計算した性能。能力を取ったときだけ計算し直す。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub max_hp: i32,
    pub radius: f32,
    pub speed: f32,
    pub max_ammo: i32,
    pub reload: u16,
    /// 撃ちながら1発ずつ装填する(クイック)。このとき`reload`は1発分の時間
    pub auto_load: bool,
    pub damage: f32,
    pub bullet_speed: f32,
    pub bullet_life: u16,
    pub bullet_radius: f32,
    pub bullet_flags: u16,
    pub bounces: u8,
    pub fire_interval: u16,
    pub burst: u8,
    pub pellets: u8,
    pub spread: Spread,
    pub guard_cooldown: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spread {
    /// 0.2ラジアン間隔の扇
    Fan,
    /// 指定した角度の範囲に、速さもばらつかせて撃つ
    Random(f32),
}

/// 掛け算の途中で端数を捨てないための、計算中の値
struct Work {
    hp: f32,
    radius: f32,
    speed: f32,
    ammo: i32,
    reload: f32,
    damage: f32,
    bullet_speed: f32,
    short_range: bool,
    s: Stats,
}

impl Stats {
    pub fn new(loadout: &Loadout) -> Stats {
        let mut w = Work {
            hp: PLAYER_HP,
            radius: PLAYER_RADIUS,
            speed: PLAYER_SPEED,
            ammo: AMMO,
            reload: RELOAD,
            damage: DAMAGE,
            bullet_speed: BULLET_SPEED,
            short_range: false,
            s: Stats {
                max_hp: 0,
                radius: 0.0,
                speed: 0.0,
                max_ammo: 0,
                reload: 0,
                auto_load: false,
                damage: 0.0,
                bullet_speed: 0.0,
                bullet_life: BULLET_LIFE,
                bullet_radius: BULLET_RADIUS,
                bullet_flags: 0,
                bounces: 0,
                fire_interval: FIRE_INTERVAL,
                burst: 1,
                pellets: 1,
                spread: Spread::Fan,
                guard_cooldown: GUARD_COOLDOWN,
            },
        };
        for a in loadout.iter() {
            Stats::apply(&mut w, a);
        }
        let life = if w.short_range {
            (SHOTGUN_RANGE / w.bullet_speed).ceil() as u16
        } else if w.s.bullet_flags & flags::MINE != 0 {
            MINE_LIFE
        } else {
            BULLET_LIFE
        };
        let max_ammo = w.ammo.max(1);
        let reload = if w.s.auto_load { w.reload * AUTO_LOAD_RATE / max_ammo as f32 } else { w.reload };
        Stats {
            max_hp: (w.hp.round() as i32).max(1),
            radius: w.radius.clamp(PLAYER_RADIUS_RANGE.0, PLAYER_RADIUS_RANGE.1),
            speed: w.speed,
            max_ammo,
            reload: (reload.round() as u16).max(1),
            // 能力を取った順番で端数が変わらないようにそろえる
            damage: ((w.damage * 100.0).round() / 100.0).max(1.0),
            bullet_speed: w.bullet_speed,
            bullet_life: life.max(2),
            ..w.s
        }
    }

    /// 弾が届くおよその距離
    pub fn reach(&self) -> f32 {
        let straight = self.bullet_speed * self.bullet_life as f32;
        if self.bullet_flags & flags::MINE != 0 {
            straight.min(self.bullet_speed / (1.0 - MINE_KEEP))
        } else {
            straight
        }
    }

    fn apply(w: &mut Work, a: Ability) {
        let s = &mut w.s;
        match a {
            Ability::Hill => {
                w.damage *= 0.8;
                s.bullet_flags |= flags::DRAIN;
            }
            Ability::Rising => {
                w.damage *= 0.5;
                s.bullet_flags |= flags::ACCEL;
            }
            Ability::Impact => {
                w.damage *= 1.6;
                w.reload *= 1.5;
                s.fire_interval += 30;
                s.bullet_flags |= flags::BLAST;
            }
            Ability::Danmaku => {
                s.pellets += 4;
                w.damage *= 0.7;
                w.reload *= 1.3;
            }
            Ability::ReelGun => {
                s.burst += 2;
                w.damage *= 0.7;
                w.reload *= 1.3;
                s.fire_interval += 30;
            }
            Ability::Shower => {
                s.pellets += 7;
                if s.spread == Spread::Fan {
                    s.spread = Spread::Random(1.0);
                }
                w.damage *= 0.8;
                w.reload *= 1.5;
                s.bullet_flags |= flags::MINE;
            }
            Ability::Reflect => {
                s.bounces += 2;
                w.reload *= 1.2;
                s.bullet_flags |= flags::RICOCHET;
            }
            Ability::NoControl => {
                s.bounces += 3;
                w.reload *= 1.3;
                s.bullet_flags |= flags::SPLIT;
            }
            Ability::Cold => {
                w.reload *= 1.1;
                s.bullet_flags |= flags::COLD;
            }
            Ability::ThreeInOne => w.reload *= 1.5,
            Ability::Poison => {
                w.damage *= 0.85;
                s.bullet_flags |= flags::POISON;
            }
            Ability::Ghost => {
                w.damage *= 0.8;
                w.reload *= 1.25;
                s.bullet_flags |= flags::GHOST;
            }
            Ability::Quick => s.auto_load = true,
            Ability::BigCapacity => w.ammo += 4,
            Ability::Shotgun => {
                s.pellets += 13;
                w.short_range = true;
                s.spread = Spread::Random(std::f32::consts::FRAC_PI_4);
                s.bullet_flags |= flags::KNOCK;
            }
            Ability::Idaten => w.hp *= 0.8,
            Ability::BigBoy => {
                w.hp *= 1.5;
                w.radius *= 1.5;
                s.bullet_radius *= 2.0;
            }
            Ability::SmallBoy => {
                w.hp *= 0.75;
                w.radius *= 0.5;
            }
            Ability::BuildUp => w.speed *= 0.85,
            Ability::TacReload | Ability::Teleport | Ability::TheWorld => s.guard_cooldown += 60,
            Ability::Invisible | Ability::SelfRegen => s.guard_cooldown += 120,
            // 発動条件だけの能力は sim.rs と player.rs で処理する
            Ability::ExcDefense
            | Ability::Emergency
            | Ability::Thirst
            | Ability::Delay
            | Ability::Confidence => {}
        }
    }
}
