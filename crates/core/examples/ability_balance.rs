//! 能力ごとの強さを、CPU同士の1ラウンド勝負の勝率で測る(バランス調整用)。
//! `cargo run --release -p arena-core --example ability_balance`
//!
//! - 単体: その能力だけを持つ側が、何も持たない側に勝つ割合
//! - 混成: 両者がランダムな3枚を持つとき、その能力を含む側が勝つ割合
//!
//! 引き分けと時間切れは0.5勝と数える。ゲーム内のCPUは弾を避けるのが上手すぎて決着が
//! つきにくいので、測定では人間に近い腕前を使う。それでも瞬間移動や透明化のように、
//! 使い方で差が出る能力は低めに出る。
use arena_core::bot::{Bot, Skill};
use arena_core::consts::{GHOST_TIME, REGEN_RATE};
use arena_core::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// 弾を見て避ける人と、避けずに撃ち合う人
const STYLES: [(&str, Skill); 2] = [
    ("避ける", Skill { think: 30, aim_error: 0.05, lead: 0.8, fire_gap: 14, dodges: true, guard_chance: 0.5 }),
    ("撃ち合う", Skill { think: 20, aim_error: 0.12, lead: 0.7, fire_gap: 18, dodges: false, guard_chance: 0.5 }),
];
/// 単体で戦う回数(腕前とマップの組み合わせごと)
const SOLO_ROUNDS: u64 = 400;
const MIXED_ROUNDS: u64 = 60_000;
const TIME_LIMIT: u32 = 60 * 90;

/// 0番の得点(勝ち1、引き分け0.5)と、決着までのフレーム数
fn duel(map: MapKind, style: usize, seed: u64, cards: [&[Ability]; 2]) -> (f64, u32) {
    let mut s = Sim::new(map, seed);
    for (i, p) in s.players.iter_mut().enumerate() {
        cards[i].iter().for_each(|&a| p.gain(a));
        p.reset_for_round(i);
    }
    let skill = STYLES[style].1;
    let mut bots = [Bot::with_skill(0, skill, seed ^ 0x5EED), Bot::with_skill(1, skill, seed ^ 0xB07)];
    while s.frame < TIME_LIMIT {
        let mut inputs = [bots[0].think(&s), bots[1].think(&s)];
        for (i, input) in inputs.iter_mut().enumerate() {
            use_abilities(&s, i, input);
        }
        s.step(inputs);
        if let Phase::RoundEnd { winner } = s.phase {
            return (winner.map_or(0.5, |w| 1.0 - w as f64), s.frame);
        }
    }
    (0.5, s.frame)
}

/// ゲーム内のCPUがしない、能力に合わせた操作を足す
fn use_abilities(s: &Sim, i: usize, input: &mut Input) {
    let (me, foe) = (&s.players[i], &s.players[1 - i]);
    let hurt = me.hp as f32 <= me.stats.max_hp as f32 * (1.0 - REGEN_RATE);
    if (me.has(Ability::SelfRegen) && hurt) || (me.has(Ability::TacReload) && me.is_reloading()) {
        input.set(Input::GUARD, true);
    }
    // 壁を抜けて届く距離なら、相手が見えなくても撃つ
    let reach = me.stats.bullet_speed * GHOST_TIME.min(me.stats.bullet_life) as f32;
    if me.has(Ability::Ghost) && (foe.pos - me.pos).len() < reach && s.frame % 16 == 0 {
        input.set(Input::FIRE, true);
    }
}

/// `0..n`の仕事を全コアに分け、結果を足し合わせる
fn parallel<const K: usize>(n: usize, job: impl Fn(usize, &mut [f64; K]) + Sync) -> [f64; K] {
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut sum = [0.0; K];
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= n {
                            return sum;
                        }
                        job(i, &mut sum);
                    }
                })
            })
            .collect();
        handles.into_iter().fold([0.0; K], |mut total, h| {
            total.iter_mut().zip(h.join().unwrap()).for_each(|(t, v)| *t += v);
            total
        })
    })
}

/// 単体の勝率(腕前別)と平均秒数
fn solo(a: Ability) -> ([f64; 2], f64) {
    let per_style = MapKind::ALL.len() * SOLO_ROUNDS as usize;
    let sum = parallel::<3>(per_style * STYLES.len(), |i, sum| {
        let (style, rest) = (i / per_style, i % per_style);
        let map = MapKind::ALL[rest % MapKind::ALL.len()];
        let seed = rest as u64 * 7919 + 1;
        // 開始位置の有利不利を打ち消すため、左右を入れ替えて半分ずつ戦う
        let (score, frames) = if (rest / MapKind::ALL.len()) % 2 == 0 {
            duel(map, style, seed, [&[a], &[]])
        } else {
            let (score, frames) = duel(map, style, seed, [&[], &[a]]);
            (1.0 - score, frames)
        };
        sum[style] += score;
        sum[2] += frames as f64;
    });
    let n = per_style as f64;
    ([sum[0] / n, sum[1] / n], sum[2] / n / STYLES.len() as f64 / 60.0)
}

const COUNT: usize = Ability::ALL.len();
const TABLE: usize = COUNT * COUNT * 2;

/// 混成の勝率。`[a * COUNT + b]`は2枚を同時に持つときの値で、`a == b`なら能力1枚の値
fn mixed() -> Vec<f64> {
    let sum = parallel::<TABLE>(MIXED_ROUNDS as usize, |i, sum| {
        let mut rng = rng::Rng(i as u64 * 104_729 + 17);
        let mut hand = || {
            let mut pool = Ability::ALL.to_vec();
            std::array::from_fn::<Ability, 3, _>(|_| pool.swap_remove(rng.below(pool.len())))
        };
        let hands = [hand(), hand()];
        let map = MapKind::ALL[i % MapKind::ALL.len()];
        let style = i / MapKind::ALL.len() % STYLES.len();
        let (score, _) = duel(map, style, i as u64, [&hands[0], &hands[1]]);
        for (hand, score) in hands.iter().zip([score, 1.0 - score]) {
            for &a in hand {
                for &b in hand {
                    let cell = (a as usize * COUNT + b as usize) * 2;
                    sum[cell] += score;
                    sum[cell + 1] += 1.0;
                }
            }
        }
    });
    sum.chunks(2).map(|c| c[0] / c[1]).collect()
}

fn main() {
    let mixed = mixed();
    let mut rows: Vec<_> =
        Ability::ALL.iter().map(|&a| (a, solo(a), mixed[a as usize * (COUNT + 1)])).collect();
    rows.sort_by(|a, b| b.2.total_cmp(&a.2));
    println!("混成%  単体%({}/{})  秒  能力", STYLES[0].0, STYLES[1].0);
    for (a, (solo, seconds), mixed) in rows {
        let (m, x, y) = (mixed * 100.0, solo[0] * 100.0, solo[1] * 100.0);
        println!("{m:5.1}  {x:5.1} /{y:5.1}  {seconds:5.1}  {} {}", a.info().name, a.info().title);
    }

    let mut pairs: Vec<_> = (0..COUNT * COUNT).filter(|k| k / COUNT < k % COUNT).collect();
    pairs.sort_by(|&a, &b| mixed[b].total_cmp(&mixed[a]));
    println!("\n強い組み合わせ(誤差はおよそ±3)");
    for &k in &pairs[..10] {
        let title = |i: usize| Ability::ALL[i].info().title;
        println!("{:5.1}  {} + {}", mixed[k] * 100.0, title(k / COUNT), title(k % COUNT));
    }
}
