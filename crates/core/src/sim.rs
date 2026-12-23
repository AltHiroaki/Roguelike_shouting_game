use crate::ability::Ability;
use crate::bullet::{flags, Bullet, Contact};
use crate::consts::*;
use crate::input::Input;
use crate::map::{blocked, MapKind, Wall};
use crate::math::{v2, V2};
use crate::player::Player;
use crate::rng::Rng;
use crate::stats::Spread;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// 開始前のカウントダウン
    Countdown,
    Playing,
    /// KOの余韻。`winner`が`None`なら相打ち
    RoundEnd { winner: Option<u8> },
    /// 敗者がカードを選んでいる
    Select { loser: u8, offers: [Ability; 3] },
    MatchOver { winner: u8 },
}

/// 効果音やエフェクトのきっかけ。対戦の結果には影響しない。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Shot { who: u8, pos: V2, dir: f32 },
    Hit { who: u8, pos: V2, damage: i32, guarded: bool },
    DamageOverTime { who: u8, pos: V2, damage: i32 },
    Heal { who: u8, pos: V2, amount: i32 },
    Bounce { pos: V2 },
    BulletGone { pos: V2 },
    Guard { who: u8, pos: V2 },
    Teleport { who: u8, from: V2, to: V2 },
    TheWorld { who: u8, pos: V2 },
    ReloadDone { who: u8 },
    Knockout { who: u8, pos: V2 },
    CountdownTick { left: u8 },
    RoundStart,
    Picked { who: u8, ability: Ability },
    MatchOver { winner: u8 },
}

/// 1試合の全状態。`clone`して保存し、いつでも巻き戻せる。
#[derive(Clone, Debug, PartialEq)]
pub struct Sim {
    pub frame: u32,
    pub phase: Phase,
    /// 今のフェーズに入ってからのフレーム数
    pub phase_time: u16,
    pub players: [Player; 2],
    pub bullets: Vec<Bullet>,
    pub map: MapKind,
    pub walls: Vec<Wall>,
    pub rng: Rng,
    /// 直前の[`Sim::step`]で起きたこと
    pub events: Vec<Event>,
    ready: [bool; 2],
}

impl Sim {
    pub fn new(map: MapKind, seed: u64) -> Sim {
        Sim {
            frame: 0,
            phase: Phase::Countdown,
            phase_time: 0,
            players: [Player::new(0), Player::new(1)],
            bullets: Vec::with_capacity(256),
            map,
            walls: map.walls(),
            rng: Rng(seed),
            events: Vec::new(),
            ready: [false; 2],
        }
    }

    /// メモリを使い回しながら`src`の内容に置き換える(巻き戻し用)
    pub fn copy_from(&mut self, src: &Sim) {
        let (mut bullets, mut walls, mut events) =
            (std::mem::take(&mut self.bullets), std::mem::take(&mut self.walls), std::mem::take(&mut self.events));
        bullets.clone_from(&src.bullets);
        walls.clone_from(&src.walls);
        events.clone_from(&src.events);
        *self = Sim { bullets, walls, events, ..*src };
    }

