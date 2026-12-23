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
    Explosion { who: u8, pos: V2, radius: f32 },
    /// 緊急防御で踏みとどまった
    LastStand { who: u8, pos: V2 },
    Frozen { who: u8, pos: V2 },
    /// 専守防衛で弾をはね返した
    Deflect { who: u8, pos: V2 },
    /// 小型化で弾がかすった
    Graze { who: u8, pos: V2 },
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
                // “世界”を使った側だけが動ける。同時に使ったときは両方動ける
                let stopped = [1, 0].map(|other| self.players[other].world > 0);
                for (i, input) in inputs.into_iter().enumerate() {
                    if stopped[i] && self.players[i].world == 0 {
                        // 止まっている間から押していた射撃で、動いた瞬間に暴発させない
                        self.players[i].fire_held = input.has(Input::FIRE);
                    } else {
                        self.update_player(i, input);
                    }
                }
                if self.time_stopped() {
                    self.bullets.iter_mut().for_each(|b| b.prev = b.pos);
                } else {
                    self.update_bullets();
                }
                for p in &mut self.players {
                    p.world = p.world.saturating_sub(1);
                }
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

    /// “世界”で時間が止まっているか
    pub fn time_stopped(&self) -> bool {
        self.players.iter().any(|p| p.world > 0)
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
            self.start_guard(i);
        }
        self.tick_status(i);
        self.move_player(i, input);
        self.tick_weapon(i, input);
    }

    fn tick_guard(&mut self, i: usize) {
        let p = &mut self.players[i];
        if p.world == 0 {
            // 時を止めている間は、自分を守る時間も減らない
            p.guard_left = p.guard_left.saturating_sub(1);
        }
        p.guard_wait = p.guard_wait.saturating_sub(1);
        p.last_stand = p.last_stand.saturating_sub(1);
        p.invisible = p.invisible.saturating_sub(1);
    }

    fn start_guard(&mut self, i: usize) {
        let who = i as u8;
        let p = &mut self.players[i];
        let from = p.pos;
        p.guard_left = GUARD_TIME;
        p.guard_wait = p.stats.guard_cooldown;
        p.poison = 0;
        p.poison_stack = 0;
        self.events.push(Event::Guard { who, pos: from });
        if p.has(Ability::TacReload) {
            p.ammo = p.stats.max_ammo;
            p.reload_left = 0;
            p.charged = true;
        }
        if p.has(Ability::Invisible) {
            p.invisible = INVISIBLE_TIME;
        }
        if p.has(Ability::SelfRegen) {
            p.zone = from;
            p.zone_left = ZONE_TIME;
        }
        if p.has(Ability::TheWorld) {
            p.world = WORLD_TIME;
            self.events.push(Event::TheWorld { who, pos: from });
        }
        if p.has(Ability::Teleport) {
            let r = p.stats.radius + PLAYER_WALL_GAP;
            let mut to = from + V2::from_angle(p.aim) * TELEPORT_DISTANCE;
            to.x = to.x.clamp(r, ARENA_W - r);
            to.y = to.y.clamp(r, ARENA_H - r);
            if !blocked(&self.walls, to, r) {
                p.pos = to;
                p.prev = to;
                self.events.push(Event::Teleport { who, from, to });
                self.explode(i, from, TELEPORT_BLAST_RADIUS, TELEPORT_BLAST_DAMAGE, 0);
            }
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
        p.cold = p.cold.saturating_sub(1);
        if p.cold == 0 {
            p.cold_hits = 0;
        }
        p.frozen = p.frozen.saturating_sub(1);
        p.freeze_immune = p.freeze_immune.saturating_sub(1);
        p.thirst = p.thirst.saturating_sub(1);
        if p.thirst == 0 {
            p.thirst_stack = 0;
        }
        p.confidence = p.confidence.saturating_sub(1);
        if p.zone_left > 0 {
            p.zone_left -= 1;
            let amount = ((p.stats.max_hp as f32 * ZONE_HEAL).round() as i32).min(p.stats.max_hp - p.hp);
            let inside = (p.pos - p.zone).len_sq() < ZONE_RADIUS * ZONE_RADIUS;
            if inside && amount > 0 && p.zone_left % ZONE_INTERVAL == 0 {
                p.heal(amount);
                self.events.push(Event::Heal { who: i as u8, pos: p.pos, amount });
            }
        }
        if dot > 0 {
            let pos = self.players[i].pos;
            self.events.push(Event::DamageOverTime { who: i as u8, pos, damage: dot });
            self.lose_hp(i, dot);
        }
    }

    fn move_player(&mut self, i: usize, input: Input) {
        let axis = |neg, pos| input.has(pos) as i32 as f32 - input.has(neg) as i32 as f32;
        let mut dir = v2(axis(Input::LEFT, Input::RIGHT), axis(Input::UP, Input::DOWN));
        if dir.x != 0.0 && dir.y != 0.0 {
            dir = dir * std::f32::consts::FRAC_1_SQRT_2;
        }
        let p = &mut self.players[i];
        let moving = dir != V2::default() && p.frozen == 0;
        p.still = if moving { 0 } else { p.still.saturating_add(1) };
        p.run = match (moving, p.has(Ability::Idaten)) {
            (true, true) => (p.run + 1).min(RUN_TIME),
            _ => p.run.saturating_sub(6),
        };
        let r = p.stats.radius + PLAYER_WALL_GAP;
        let step = dir * p.current_speed() + p.push;
        p.push = p.push * PUSH_KEEP;
        if p.push.len_sq() < 0.01 {
            p.push = V2::default();
        }
        // 速い状態でも薄い壁を飛び越えないよう、短く区切って動かす
        let n = (step.len() / 4.0).ceil().max(1.0) as u32;
        let d = step * (1.0 / n as f32);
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
        let frame = self.frame;
        let p = &mut self.players[i];
        p.fire_wait = p.fire_wait.saturating_sub(1);
        if p.reload_left > 0 {
            // 渇望で重なった分だけ、ときどき余分に進める
            let bonus = frame * p.thirst_stack as u32 % 10 < p.thirst_stack as u32;
            p.reload_left = p.reload_left.saturating_sub(1 + bonus as u16);
            if p.reload_left == 0 {
                p.ammo = if p.stats.auto_load { p.ammo + 1 } else { p.stats.max_ammo };
                if p.ammo >= p.stats.max_ammo {
                    self.events.push(Event::ReloadDone { who: i as u8 });
                }
            }
        } else if input.has(Input::RELOAD) && p.ammo < p.stats.max_ammo && p.burst_left == 0 {
            p.reload_left = p.stats.reload;
        }
        if p.stats.auto_load && p.reload_left == 0 && p.ammo < p.stats.max_ammo {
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
                let finish = if p.burst_left == 0 { BURST_FINISH } else { 1.0 };
                self.shoot(i, finish);
            }
        }

        let p = &mut self.players[i];
        if p.fire_buffer > 0 && p.fire_wait == 0 && !p.is_reloading() && p.ammo > 0 {
            p.fire_buffer = 0;
            p.fire_wait = p.stats.fire_interval;
            p.ammo -= 1;
            p.burst_left = p.stats.burst - 1;
            p.burst_wait = BURST_INTERVAL;
            p.volley = (p.volley + 1) % 3;
            p.burst_power = take_shot_power(p);
            let last = p.ammo == 0;
            if last && !p.stats.auto_load {
                p.reload_left = p.stats.reload;
            }
            if p.stats.bullet_flags & flags::KNOCK != 0 {
                p.push += V2::from_angle(p.aim) * -SHOTGUN_RECOIL;
            }
            self.shoot(i, 1.0);
            if last && self.players[i].has(Ability::Danmaku) {
                self.shoot_ring(i);
            }
        }
    }

    fn shoot(&mut self, i: usize, power: f32) {
        let p = &self.players[i];
        let (pos, aim, s) = (p.pos, p.aim, p.stats);
        let (mut pellets, mut fast, mut heavy) = (s.pellets, 1.0, (1.0, 1.0));
        if p.has(Ability::ThreeInOne) {
            match p.volley {
                1 => pellets += 2,
                2 => fast = TRIO_SPEED,
                _ => heavy = (TRIO_DAMAGE, TRIO_SIZE),
            }
        }
        let base = Bullet {
            pos,
            prev: pos,
            vel: V2::default(),
            radius: s.bullet_radius * heavy.1,
            damage: s.damage * p.burst_power * power * heavy.0,
            owner: i as u8,
            flags: s.bullet_flags,
            bounces_left: s.bounces,
            age: 0,
            life: s.bullet_life,
        };
        self.events.push(Event::Shot { who: i as u8, pos, dir: aim });
        for n in 0..pellets {
            let (mut angle, mut speed) = (aim, s.bullet_speed * fast);
            if pellets > 1 {
                match s.spread {
                    Spread::Fan => angle += (n as f32 - (pellets - 1) as f32 / 2.0) * 0.2,
                    Spread::Random(range) => {
                        angle += self.rng.range(-0.5, 0.5) * range;
                        speed *= self.rng.range(0.9, 1.1);
                    }
                }
            }
            self.add_bullet(Bullet { vel: V2::from_angle(angle) * speed, ..base });
        }
    }

    /// 弾幕の最後の1発。全方位に撃つ
    fn shoot_ring(&mut self, i: usize) {
        let p = &self.players[i];
        let (pos, aim, s) = (p.pos, p.aim, p.stats);
        let base = Bullet {
            pos,
            prev: pos,
            vel: V2::default(),
            radius: s.bullet_radius,
            damage: s.damage * p.burst_power,
            owner: i as u8,
            flags: s.bullet_flags,
            bounces_left: s.bounces,
            age: 0,
            life: s.bullet_life,
        };
        for n in 0..RING_BULLETS {
            let angle = aim + (n as f32 + 0.5) * std::f32::consts::TAU / RING_BULLETS as f32;
            self.add_bullet(Bullet { vel: V2::from_angle(angle) * s.bullet_speed, ..base });
        }
    }

    fn add_bullet(&mut self, b: Bullet) {
        if self.bullets.len() < MAX_BULLETS {
            self.bullets.push(b);
        }
    }

    // ------------------------------------------------------------------ 弾

    fn update_bullets(&mut self) {
        self.advance_bullets(true);
    }

    /// 決着後の余韻では、弾は飛び続けるが誰にも当たらない
    fn drift_bullets(&mut self) {
        self.advance_bullets(false);
    }

    fn advance_bullets(&mut self, can_hit: bool) {
        let mut bullets = std::mem::take(&mut self.bullets);
        bullets.retain_mut(|b| self.update_bullet(b, can_hit));
        // 処理中に分裂して増えた弾は`self.bullets`に入っている
        bullets.append(&mut self.bullets);
        bullets.truncate(MAX_BULLETS);
        self.bullets = bullets;
    }

    /// 弾を1フレーム進める。消えるなら`false`
    fn update_bullet(&mut self, b: &mut Bullet, can_hit: bool) -> bool {
        b.prev = b.pos;
        b.age += 1;
        if b.age >= b.life {
            return false;
        }
        b.change_speed();
        let n = b.substeps();
        for _ in 0..n {
            match b.advance(n, &self.walls) {
                Contact::None => {}
                Contact::Bounced => {
                    self.events.push(Event::Bounce { pos: b.pos });
                    if b.has(flags::SPLIT) {
                        self.split(b);
                    }
                }
                Contact::Stopped => {
                    self.events.push(Event::BulletGone { pos: b.pos });
                    if can_hit && b.has(flags::BLAST) {
                        self.explode(b.owner as usize, b.pos, BLAST_RADIUS, b.damage * BLAST_RATE, b.flags);
                    }
                    return false;
                }
            }
            if can_hit {
                for i in 0..2 {
                    if b.owner as usize == i && !b.can_hit_owner() {
                        continue;
                    }
                    let reach = self.players[i].stats.radius + b.radius;
                    let gap = (b.pos - self.players[i].pos).len_sq();
                    if gap < reach * reach {
                        if self.try_deflect(i, b) {
                            return true;
                        }
                        self.hit(i, b);
                        return false;
                    }
                    if b.owner as usize != i {
                        self.graze(i, b, gap < (reach + GRAZE_RANGE).powi(2));
                    }
                }
            }
        }
        true
    }

    /// 制御不能: 1発が3発になり、でたらめな向きへ散る
    fn split(&mut self, b: &mut Bullet) {
        b.flags &= !flags::SPLIT;
        let (speed, angle) = (b.vel.len(), b.vel.angle());
        for _ in 0..2 {
            let turned = angle + self.rng.range(-0.5, 0.5) * SPLIT_SPREAD;
            self.add_bullet(Bullet { vel: V2::from_angle(turned) * speed, ..*b });
        }
        b.vel = V2::from_angle(angle + self.rng.range(-0.5, 0.5) * SPLIT_SPREAD) * speed;
    }

    /// 専守防衛: ガード中に当たった弾を、相手に向けてはね返す
    fn try_deflect(&mut self, i: usize, b: &mut Bullet) -> bool {
        let p = &self.players[i];
        if b.owner as usize == i || !p.is_guarding() || !p.has(Ability::ExcDefense) {
            return false;
        }
        let to_foe = (self.players[1 - i].pos - b.pos).angle();
        b.vel = V2::from_angle(to_foe) * b.vel.len().max(BULLET_SPEED);
        b.damage *= DEFLECT_DAMAGE;
        b.owner = i as u8;
        b.age = 0;
        b.flags &= !(flags::MINE | flags::ACCEL | flags::NEAR | flags::GRAZED);
        self.events.push(Event::Deflect { who: i as u8, pos: b.pos });
        true
    }

    /// 小型化: 当たらずに体のすぐ近くを通り過ぎた弾で、弾が補充される
    fn graze(&mut self, i: usize, b: &mut Bullet, near: bool) {
        if near {
            b.flags |= flags::NEAR;
            return;
        }
        if !b.has(flags::NEAR) || b.has(flags::GRAZED) {
            return;
        }
        b.flags |= flags::GRAZED;
        let p = &mut self.players[i];
        if !p.has(Ability::SmallBoy) {
            return;
        }
        if p.is_reloading() {
            // 0にすると補充の処理が飛ばされるので、最後の1フレームは残す
            p.reload_left = p.reload_left.saturating_sub(GRAZE_RELOAD).max(1);
        } else {
            p.ammo = (p.ammo + 1).min(p.stats.max_ammo);
        }
        self.events.push(Event::Graze { who: i as u8, pos: p.pos });
    }

    /// `owner`の相手だけを巻き込む爆発。壁越しにも届く
    fn explode(&mut self, owner: usize, pos: V2, radius: f32, damage: f32, bullet_flags: u16) {
        self.events.push(Event::Explosion { who: owner as u8, pos, radius });
        let foe = &mut self.players[1 - owner];
        let away = foe.pos - pos;
        let reach = radius + foe.stats.radius;
        if away.len_sq() < reach * reach {
            foe.push = V2::from_angle(away.angle()) * BLAST_PUSH;
            self.strike(1 - owner, owner, pos, damage, bullet_flags);
        }
    }

    fn hit(&mut self, i: usize, b: &Bullet) {
        let from = b.owner as usize;
        if from != i {
            let push = match () {
                _ if b.has(flags::BLAST) => BLAST_PUSH,
                _ if b.has(flags::KNOCK) => SHOTGUN_PUSH,
                _ => 0.0,
            };
            if push > 0.0 {
                self.players[i].push = V2::from_angle(b.vel.angle()) * push;
            }
        }
        self.strike(i, from, b.pos, b.damage, b.flags);
    }

    /// `from`の攻撃が`i`に当たったときの処理。ダメージと、両者の能力の効果をまとめて行う
    fn strike(&mut self, i: usize, from: usize, pos: V2, damage: f32, bullet_flags: u16) {
        let who = i as u8;
        let p = &mut self.players[i];
        let guarded = p.is_guarding();
        let mut damage = damage;
        if p.is_braced() {
            damage *= BRACE_TAKEN;
        }
        if guarded {
            damage *= GUARD_DAMAGE_RATE;
        } else {
            if p.is_confident() {
                damage *= CONFIDENCE_TAKEN;
            }
            p.confidence = CONFIDENCE_TIME;
            if bullet_flags & flags::POISON != 0 {
                p.poison = POISON_TIME;
                p.poison_stack = (p.poison_stack + 1).min(POISON_MAX_STACK);
            }
            if bullet_flags & flags::COLD != 0 && p.freeze_immune == 0 {
                p.cold = COLD_TIME;
                p.cold_hits += 1;
                if p.cold_hits >= COLD_HITS {
                    p.cold = 0;
                    p.cold_hits = 0;
                    p.frozen = FREEZE_TIME;
                    p.freeze_immune = FREEZE_IMMUNE;
                    self.events.push(Event::Frozen { who, pos: p.pos });
                }
            }
        }
        let damage = (damage.round() as i32).max(1);
        self.events.push(Event::Hit { who, pos, damage, guarded });
        if self.players[i].has(Ability::Delay) {
            self.players[i].delayed_damage += damage;
        } else {
            self.lose_hp(i, damage);
        }

        // 当てた側の能力。自分の弾に当たったときは働かない
        let o = &mut self.players[from];
        if from == i || o.hp <= 0 {
            return;
        }
        if bullet_flags & flags::DRAIN != 0 {
            let missing = 1.0 - o.hp as f32 / o.stats.max_hp as f32;
            let rate = DRAIN_RATE.0 + (DRAIN_RATE.1 - DRAIN_RATE.0) * missing;
            let amount = ((damage as f32 * rate).round() as i32).max(1);
            o.heal(amount);
            self.events.push(Event::Heal { who: from as u8, pos: o.pos, amount });
        }
        if o.has(Ability::Thirst) {
            o.thirst = THIRST_TIME;
            o.thirst_stack = (o.thirst_stack + 1).min(THIRST_MAX);
        }
        if o.has(Ability::Delay) {
            o.delayed_damage = (o.delayed_damage - (damage as f32 * DELAY_PAYBACK).round() as i32).max(0);
        }
    }

    fn lose_hp(&mut self, i: usize, damage: i32) {
        let p = &mut self.players[i];
        p.hp -= damage;
        if p.last_stand > 0 {
            p.hp = p.hp.max(1);
        }
        if p.hp > 0 || p.last_stand_used || !p.has(Ability::Emergency) {
            return;
        }
        p.last_stand_used = true;
        p.last_stand = LAST_STAND_TIME;
        p.hp = 1;
        p.poison = 0;
        p.poison_stack = 0;
        p.delayed_damage = 0;
        p.guard_left = GUARD_TIME;
        self.events.push(Event::LastStand { who: i as u8, pos: p.pos });
    }
}

/// 引き金を引いた瞬間の状態で決まる威力の倍率。1発限りの強化はここで使い切る
fn take_shot_power(p: &mut Player) -> f32 {
    let mut power = 1.0;
    if p.has(Ability::BigCapacity) {
        // 今撃つ1発は、もう残弾から引かれている
        power += HEAT_DAMAGE * (p.stats.max_ammo - p.ammo - 1) as f32;
    }
    if std::mem::take(&mut p.charged) {
        power *= CHARGE_DAMAGE;
    }
    if std::mem::take(&mut p.invisible) > 0 {
        power *= AMBUSH_DAMAGE;
    }
    if p.is_sprinting() {
        power *= RUN_DAMAGE;
    }
    if p.is_confident() {
        power *= CONFIDENCE_DAMAGE;
    }
    if p.is_braced() {
        power *= BRACE_DAMAGE;
    }
    power
}
