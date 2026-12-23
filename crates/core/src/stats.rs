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
    pub damage: i32,
    pub bullet_speed: f32,
    pub bullet_life: u16,
    pub bullet_flags: u8,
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
                damage: 0,
                bullet_speed: 0.0,
                bullet_life: BULLET_LIFE,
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
        let life = if w.short_range { (SHOTGUN_RANGE / w.bullet_speed).ceil() as u16 } else { BULLET_LIFE };
        Stats {
            max_hp: (w.hp.round() as i32).max(1),
            radius: w.radius.clamp(PLAYER_RADIUS_RANGE.0, PLAYER_RADIUS_RANGE.1),
            speed: w.speed,
            max_ammo: w.ammo.max(1),
            reload: w.reload.round() as u16,
            damage: (w.damage.round() as i32).max(1),
            bullet_speed: w.bullet_speed,
            bullet_life: life.max(2),
            ..w.s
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
                w.bullet_speed *= 2.0;
                w.damage *= 0.7;
            }
            Ability::Impact => {
                w.damage *= 1.6;
                w.bullet_speed *= 2.0;
                w.reload *= 1.5;
                s.fire_interval += 45;
            }
            Ability::Danmaku => {
                s.pellets += 4;
                w.damage *= 0.8;
                w.reload *= 1.3;
            }
            Ability::ReelGun => {
                s.burst += 2;
                w.damage *= 0.9;
                w.reload *= 1.3;
                s.fire_interval += 30;
            }
            Ability::Shower => {
                s.pellets += 14;
                if s.spread == Spread::Fan {
                    s.spread = Spread::Random(1.0);
                }
                w.reload *= 1.5;
                w.damage *= 0.3;
            }
            Ability::Reflect => {
                s.bounces += 2;
                w.damage *= 1.1;
                w.reload *= 1.2;
            }
            Ability::NoControl => {
                s.bounces += 5;
                w.bullet_speed *= 1.2;
                w.reload *= 1.3;
            }
            Ability::Idaten => {
                w.speed *= 1.5;
                w.bullet_speed *= 1.5;
                w.damage *= 0.8;
                w.hp *= 0.75;
            }
            Ability::Cold => {
                w.reload *= 1.25;
                s.bullet_flags |= flags::COLD;
            }
            Ability::ThreeInOne => {
                w.damage *= 1.4;
                w.bullet_speed *= 1.4;
                w.ammo -= 2;
                w.reload *= 1.5;
            }
            Ability::Poison => {
                w.reload *= 1.25;
                w.damage *= 0.6;
                s.bullet_flags |= flags::POISON;
            }
            Ability::Ghost => {
                w.reload *= 1.25;
                s.bullet_flags |= flags::GHOST;
            }
            Ability::Quick => w.reload *= 0.5,
            Ability::BigBoy => {
                w.hp *= 1.5;
                w.radius *= 1.5;
            }
            Ability::SmallBoy => {
                w.hp *= 0.75;
                w.radius *= 0.5;
                w.speed *= 1.3;
            }
            Ability::BigCapacity => {
                w.ammo += 3;
                w.reload *= 0.9;
            }
            Ability::Shotgun => {
                s.pellets += 20;
                w.short_range = true;
                s.spread = Spread::Random(std::f32::consts::FRAC_PI_4);
            }
            Ability::BuildUp => {
                w.damage *= 1.2;
                w.speed *= 0.7;
            }
            Ability::ExcDefense => {
                w.hp *= 1.2;
                s.guard_cooldown += 120;
            }
            Ability::TacReload | Ability::Teleport => s.guard_cooldown += 60,
            Ability::SelfRegen | Ability::Invisible => s.guard_cooldown += 120,
            // 発動条件つきの能力は sim.rs で処理する
            Ability::TheWorld | Ability::Emergency | Ability::Thirst | Ability::Delay | Ability::Confidence => {}
        }
    }
}
