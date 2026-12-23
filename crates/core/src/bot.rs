//! CPU対戦の相手。人間と同じ[`Input`]だけで操作し、特別な権限は持たない。

use crate::bullet::Bullet;
use crate::consts::*;
use crate::input::Input;
use crate::map::blocked;
use crate::math::V2;
use crate::rng::Rng;
use crate::sim::{Phase, Sim};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Easy,
    Normal,
    Hard,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Easy, Level::Normal, Level::Hard];
    pub fn name(self) -> &'static str {
        match self {
            Level::Easy => "よわい",
            Level::Normal => "ふつう",
            Level::Hard => "つよい",
        }
    }
}

/// CPUの腕前。[`Level`]にない腕前は、バランスの測定で使う
#[derive(Clone, Copy, Debug)]
pub struct Skill {
    /// 判断を更新する間隔。大きいほど反応が遅い
    pub think: u32,
    /// 狙いのぶれ(ラジアン)
    pub aim_error: f32,
    /// 相手の動きをどこまで先読みして撃つか(0〜1)
    pub lead: f32,
    pub fire_gap: u32,
    pub dodges: bool,
    pub guard_chance: f32,
}

pub struct Bot {
    slot: usize,
    skill: Skill,
    rng: Rng,
    aim: f32,
    aim_offset: f32,
    dir: V2,
    guard: bool,
    next_shot: u32,
    pick_at: u32,
}

const DIRS: usize = 8;
const REPLAN_STEP: f32 = 50.0;

impl Bot {
    pub fn new(slot: usize, level: Level, seed: u64) -> Bot {
        let skill = match level {
            Level::Easy => Skill { think: 30, aim_error: 0.30, lead: 0.0, fire_gap: 48, dodges: false, guard_chance: 0.15 },
            Level::Normal => Skill { think: 16, aim_error: 0.13, lead: 0.6, fire_gap: 24, dodges: true, guard_chance: 0.45 },
            Level::Hard => Skill { think: 8, aim_error: 0.05, lead: 1.0, fire_gap: 12, dodges: true, guard_chance: 0.9 },
        };
        Bot::with_skill(slot, skill, seed)
    }

    pub fn with_skill(slot: usize, skill: Skill, seed: u64) -> Bot {
        Bot {
            slot,
            skill,
            rng: Rng(seed),
            aim: 0.0,
            aim_offset: 0.0,
            dir: V2::default(),
            guard: false,
            next_shot: 0,
            pick_at: 0,
        }
    }

    pub fn think(&mut self, sim: &Sim) -> Input {
        let mut input = Input::default();
        match sim.phase {
            Phase::Playing => self.fight(sim, &mut input),
            Phase::Select { loser, .. } if loser as usize == self.slot => {
                // 選んでいる様子が見えるように少し待つ
                if self.pick_at < sim.frame.saturating_sub(120) {
                    self.pick_at = sim.frame + 70;
                } else if self.pick_at <= sim.frame {
                    input.choice = 1 + self.rng.below(3) as u8;
                }
            }
            Phase::MatchOver { .. } => input.set(Input::REMATCH, true),
            _ => {}
        }
        input.set_aim(self.aim);
        input
    }

    fn fight(&mut self, sim: &Sim, input: &mut Input) {
        let me = &sim.players[self.slot];
        let foe = &sim.players[1 - self.slot];
        let to_foe = foe.pos - me.pos;
        let clear = can_see(sim, me.pos, foe.pos);

        if sim.frame % self.skill.think == 0 {
            self.aim_offset = self.rng.range(-1.0, 1.0) * self.skill.aim_error;
            self.guard = self.threat(sim, 14.0) && self.rng.unit() < self.skill.guard_chance;
            self.dir = self.plan_move(sim, clear);
        }

        // 見えない相手は、最後に狙っていた向きのまま撃つしかない
        if foe.invisible == 0 {
            let flight = to_foe.len() / me.stats.bullet_speed;
            let target = foe.pos + (foe.pos - foe.prev) * (flight * self.skill.lead);
            let want = (target - me.pos).angle() + self.aim_offset;
            let diff = wrap(want - self.aim);
            self.aim += diff.clamp(-0.25, 0.25);
        }

        input.set(Input::LEFT, self.dir.x < -0.3);
        input.set(Input::RIGHT, self.dir.x > 0.3);
        input.set(Input::UP, self.dir.y < -0.3);
        input.set(Input::DOWN, self.dir.y > 0.3);
        input.set(Input::GUARD, self.guard);
        let range = me.stats.bullet_speed * me.stats.bullet_life as f32 + foe.stats.radius;
        if clear && to_foe.len() < range && sim.frame >= self.next_shot {
            input.set(Input::FIRE, true);
            self.next_shot = sim.frame + self.skill.fire_gap.max(2);
        }
        input.set(Input::RELOAD, !clear && me.ammo * 2 < me.stats.max_ammo);
    }

