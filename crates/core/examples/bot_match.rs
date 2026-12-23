//! CPU同士を戦わせ、試合の長さと勝率を表示する(バランス調整用)。
//! `cargo run --release -p arena-core --example bot_match`
use arena_core::bot::{Bot, Level};
use arena_core::*;

fn main() {
    for (a, b) in [(Level::Hard, Level::Normal), (Level::Normal, Level::Easy), (Level::Hard, Level::Hard)] {
        for map in MapKind::ALL {
            let (mut wins, mut frames, mut unfinished) = ([0; 2], 0, 0);
            for seed in 0..20 {
                let mut s = Sim::new(map, seed);
                let mut bots = [Bot::new(0, a, seed), Bot::new(1, b, seed + 99)];
                while !matches!(s.phase, Phase::MatchOver { .. }) && s.frame < 60 * 60 * 15 {
                    let inputs = [bots[0].think(&s), bots[1].think(&s)];
                    s.step(inputs);
                }
                match s.phase {
                    Phase::MatchOver { winner } => wins[winner as usize] += 1,
                    p => {
                        unfinished += 1;
                        println!("  未決着 seed={seed} {p:?} {:?} {:?}", s.players[0].pos, s.players[1].pos);
                    }
                }
                frames += s.frame;
            }
            println!("{} vs {} / {}: {wins:?} 未決着{unfinished} 平均{}秒", a.name(), b.name(), map.name(), frames / 20 / 60);
        }
    }
}
