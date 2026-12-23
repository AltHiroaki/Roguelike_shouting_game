use crate::ability::{Ability, Loadout};
use crate::consts::*;
use crate::math::{v2, V2};
use crate::stats::Stats;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Player {
    pub pos: V2,
    /// 1フレーム前の位置(描画の補間用)
    pub prev: V2,
    pub aim: f32,
    pub hp: i32,
    pub wins: u8,
    pub loadout: Loadout,
    pub stats: Stats,

    // --- 武器 ---
    pub ammo: i32,
    /// リロードの残り時間。0ならリロードしていない
    pub reload_left: u16,
    pub fire_wait: u16,
    pub burst_left: u8,
    pub burst_wait: u16,
    /// この連射の威力の倍率。引き金を引いたときに決まる
    pub burst_power: f32,
    /// 次に出る弾の順番(三位一体)
    pub volley: u8,
    /// 先行入力された射撃の有効時間
    pub fire_buffer: u16,
    pub fire_held: bool,

    // --- ガード ---
    pub guard_left: u16,
    pub guard_wait: u16,
    /// 透明化の残り時間
    pub invisible: u16,
    /// 時間を止めていられる残り時間(“世界”)
    pub world: u16,
    /// 回復の陣(自己再生)
    pub zone: V2,
    pub zone_left: u16,
    /// 次の1発が強くなる(戦術リロード)
    pub charged: bool,
    /// 緊急防御をこのラウンドで使った
    pub last_stand_used: bool,
    /// 緊急防御で踏みとどまっている残り時間。この間はHPが1より減らない
    pub last_stand: u16,

    // --- 状態 ---
    /// 反動や吹き飛びで動く速さ
    pub push: V2,
    pub poison: u16,
    pub poison_stack: i32,
    pub cold: u16,
    pub cold_hits: u8,
    pub frozen: u16,
    pub freeze_immune: u16,
    pub thirst: u16,
    pub thirst_stack: u8,
    /// 自信を取り戻すまでの残り時間。0なら自信がある
    pub confidence: u16,
    pub delayed_damage: i32,
    /// 走り続けている時間(韋駄天)
    pub run: u16,
    /// 立ち止まっている時間(ビルドアップ)
    pub still: u16,
}

impl Player {
    pub fn new(slot: usize) -> Player {
        let loadout = Loadout::default();
        let stats = Stats::new(&loadout);
        let mut p = Player::fresh(loadout, stats, 0);
        p.reset_for_round(slot);
        p
    }

    fn fresh(loadout: Loadout, stats: Stats, wins: u8) -> Player {
        Player {
            pos: V2::default(),
            prev: V2::default(),
            aim: 0.0,
            hp: stats.max_hp,
            wins,
            loadout,
            stats,
            ammo: stats.max_ammo,
            reload_left: 0,
            fire_wait: 0,
            burst_left: 0,
            burst_wait: 0,
            burst_power: 1.0,
            volley: 0,
            fire_buffer: 0,
            fire_held: false,
            guard_left: 0,
            guard_wait: 0,
            invisible: 0,
            world: 0,
            zone: V2::default(),
            zone_left: 0,
            charged: false,
            last_stand_used: false,
            last_stand: 0,
            push: V2::default(),
            poison: 0,
            poison_stack: 0,
            cold: 0,
            cold_hits: 0,
            frozen: 0,
            freeze_immune: 0,
            thirst: 0,
            thirst_stack: 0,
            confidence: 0,
            delayed_damage: 0,
            run: 0,
            still: 0,
        }
    }

    /// 勝ち数と能力だけを残して、ラウンド開始時の状態に戻す
    pub fn reset_for_round(&mut self, slot: usize) {
        let (pos, aim) = if slot == 0 {
            (v2(SPAWN_MARGIN, SPAWN_MARGIN), 0.0)
        } else {
            (v2(ARENA_W - SPAWN_MARGIN, ARENA_H - SPAWN_MARGIN), std::f32::consts::PI)
        };
        *self = Player { pos, prev: pos, aim, fire_held: self.fire_held, ..Player::fresh(self.loadout, self.stats, self.wins) };
    }

    pub fn gain(&mut self, a: Ability) {
        self.loadout.push(a);
        self.stats = Stats::new(&self.loadout);
    }
    pub fn has(&self, a: Ability) -> bool {
        self.loadout.has(a)
    }
    pub fn is_guarding(&self) -> bool {
        self.guard_left > 0
    }
    /// リロードが終わるまで撃てない状態か
    pub fn is_reloading(&self) -> bool {
        self.reload_left > 0 && !self.stats.auto_load
    }
    /// 韋駄天で最高速になっている
    pub fn is_sprinting(&self) -> bool {
        self.run >= RUN_TIME
    }
    /// ビルドアップで構えている
    pub fn is_braced(&self) -> bool {
        self.still >= BRACE_TIME && self.has(Ability::BuildUp)
    }
    /// 自信過剰で強気になっている
    pub fn is_confident(&self) -> bool {
        self.confidence == 0 && self.has(Ability::Confidence)
    }
    pub fn current_speed(&self) -> f32 {
        if self.frozen > 0 {
            return 0.0;
        }
        let mut s = self.stats.speed;
        if self.cold > 0 {
            s *= COLD_SPEED;
        }
        if self.invisible > 0 {
            s *= INVISIBLE_SPEED;
        }
        s *= 1.0 + RUN_SPEED * self.run as f32 / RUN_TIME as f32;
        s * (1.0 + THIRST_RATE * self.thirst_stack as f32)
    }
    pub fn heal(&mut self, amount: i32) {
        if self.hp > 0 {
            self.hp = (self.hp + amount).min(self.stats.max_hp);
        }
    }
}