    /// 8方向とその場待機に点数をつけ、最も良い動きを選ぶ
    fn plan_move(&mut self, sim: &Sim, clear: bool) -> V2 {
        let me = &sim.players[self.slot];
        let foe = &sim.players[1 - self.slot];
        let short_range = me.stats.bullet_life < BULLET_LIFE;
        let ideal = if short_range { 90.0 } else { 300.0 };
        let r = me.stats.radius + PLAYER_WALL_GAP;
        let mut best = (f32::MIN, V2::default());
        for k in 0..=DIRS {
            let dir = if k == DIRS {
                V2::default()
            } else {
                V2::from_angle(k as f32 * std::f32::consts::TAU / DIRS as f32)
            };
            let at = me.pos + dir * REPLAN_STEP;
            let mut score = self.rng.unit() * 25.0;
            if k != DIRS && (blocked(&sim.walls, at, r) || blocked(&sim.walls, me.pos + dir * (REPLAN_STEP / 2.0), r)) {
                score -= 1000.0;
            }
            score -= ((foe.pos - at).len() - ideal).abs() * 0.25;
            // 急な切り返しを減らして、自然な動きにする
            score += dir.dot(self.dir) * 12.0;
            if !clear && can_see(sim, at, foe.pos) {
                score += 60.0;
            }
            if k == DIRS {
                score -= 20.0;
            }
            if self.skill.dodges {
                let hits = sim.bullets.iter().filter(|b| self.dangerous(b) && passes_near(b, at, r + 8.0, 30.0)).count();
                score -= hits.min(6) as f32 * 45.0;
            }
            if score > best.0 {
                best = (score, dir);
            }
        }
        best.1
    }

    fn dangerous(&self, b: &Bullet) -> bool {
        b.owner as usize != self.slot || b.age > BULLET_SAFE_TIME
    }

    fn threat(&self, sim: &Sim, within: f32) -> bool {
        let me = &sim.players[self.slot];
        sim.bullets.iter().any(|b| self.dangerous(b) && passes_near(b, me.pos, me.stats.radius + b.radius, within))
    }
}

/// 弾がこのまま`frames`フレーム直進したとき、`p`の周囲を通るか
fn passes_near(b: &Bullet, p: V2, r: f32, frames: f32) -> bool {
    let speed_sq = b.vel.len_sq();
    let t = ((p - b.pos).dot(b.vel) / speed_sq).clamp(0.0, frames);
    (b.pos + b.vel * t - p).len_sq() < r * r
}

fn can_see(sim: &Sim, a: V2, b: V2) -> bool {
    !sim.walls.iter().any(|w| {
        let (lo, hi) = (w.a, w.b);
        let (along0, cross0, along_d, cross_d, line) = if w.is_horizontal() {
            (a.x, a.y, b.x - a.x, b.y - a.y, lo.y)
        } else {
            (a.y, a.x, b.y - a.y, b.x - a.x, lo.x)
        };
        if cross_d == 0.0 {
            return false;
        }
        let t = (line - cross0) / cross_d;
        let at = along0 + along_d * t;
        let (s, e) = if w.is_horizontal() { (lo.x, hi.x) } else { (lo.y, hi.y) };
        (0.0..=1.0).contains(&t) && at >= s - 5.0 && at <= e + 5.0
    })
}

fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    let r = a.rem_euclid(t);
    if r > t / 2.0 {
        r - t
    } else {
        r
    }
}

/// 画面側から使う、目標の向きへの角度差
pub fn angle_diff(from: f32, to: f32) -> f32 {
    wrap(to - from)
}
