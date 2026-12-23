//! 弾500発が飛んでいるときの、1フレーム分の計算時間を測る。
//! `cargo run --release -p arena-core --example bench`
use arena_core::bullet::Bullet;
use arena_core::consts::COUNTDOWN;
use arena_core::math::v2;
use arena_core::*;
use std::time::Instant;

fn main() {
    let mut base = Sim::new(MapKind::Fortress, 1);
    (0..COUNTDOWN).for_each(|_| base.step([Input::default(); 2]));
    base.players[0].pos = v2(240.0, 180.0);
    for i in 0..500 {
        let pos = v2(440.0, 20.0);
        let vel = V2::from_angle(i as f32 * 0.012_566_37) * 10.0;
        base.bullets.push(Bullet {
            pos, prev: pos, vel, radius: 4.0, damage: 0.0, owner: 1, flags: 0, bounces_left: 200, age: 0, life: 600,
        });
    }
    let (mut sim, mut best) = (base.clone(), f64::MAX);
    for _ in 0..8 {
        let t = Instant::now();
        for _ in 0..3000 {
            sim.copy_from(&base);
            sim.step([Input::default(); 2]);
            std::hint::black_box(&sim);
        }
        best = best.min(t.elapsed().as_secs_f64() / 3000.0 * 1e6);
    }
    println!("{best:.1} マイクロ秒/フレーム(状態の複製を含む)");
}
