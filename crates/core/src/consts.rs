//! ゲームバランスの調整値。時間の単位はすべてフレーム(1/60秒)。

pub const TICK_RATE: u32 = 60;

// --- アリーナ ---
pub const ARENA_W: f32 = 960.0;
pub const ARENA_H: f32 = 540.0;
pub const GRID: f32 = 60.0;
pub const SPAWN_MARGIN: f32 = 60.0;
/// 壁の線の太さの半分
pub const WALL_HALF_THICKNESS: f32 = 2.0;

// --- 試合進行 ---
pub const MAX_WINS: u8 = 5;
pub const COUNTDOWN: u16 = 90;
/// KO後、次の画面に移るまでの余韻
pub const ROUND_END: u16 = 75;
/// カード選択の制限時間。過ぎると自動で選ばれる
pub const SELECT_LIMIT: u16 = 30 * 60;
pub const MAX_BULLETS: usize = 1000;

// --- プレイヤー ---
pub const PLAYER_HP: f32 = 100.0;
pub const PLAYER_SPEED: f32 = 4.0;
pub const PLAYER_RADIUS: f32 = 15.0;
/// 巨大化・小型化を重ねても、開始位置で壁に埋まらない範囲に収める
pub const PLAYER_RADIUS_RANGE: (f32, f32) = (5.0, 45.0);
pub const PLAYER_WALL_GAP: f32 = 2.0;

// --- 状態異常 ---
pub const POISON_TIME: u16 = 120;
pub const POISON_INTERVAL: u32 = 30;
pub const POISON_DAMAGE_PER_STACK: i32 = 3;
/// 散弾と組み合わせても即死しないように、重なりの数を抑える
pub const POISON_MAX_STACK: i32 = 4;
pub const COLD_TIME: u16 = 180;
pub const COLD_SPEED: f32 = 0.5;
pub const THIRST_TIME: u16 = 180;
pub const THIRST_SPEED: f32 = 1.5;
pub const CONFIDENCE_TIME: u16 = 90;
/// 自信過剰の間、HPを何倍にするか
pub const CONFIDENCE_HP: i32 = 2;
pub const DELAY_INTERVAL: u32 = 20;

// --- ガード ---
pub const GUARD_TIME: u16 = 60;
pub const GUARD_COOLDOWN: u16 = 300;
pub const GUARD_DAMAGE_RATE: f32 = 0.1;
pub const TELEPORT_DISTANCE: f32 = 150.0;
pub const EXC_DEFENSE_DELAY: u16 = 120;
pub const INVISIBLE_TIME: u16 = 90;
pub const REGEN_RATE: f32 = 0.25;
pub const THE_WORLD_RANGE: f32 = 250.0;
pub const BUILD_UP_DAMAGE_TAKEN: f32 = 0.8;

// --- 武器 ---
pub const AMMO: i32 = 5;
pub const RELOAD: f32 = 60.0;
pub const DAMAGE: f32 = 20.0;
pub const BULLET_SPEED: f32 = 10.0;
pub const BULLET_SIZE: f32 = 8.0;
pub const FIRE_INTERVAL: u16 = 10;
pub const BURST_INTERVAL: u16 = 5;
pub const BULLET_LIFE: u16 = 600;
/// 撃った直後の弾が自分に当たらない時間
pub const BULLET_SAFE_TIME: u16 = 10;
pub const GHOST_TIME: u16 = 20;
pub const SHOTGUN_RANGE: f32 = 150.0;
/// 連射間隔の待ち中に押された射撃を覚えておく時間(先行入力)
pub const FIRE_BUFFER: u16 = 6;
