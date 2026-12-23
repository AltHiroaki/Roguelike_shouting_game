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

/// 吹き飛びや反動の速さが、1フレームごとに残る割合
pub const PUSH_KEEP: f32 = 0.8;

// --- ガード ---
pub const GUARD_TIME: u16 = 60;
pub const GUARD_COOLDOWN: u16 = 300;
pub const GUARD_DAMAGE_RATE: f32 = 0.1;

// --- 武器 ---
pub const AMMO: i32 = 5;
pub const RELOAD: f32 = 60.0;
pub const DAMAGE: f32 = 20.0;
pub const BULLET_SPEED: f32 = 10.0;
pub const BULLET_RADIUS: f32 = 4.0;
pub const FIRE_INTERVAL: u16 = 10;
pub const BURST_INTERVAL: u16 = 5;
pub const BULLET_LIFE: u16 = 600;
/// 撃った直後の弾が自分に当たらない時間
pub const BULLET_SAFE_TIME: u16 = 10;
/// 連射間隔の待ち中に押された射撃を覚えておく時間(先行入力)
pub const FIRE_BUFFER: u16 = 6;

// --- 能力: 武器 ---
/// 吸血: 与えたダメージのうち回復する割合。HPが満タンのときと、尽きかけのとき
pub const DRAIN_RATE: (f32, f32) = (0.3, 1.0);
/// 高速弾: 加速が続く時間と、1フレームごとの速さ・威力の伸び
pub const ACCEL_TIME: u16 = 28;
pub const ACCEL_SPEED: f32 = 1.04;
pub const ACCEL_DAMAGE: f32 = 1.035;
/// 高威力砲
pub const BLAST_RADIUS: f32 = 70.0;
pub const BLAST_RATE: f32 = 0.6;
pub const BLAST_PUSH: f32 = 12.0;
/// 弾幕: 最後の1発で全方位に撃つ数
pub const RING_BULLETS: u8 = 12;
/// 3点バースト: 3発目の威力
pub const BURST_FINISH: f32 = 2.0;
/// シャワー: 弾の速さが1フレームごとに残る割合と、弾が残る時間
pub const MINE_KEEP: f32 = 0.97;
pub const MINE_LIFE: u16 = 180;
/// 反射: 跳ね返るたびの威力
pub const BOUNCE_DAMAGE: f32 = 1.5;
/// 制御不能: 分裂した弾が散らばる角度の幅
pub const SPLIT_SPREAD: f32 = 1.6;
/// 冷却弾: 3回目で凍る。溶けた後しばらくは凍らない
pub const COLD_TIME: u16 = 150;
pub const COLD_SPEED: f32 = 0.7;
pub const COLD_HITS: u8 = 3;
pub const FREEZE_TIME: u16 = 50;
pub const FREEZE_IMMUNE: u16 = 240;
/// 三位一体: 高速弾の速さ、大玉の威力と大きさ
pub const TRIO_SPEED: f32 = 2.0;
pub const TRIO_DAMAGE: f32 = 1.5;
pub const TRIO_SIZE: f32 = 2.5;
/// 毒: ガードするまで続くので、1回分は小さい
pub const POISON_TIME: u16 = 360;
pub const POISON_INTERVAL: u32 = 30;
pub const POISON_DAMAGE_PER_STACK: i32 = 2;
/// 散弾と組み合わせても即死しないように、重なりの数を抑える
pub const POISON_MAX_STACK: i32 = 5;
/// ゴースト: 壁を抜けた弾の威力
pub const GHOST_DAMAGE: f32 = 1.5;
/// 大容量: リロードせずに撃つたびに増える威力
pub const HEAT_DAMAGE: f32 = 0.08;
/// クイック: 全弾を1発ずつ込め終わるまでの時間が、通常のリロードの何倍か
pub const AUTO_LOAD_RATE: f32 = 1.4;
/// ショットガン
pub const SHOTGUN_RANGE: f32 = 180.0;
pub const SHOTGUN_RECOIL: f32 = 5.0;
pub const SHOTGUN_PUSH: f32 = 10.0;

// --- 能力: 肉体 ---
/// 韋駄天: 走り続けて最高速になるまでの時間
pub const RUN_TIME: u16 = 60;
pub const RUN_SPEED: f32 = 0.7;
pub const RUN_DAMAGE: f32 = 1.3;
/// 小型化: 弾がかすったとみなす距離と、リロード中に縮む時間
pub const GRAZE_RANGE: f32 = 24.0;
pub const GRAZE_RELOAD: u16 = 20;

// --- 能力: スキル ---
/// 戦術リロード: ガードの後、最初の1発の威力
pub const CHARGE_DAMAGE: f32 = 2.0;
/// 専守防衛: はね返した弾の威力
pub const DEFLECT_DAMAGE: f32 = 0.8;
/// 透明化: 撃つまで続く
pub const INVISIBLE_TIME: u16 = 180;
pub const INVISIBLE_SPEED: f32 = 1.3;
pub const AMBUSH_DAMAGE: f32 = 1.5;
/// テレポート: 元いた場所が爆発する
pub const TELEPORT_DISTANCE: f32 = 180.0;
pub const TELEPORT_BLAST_RADIUS: f32 = 90.0;
pub const TELEPORT_BLAST_DAMAGE: f32 = 25.0;
/// 自己再生: ガードした場所に残る回復の陣
pub const ZONE_TIME: u16 = 240;
pub const ZONE_RADIUS: f32 = 60.0;
pub const ZONE_INTERVAL: u16 = 15;
pub const ZONE_HEAL: f32 = 0.03;
/// “世界”: 相手とすべての弾が止まる時間
pub const WORLD_TIME: u16 = 90;

// --- 能力: パッシブ ---
/// 緊急防御: HP1で踏みとどまった後、倒れない時間
pub const LAST_STAND_TIME: u16 = 30;
/// 渇望: 当てるたびに重なる。1つごとに移動とリロードが速くなる
pub const THIRST_TIME: u16 = 180;
pub const THIRST_MAX: u8 = 5;
pub const THIRST_RATE: f32 = 0.1;
/// ディレイ: ダメージが少しずつHPから引かれる間隔
pub const DELAY_INTERVAL: u32 = 12;
/// ディレイ: 当てたダメージのうち、帳消しにできる割合
pub const DELAY_PAYBACK: f32 = 0.3;
/// 自信過剰: 被弾してから自信を取り戻すまでの時間と、自信がある間の与・被ダメージ
pub const CONFIDENCE_TIME: u16 = 240;
pub const CONFIDENCE_DAMAGE: f32 = 1.4;
pub const CONFIDENCE_TAKEN: f32 = 1.3;
/// ビルドアップ: 立ち止まって構えるまでの時間と、構えている間の与・被ダメージ
pub const BRACE_TIME: u16 = 20;
pub const BRACE_DAMAGE: f32 = 1.4;
pub const BRACE_TAKEN: f32 = 0.6;
