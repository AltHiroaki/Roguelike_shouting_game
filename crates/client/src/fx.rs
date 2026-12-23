//! 火花や衝撃波などの演出。対戦の結果には影響しない。

use arena_core::{Event, Sim, V2};
use macroquad::prelude::*;

use crate::arena_view::{ability_color, ArenaView};
use crate::gfx::{alpha, palette, Align, Gfx, Sprite};
use crate::platform::{self, Sound};

const MAX_PARTICLES: usize = 600;

struct Particle {
    pos: Vec2,
    vel: Vec2,
    life: f32,
    max_life: f32,
    size: f32,
    color: Color,
}

struct Wave {
    pos: Vec2,
    life: f32,
    max_life: f32,
    radius: f32,
    color: Color,
}

struct Popup {
    who: u8,
    pos: Vec2,
    age: f32,
    amount: i32,
    heal: bool,
}

#[derive(Default)]
pub struct Fx {
    particles: Vec<Particle>,
    waves: Vec<Wave>,
    popups: Vec<Popup>,
    shake: f32,
    /// 音を鳴らさない(タイトル画面の背景用)
    pub silent: bool,
}

fn at(p: V2) -> Vec2 {
    vec2(p.x, p.y)
}

impl Fx {
    pub fn silent() -> Fx {
        Fx { silent: true, ..Default::default() }
    }

    fn burst(&mut self, pos: Vec2, n: usize, speed: f32, size: f32, color: Color) {
        for _ in 0..n.min(MAX_PARTICLES.saturating_sub(self.particles.len())) {
            let a = rand::gen_range(0.0, std::f32::consts::TAU);
            let life = rand::gen_range(0.15, 0.45);
            self.particles.push(Particle {
                pos,
                vel: Vec2::from_angle(a) * speed * rand::gen_range(0.3, 1.0),
                life,
                max_life: life,
                size: size * rand::gen_range(0.6, 1.2),
                color,
            });
        }
    }
    fn wave(&mut self, pos: Vec2, radius: f32, life: f32, color: Color) {
        self.waves.push(Wave { pos, life, max_life: life, radius, color });
    }
    fn popup(&mut self, who: u8, pos: V2, amount: i32, heal: bool) {
        // 散弾などで同時に当たった分は、1つの数字にまとめる
        if let Some(p) = self.popups.iter_mut().find(|p| p.who == who && p.heal == heal && p.age < 0.15) {
            p.amount += amount;
        } else {
            self.popups.push(Popup { who, pos: at(pos) - vec2(0.0, 30.0), age: 0.0, amount, heal });
        }
    }
    fn play(&self, s: Sound) {
        if !self.silent {
            platform::play(s);
        }
    }