    /// 1/60秒進める。同じ状態と入力からは、どの端末でも同じ結果になる。
    pub fn step(&mut self, inputs: [Input; 2]) {
        self.frame += 1;
        self.phase_time = self.phase_time.saturating_add(1);
        self.events.clear();
        for p in &mut self.players {
            p.prev = p.pos;
        }

        match self.phase {
            Phase::Countdown => {
                for (p, i) in self.players.iter_mut().zip(inputs) {
                    p.aim = i.aim_radians();
                    // カウントダウン中から押していた射撃で暴発させない
                    p.fire_held = i.has(Input::FIRE);
                }
                let left = COUNTDOWN.saturating_sub(self.phase_time);
                if left == 0 {
                    self.enter(Phase::Playing);
                    self.events.push(Event::RoundStart);
                } else if (left + 1) % 30 == 0 {
                    self.events.push(Event::CountdownTick { left: ((left + 1) / 30) as u8 });
                }
            }
            Phase::Playing => {
                for (i, input) in inputs.into_iter().enumerate() {
                    self.update_player(i, input);
                }
                self.update_bullets();
                self.check_knockout();
            }
            Phase::RoundEnd { winner } => {
                self.drift_bullets();
                if self.phase_time >= ROUND_END {
                    self.after_round(winner);
                }
            }
            Phase::Select { loser, offers } => {
                let choice = inputs[loser as usize].choice as usize;
                let picked = if (1..=3).contains(&choice) {
                    Some(offers[choice - 1])
                } else if self.phase_time >= SELECT_LIMIT {
                    Some(offers[self.rng.below(3)])
                } else {
                    None
                };
                if let Some(ability) = picked {
                    self.players[loser as usize].gain(ability);
                    self.events.push(Event::Picked { who: loser, ability });
                    self.start_round();
                }
            }
            Phase::MatchOver { .. } => {
                for (r, i) in self.ready.iter_mut().zip(inputs) {
                    *r |= i.has(Input::REMATCH);
                }
                if self.ready == [true; 2] {
                    let next = Sim::new(self.map, self.rng.next_u64());
                    *self = Sim { frame: self.frame, ..next };
                }
            }
        }
    }

    pub fn wants_rematch(&self, slot: usize) -> bool {
        self.ready[slot]
    }

