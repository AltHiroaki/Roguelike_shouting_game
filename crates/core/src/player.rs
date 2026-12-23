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
    /// 先行入力された射撃の有効時間
    pub fire_buffer: u16,
    pub fire_held: bool,

    // --- ガード ---
    pub guard_left: u16,
    pub guard_wait: u16,
    pub second_guard: u16,
    pub invisible: u16,

    // --- 状態異常 ---
    pub poison: u16,
    pub poison_stack: i32,
    pub cold: u16,
    pub thirst: u16,
    pub confidence: u16,
    pub delayed_damage: i32,
}

impl Player {
    pub fn new(slot: usize) -> Player {
        let loadout = Loadout::default();
        let stats = Stats::new(&loadout);
        let mut p = Player {
            pos: V2::default(),
            prev: V2::default(),
            aim: 0.0,
            hp: 0,
            wins: 0,
            loadout,
            stats,
            ammo: 0,
            reload_left: 0,
            fire_wait: 0,
            burst_left: 0,
            burst_wait: 0,
            fire_buffer: 0,
            fire_held: false,
            guard_left: 0,
            guard_wait: 0,
            second_guard: 0,
            invisible: 0,
            poison: 0,
            poison_stack: 0,
            cold: 0,
            thirst: 0,
            confidence: 0,
            delayed_damage: 0,
        };
        p.reset_for_round(slot);
        p
    }

    /// 勝ち数と能力だけを残して、ラウンド開始時の状態に戻す
    pub fn reset_for_round(&mut self, slot: usize) {
        let (pos, aim) = if slot == 0 {
            (v2(SPAWN_MARGIN, SPAWN_MARGIN), 0.0)
        } else {
            (v2(ARENA_W - SPAWN_MARGIN, ARENA_H - SPAWN_MARGIN), std::f32::consts::PI)
        };
        self.pos = pos;
        self.prev = pos;
        self.aim = aim;
        self.hp = self.stats.max_hp;
        self.ammo = self.stats.max_ammo;
        self.reload_left = 0;
        self.fire_wait = 0;
        self.burst_left = 0;
        self.burst_wait = 0;
        self.fire_buffer = 0;
        self.guard_left = 0;
        self.guard_wait = 0;
        self.second_guard = 0;
        self.invisible = 0;
        self.poison = 0;
        self.poison_stack = 0;
        self.cold = 0;
        self.thirst = 0;
        self.confidence = 0;
        self.delayed_damage = 0;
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
    pub fn is_reloading(&self) -> bool {
        self.reload_left > 0
    }
    pub fn current_speed(&self) -> f32 {
        let mut s = self.stats.speed;
        if self.cold > 0 {
            s *= COLD_SPEED;
        }
        if self.thirst > 0 {
            s *= THIRST_SPEED;
        }
        s
    }
    /// 自信過剰などで上限を超えているHPは、回復で減らさない
    pub fn heal(&mut self, amount: i32) {
        if self.hp > 0 {
            self.hp = (self.hp + amount).min(self.stats.max_hp.max(self.hp));
        }
    }
}