    /// `me`は自分の番号。色と音の出し分けに使う
    pub fn on_event(&mut self, e: &Event, me: u8, sim: &Sim) {
        let color = |who: u8| if who == me { palette::ME } else { palette::FOE };
        match *e {
            Event::Shot { who, pos, dir } => {
                let muzzle = at(pos) + Vec2::from_angle(dir) * (sim.players[who as usize].stats.radius + 8.0);
                self.burst(muzzle, 3, 120.0, 3.0, palette::YELLOW);
                self.play(if who == me { Sound::Shot } else { Sound::EnemyShot });
            }
            Event::Hit { who, pos, damage, guarded } => {
                self.popup(who, pos, damage, false);
                if guarded {
                    self.burst(at(pos), 4, 200.0, 3.0, palette::WALL);
                    self.play(Sound::Blocked);
                } else {
                    self.burst(at(pos), 8, 280.0, 4.0, color(who));
                    let mine = who == me;
                    self.shake = (self.shake + damage as f32 * if mine { 0.25 } else { 0.08 }).min(9.0);
                    self.play(if mine { Sound::Hurt } else { Sound::Hit });
                    if mine && !self.silent {
                        platform::vibrate(25);
                    }
                }
            }
            Event::DamageOverTime { who, pos, damage } => {
                self.popup(who, pos, damage, false);
                self.burst(at(pos), 3, 80.0, 4.0, palette::POISON);
            }
            Event::Heal { who, pos, amount } => {
                self.popup(who, pos, amount, true);
                self.burst(at(pos), 2, 70.0, 4.0, palette::GREEN);
            }
            Event::Bounce { pos } => {
                self.burst(at(pos), 2, 120.0, 2.5, palette::WALL);
                self.play(Sound::Bounce);
            }
            Event::BulletGone { pos } => self.burst(at(pos), 2, 90.0, 2.5, palette::WALL),
            Event::Guard { who, pos } => {
                self.wave(at(pos), 60.0, 0.3, palette::WALL);
                if who == me {
                    self.play(Sound::Guard);
                }
            }
            Event::Teleport { who, from, to } => {
                self.wave(at(from), 45.0, 0.35, color(who));
                self.wave(at(to), 45.0, 0.35, color(who));
                self.burst(at(from), 14, 160.0, 4.0, color(who));
                self.play(Sound::Teleport);
            }
            Event::TheWorld { pos, .. } => {
                self.wave(at(pos), arena_core::consts::ARENA_W, 0.6, palette::YELLOW);
                self.shake = self.shake.max(5.0);
                self.play(Sound::TheWorld);
            }
            Event::Explosion { who, pos, radius } => {
                self.wave(at(pos), radius, 0.3, palette::ORANGE);
                self.burst(at(pos), 14, 300.0, 5.0, palette::ORANGE);
                self.burst(at(pos), 4, 160.0, 4.0, color(who));
                self.shake = self.shake.max(3.0);
                self.play(Sound::Explosion);
            }
            Event::LastStand { who, pos } => {
                self.wave(at(pos), 110.0, 0.5, palette::YELLOW);
                self.burst(at(pos), 24, 300.0, 5.0, color(who));
                self.shake = self.shake.max(7.0);
                self.play(Sound::LastStand);
            }
            Event::Frozen { pos, .. } => {
                self.wave(at(pos), 50.0, 0.4, palette::COLD);
                self.burst(at(pos), 14, 160.0, 5.0, palette::COLD);
                self.play(Sound::Freeze);
            }
            Event::Deflect { who, pos } => {
                self.burst(at(pos), 6, 240.0, 3.5, color(who));
                self.play(Sound::Blocked);
            }
            Event::Graze { who, pos } => {
                self.wave(at(pos), 34.0, 0.2, palette::YELLOW);
                if who == me {
                    self.play(Sound::Graze);
                }
            }
            Event::ReloadDone { who } => {
                if who == me {
                    self.play(Sound::Reload);
                }
            }
            Event::Knockout { who, pos } => {
                self.burst(at(pos), 60, 420.0, 6.0, color(who));
                self.wave(at(pos), 160.0, 0.6, color(who));
                self.shake = 12.0;
                self.play(Sound::Knockout);
                if !self.silent {
                    platform::vibrate(120);
                }
            }
            Event::CountdownTick { .. } => self.play(Sound::Tick),
            Event::RoundStart => self.play(Sound::Go),
            Event::Picked { who, ability } => {
                let p = &sim.players[who as usize];
                self.wave(at(p.pos), 80.0, 0.6, ability_color(ability));
                self.play(Sound::Pick);
            }
            Event::MatchOver { winner } => self.play(if winner == me { Sound::Win } else { Sound::Lose }),
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.particles.retain_mut(|p| {
            p.life -= dt;
            p.pos += p.vel * dt;
            p.vel *= 1.0 - (5.0 * dt).min(1.0);
            p.life > 0.0
        });
        self.waves.retain_mut(|w| {
            w.life -= dt;
            w.life > 0.0
        });
        self.popups.retain_mut(|p| {
            p.age += dt;
            p.age < 0.8
        });
        self.shake *= 1.0 - (10.0 * dt).min(1.0);
    }

    pub fn shake_offset(&self) -> Vec2 {
        if self.shake < 0.3 {
            return Vec2::ZERO;
        }
        vec2(rand::gen_range(-1.0, 1.0), rand::gen_range(-1.0, 1.0)) * self.shake
    }

    pub fn draw(&self, g: &Gfx, v: &ArenaView) {
        for p in &self.particles {
            let t = p.life / p.max_life;
            g.sprite(Sprite::Disc, v.at(p.pos), p.size * t * v.k, alpha(p.color, t));
        }
        for w in &self.waves {
            let t = 1.0 - w.life / w.max_life;
            let r = w.radius * (1.0 - (1.0 - t).powi(3));
            g.sprite(Sprite::Ring, v.at(w.pos), r * v.k, alpha(w.color, 1.0 - t));
        }
        for p in &self.popups {
            let t = p.age / 0.8;
            let size = (22.0 + p.amount as f32 * 0.25).min(40.0);
            let (s, c) = if p.heal {
                (format!("+{}", p.amount), palette::GREEN)
            } else {
                (p.amount.to_string(), palette::TEXT)
            };
            let pos = v.at(p.pos) - vec2(0.0, 34.0 * (1.0 - (1.0 - t).powi(2)));
            g.title(&s, pos, size, alpha(c, (2.0 - 2.0 * t).min(1.0)), Align::Center);
        }
    }
}