    /// 端末間で状態が一致しているかを確かめるための要約値
    pub fn checksum(&self) -> u32 {
        let mut h = 0x811C_9DC5u32;
        let mut add = |v: u32| {
            for b in v.to_le_bytes() {
                h = (h ^ b as u32).wrapping_mul(0x0100_0193);
            }
        };
        add(self.frame);
        add(self.phase_time as u32);
        add(self.rng.0 as u32);
        add(self.bullets.len() as u32);
        for p in &self.players {
            add(p.pos.x.to_bits());
            add(p.pos.y.to_bits());
            add(p.hp as u32);
            add(p.ammo as u32 | (p.wins as u32) << 16 | (p.loadout.len() as u32) << 24);
        }
        for b in &self.bullets {
            add(b.pos.x.to_bits());
            add(b.pos.y.to_bits());
        }
        h
    }

    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.phase_time = 0;
    }

    fn start_round(&mut self) {
        self.bullets.clear();
        for (i, p) in self.players.iter_mut().enumerate() {
            p.reset_for_round(i);
        }
        self.enter(Phase::Countdown);
    }

    // ---------------------------------------------------------------- 進行

    fn check_knockout(&mut self) {
        let down = [self.players[0].hp <= 0, self.players[1].hp <= 0];
        if down == [false; 2] {
            return;
        }
        for (i, p) in self.players.iter_mut().enumerate() {
            if down[i] {
                p.hp = 0;
                self.events.push(Event::Knockout { who: i as u8, pos: p.pos });
            }
        }
        let winner = match down {
            [true, true] => None,
            [true, false] => Some(1),
            _ => Some(0),
        };
        if let Some(w) = winner {
            self.players[w as usize].wins += 1;
        }
        self.enter(Phase::RoundEnd { winner });
    }

    fn after_round(&mut self, winner: Option<u8>) {
        self.bullets.clear();
        match winner {
            // 相打ちはどちらの勝ちにもせず、やり直す
            None => self.start_round(),
            Some(w) if self.players[w as usize].wins >= MAX_WINS => {
                self.ready = [false; 2];
                self.enter(Phase::MatchOver { winner: w });
                self.events.push(Event::MatchOver { winner: w });
            }
            Some(w) => {
                let loser = 1 - w;
                let offers = self.draw_offers(loser as usize);
                self.enter(Phase::Select { loser, offers });
            }
        }
    }

    fn draw_offers(&mut self, slot: usize) -> [Ability; 3] {
        let p = &self.players[slot];
        let mut pool: Vec<Ability> =
            Ability::ALL.iter().copied().filter(|&a| a.stackable() || !p.has(a)).collect();
        std::array::from_fn(|_| pool.swap_remove(self.rng.below(pool.len())))
    }

    // ---------------------------------------------------------- プレイヤー

    fn update_player(&mut self, i: usize, input: Input) {
        self.players[i].aim = input.aim_radians();
        self.tick_guard(i);
        if input.has(Input::GUARD) && self.players[i].guard_wait == 0 && !self.players[i].is_guarding() {
            self.start_guard(i, true);
        }
        self.tick_status(i);
        self.move_player(i, input);
        self.tick_weapon(i, input);
    }

    fn tick_guard(&mut self, i: usize) {
        let p = &mut self.players[i];
        p.guard_left = p.guard_left.saturating_sub(1);
        p.guard_wait = p.guard_wait.saturating_sub(1);
        p.invisible = p.invisible.saturating_sub(1);
        if p.second_guard > 0 {
            p.second_guard -= 1;
            if p.second_guard == 0 {
                p.guard_left = GUARD_TIME;
                self.events.push(Event::Guard { who: i as u8, pos: p.pos });
            }
        }
    }

    /// `with_skills`が偽なら、ガードだけを出して連動する能力と待ち時間には触れない
    fn start_guard(&mut self, i: usize, with_skills: bool) {
        let who = i as u8;
        let p = &mut self.players[i];
        p.guard_left = GUARD_TIME;
        self.events.push(Event::Guard { who, pos: p.pos });
        if !with_skills {
            return;
        }
        p.guard_wait = p.stats.guard_cooldown;
        if p.has(Ability::TacReload) {
            p.ammo = p.stats.max_ammo;
            p.reload_left = 0;
        }
        if p.has(Ability::ExcDefense) {
            p.second_guard = EXC_DEFENSE_DELAY;
        }
        if p.has(Ability::Invisible) {
            p.invisible = INVISIBLE_TIME;
        }
        if p.has(Ability::SelfRegen) {
            let amount = (p.stats.max_hp as f32 * REGEN_RATE) as i32;
            p.heal(amount);
            self.events.push(Event::Heal { who, pos: p.pos, amount });
        }
        if p.has(Ability::Teleport) {
            let r = p.stats.radius + PLAYER_WALL_GAP;
            let mut to = p.pos + V2::from_angle(p.aim) * TELEPORT_DISTANCE;
            to.x = to.x.clamp(r, ARENA_W - r);
            to.y = to.y.clamp(r, ARENA_H - r);
            if !blocked(&self.walls, to, r) {
                self.events.push(Event::Teleport { who, from: p.pos, to });
                p.pos = to;
                p.prev = to;
            }
        }
        if p.has(Ability::TheWorld) {
            let pos = p.pos;
            self.bullets.retain(|b| {
                b.owner == who || (b.pos - pos).len_sq() >= THE_WORLD_RANGE * THE_WORLD_RANGE
            });
            self.events.push(Event::TheWorld { who, pos });
        }
    }

    fn tick_status(&mut self, i: usize) {
        let frame = self.frame;
        let p = &mut self.players[i];
        let mut dot = 0;
        if p.delayed_damage > 0 && frame % DELAY_INTERVAL == 0 {
            let bleed = (p.delayed_damage / 10 + 1).min(p.delayed_damage);
            p.delayed_damage -= bleed;
            dot += bleed;
        }
        if p.poison > 0 {
            if frame % POISON_INTERVAL == 0 {
                dot += p.poison_stack * POISON_DAMAGE_PER_STACK;
            }
            p.poison -= 1;
            if p.poison == 0 {
                p.poison_stack = 0;
            }
        }
        if dot > 0 {
            p.hp -= dot;
            self.events.push(Event::DamageOverTime { who: i as u8, pos: p.pos, damage: dot });
        }
        p.cold = p.cold.saturating_sub(1);
        p.thirst = p.thirst.saturating_sub(1);
        if p.confidence > 0 {
            p.confidence -= 1;
            if p.confidence == 0 && p.hp > 0 {
                p.hp = (p.hp + CONFIDENCE_HP - 1) / CONFIDENCE_HP;
            }
        }
    }

    fn move_player(&mut self, i: usize, input: Input) {
        let axis = |neg, pos| input.has(pos) as i32 as f32 - input.has(neg) as i32 as f32;
        let mut dir = v2(axis(Input::LEFT, Input::RIGHT), axis(Input::UP, Input::DOWN));
        if dir.x != 0.0 && dir.y != 0.0 {
            dir = dir * std::f32::consts::FRAC_1_SQRT_2;
        }
        let p = &mut self.players[i];
        let r = p.stats.radius + PLAYER_WALL_GAP;
        let speed = p.current_speed();
        // 速い状態でも薄い壁を飛び越えないよう、短く区切って動かす
        let n = (speed / 4.0).ceil().max(1.0) as u32;
        let d = dir * (speed / n as f32);
        for _ in 0..n {
            let nx = v2(p.pos.x + d.x, p.pos.y);
            if !blocked(&self.walls, nx, r) {
                p.pos = nx;
            }
            let ny = v2(p.pos.x, p.pos.y + d.y);
            if !blocked(&self.walls, ny, r) {
                p.pos = ny;
            }
        }
    }

    // ---------------------------------------------------------------- 武器

    fn tick_weapon(&mut self, i: usize, input: Input) {
        let p = &mut self.players[i];
        p.fire_wait = p.fire_wait.saturating_sub(1);
        if p.reload_left > 0 {
            p.reload_left -= 1;
            if p.reload_left == 0 {
                p.ammo = p.stats.max_ammo;
                self.events.push(Event::ReloadDone { who: i as u8 });
            }
        } else if input.has(Input::RELOAD) && p.ammo < p.stats.max_ammo && p.burst_left == 0 {
            p.reload_left = p.stats.reload;
        }

        // 押した瞬間だけ反応し、連射間隔の待ち中なら少しの間覚えておく
        let fire = input.has(Input::FIRE);
        p.fire_buffer = if fire && !p.fire_held { FIRE_BUFFER } else { p.fire_buffer.saturating_sub(1) };
        p.fire_held = fire;

        if p.burst_left > 0 {
            p.burst_wait -= 1;
            if p.burst_wait == 0 {
                p.burst_left -= 1;
                p.burst_wait = BURST_INTERVAL;
                self.shoot(i);
            }
        }

        let p = &mut self.players[i];
        if p.fire_buffer > 0 && p.fire_wait == 0 && !p.is_reloading() && p.ammo > 0 {
            p.fire_buffer = 0;
            p.fire_wait = p.stats.fire_interval;
            p.ammo -= 1;
            p.burst_left = p.stats.burst - 1;
            p.burst_wait = BURST_INTERVAL;
            if p.ammo == 0 {
                p.reload_left = p.stats.reload;
            }
            let emergency = p.ammo == 0 && p.has(Ability::Emergency) && !p.is_guarding();
            let ready = p.guard_wait == 0;
            self.shoot(i);
            if emergency {
                self.start_guard(i, ready);
            }
        }
    }

    fn shoot(&mut self, i: usize) {
        let p = &self.players[i];
        let s = p.stats;
        self.events.push(Event::Shot { who: i as u8, pos: p.pos, dir: p.aim });
        for n in 0..s.pellets {
            if self.bullets.len() >= MAX_BULLETS {
                break;
            }
            let (mut angle, mut speed) = (p.aim, s.bullet_speed);
            if s.pellets > 1 {
                match s.spread {
                    Spread::Fan => angle += (n as f32 - (s.pellets - 1) as f32 / 2.0) * 0.2,
                    Spread::Random(range) => {
                        angle += self.rng.range(-0.5, 0.5) * range;
                        speed *= self.rng.range(0.9, 1.1);
                    }
                }
            }
            self.bullets.push(Bullet {
                pos: p.pos,
                prev: p.pos,
                vel: V2::from_angle(angle) * speed,
                radius: BULLET_SIZE / 2.0,
                damage: s.damage,
                owner: i as u8,
                flags: s.bullet_flags,
                bounces_left: s.bounces,
                age: 0,
                life: s.bullet_life,
            });
        }
    }

    // ------------------------------------------------------------------ 弾

    fn update_bullets(&mut self) {
        let mut bullets = std::mem::take(&mut self.bullets);
        bullets.retain_mut(|b| self.update_bullet(b, true));
        self.bullets = bullets;
    }

    /// 決着後の余韻では、弾は飛び続けるが誰にも当たらない
    fn drift_bullets(&mut self) {
        let mut bullets = std::mem::take(&mut self.bullets);
        bullets.retain_mut(|b| self.update_bullet(b, false));
        self.bullets = bullets;
    }

    /// 弾を1フレーム進める。消えるなら`false`
    fn update_bullet(&mut self, b: &mut Bullet, can_hit: bool) -> bool {
        b.prev = b.pos;
        b.age += 1;
        if b.age >= b.life {
            return false;
        }
        let n = b.substeps();
        for _ in 0..n {
            match b.advance(n, &self.walls) {
                Contact::None => {}
                Contact::Bounced => self.events.push(Event::Bounce { pos: b.pos }),
                Contact::Stopped => {
                    self.events.push(Event::BulletGone { pos: b.pos });
                    return false;
                }
            }
            if can_hit {
                for i in 0..2 {
                    if b.owner as usize == i && b.age <= BULLET_SAFE_TIME {
                        continue;
                    }
                    let reach = self.players[i].stats.radius + b.radius;
                    if (b.pos - self.players[i].pos).len_sq() < reach * reach {
                        self.hit(i, b);
                        return false;
                    }
                }
            }
        }
        true
    }

    fn hit(&mut self, i: usize, b: &Bullet) {
        let p = &mut self.players[i];
        let guarded = p.is_guarding();
        let mut damage = b.damage as f32;
        if p.has(Ability::BuildUp) {
            damage *= BUILD_UP_DAMAGE_TAKEN;
        }
        if guarded {
            damage *= GUARD_DAMAGE_RATE;
        }
        let damage = (damage as i32).max(1);
        if p.has(Ability::Delay) {
            p.delayed_damage += damage;
        } else {
            p.hp -= damage;
        }
        if b.flags & flags::POISON != 0 {
            p.poison = POISON_TIME;
            p.poison_stack = (p.poison_stack + 1).min(POISON_MAX_STACK);
        }
        if b.flags & flags::COLD != 0 {
            p.cold = COLD_TIME;
        }
        self.events.push(Event::Hit { who: i as u8, pos: b.pos, damage, guarded });

        // 当てた側の能力。自分の弾に当たったときは働かない
        if b.owner as usize == i {
            return;
        }
        let o = &mut self.players[b.owner as usize];
        if o.hp <= 0 {
            return;
        }
        if b.flags & flags::DRAIN != 0 {
            let amount = (b.damage / 2).max(1);
            o.heal(amount);
            self.events.push(Event::Heal { who: b.owner, pos: o.pos, amount });
        }
        if o.has(Ability::Thirst) {
            o.thirst = THIRST_TIME;
        }
        if o.has(Ability::Confidence) {
            if o.confidence == 0 {
                o.hp *= CONFIDENCE_HP;
            }
            o.confidence = CONFIDENCE_TIME;
        }
    }
}
