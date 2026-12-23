//! 対戦ルールのテスト。Java版(v1)で起きていた不具合の再発防止を含む。

use arena_core::bot::{Bot, Level};
use arena_core::bullet::{flags, Bullet};
use arena_core::consts::*;
use arena_core::map::blocked;
use arena_core::math::v2;
use arena_core::stats::Stats;
use arena_core::*;

fn playing(map: MapKind) -> Sim {
    let mut s = Sim::new(map, 1);
    idle(&mut s, COUNTDOWN as u32);
    assert_eq!(s.phase, Phase::Playing);
    s
}
fn idle(s: &mut Sim, n: u32) {
    for _ in 0..n {
        s.step([Input::default(); 2]);
    }
}
fn press(button: u8) -> Input {
    Input { buttons: button, ..Input::default() }
}
/// 0番の1キャラ分右に1番を置き、壁のない場所で向かい合わせる
fn face_off(s: &mut Sim, distance: f32) {
    s.walls.clear();
    s.players[0].pos = v2(300.0, 270.0);
    s.players[1].pos = v2(300.0 + distance, 270.0);
}
fn bullet(pos: V2, vel: V2) -> Bullet {
    Bullet {
        pos, prev: pos, vel, radius: 4.0, damage: 20, owner: 0, flags: 0, bounces_left: 0, age: 0, life: 600,
    }
}

#[test]
fn shot_hits_and_damages() {
    let mut s = playing(MapKind::Plains);
    face_off(&mut s, 200.0);
    s.step([press(Input::FIRE), Input::default()]);
    assert_eq!(s.players[0].ammo, AMMO - 1);
    idle(&mut s, 30);
    assert_eq!(s.players[1].hp, 80);
    assert_eq!(s.players[0].hp, 100);
}

#[test]
fn holding_fire_shoots_once() {
    let mut s = playing(MapKind::Plains);
    for _ in 0..60 {
        s.step([press(Input::FIRE), Input::default()]);
    }
    assert_eq!(s.players[0].ammo, AMMO - 1);
}

#[test]
fn click_during_interval_is_buffered() {
    let mut s = playing(MapKind::Plains);
    s.step([press(Input::FIRE), Input::default()]);
    idle(&mut s, 5);
    s.step([press(Input::FIRE), Input::default()]);
    idle(&mut s, 6);
    assert_eq!(s.players[0].ammo, AMMO - 2);
}

#[test]
fn guard_cuts_damage() {
    let mut s = playing(MapKind::Plains);
    face_off(&mut s, 200.0);
    s.step([press(Input::FIRE), Input::default()]);
    for _ in 0..30 {
        s.step([Input::default(), press(Input::GUARD)]);
    }
    assert_eq!(s.players[1].hp, 98);
}

#[test]
fn fast_bullet_does_not_pass_through_wall() {
    // v1では1フレームに40以上進む弾が、壁をすり抜けていた
    for speed in [40.0, 80.0, 160.0] {
        let mut s = playing(MapKind::Plains);
        s.players[0].pos = v2(200.0, 270.0);
        s.players[1].pos = v2(480.0, 270.0); // 間に x=330 の壁がある
        s.bullets.push(bullet(v2(220.0, 270.0), v2(speed, 0.0)));
        idle(&mut s, 20);
        assert_eq!(s.players[1].hp, 100, "speed {speed}");
        assert!(s.bullets.is_empty());
    }
}

#[test]
fn bounce_uses_one_count_per_wall() {
    // v1では壁の近くにいる間、毎フレーム反射して回数を使い切っていた
    let mut s = playing(MapKind::Plains);
    s.players[0].pos = v2(60.0, 60.0);
    let mut b = bullet(v2(300.0, 270.0), v2(3.0, 0.0));
    b.bounces_left = 5;
    s.bullets.push(b);
    idle(&mut s, 30);
    assert_eq!(s.bullets[0].bounces_left, 4);
    assert_eq!(s.bullets[0].vel, v2(-3.0, 0.0));
}

#[test]
fn poison_can_knock_out() {
    // v1では毒でHPが0になっても、次に被弾するまで倒れなかった
    let mut s = playing(MapKind::Plains);
    s.players[1].hp = 3;
    s.players[1].poison = POISON_TIME;
    s.players[1].poison_stack = 2;
    idle(&mut s, POISON_INTERVAL);
    assert_eq!(s.phase, Phase::RoundEnd { winner: Some(0) });
    assert_eq!(s.players[0].wins, 1);
    assert_eq!(s.players[1].hp, 0);
}

#[test]
fn poison_stacks_are_capped() {
    let mut s = playing(MapKind::Plains);
    face_off(&mut s, 200.0);
    for _ in 0..POISON_MAX_STACK + 5 {
        s.bullets.push(Bullet { damage: 1, flags: flags::POISON, ..bullet(v2(480.0, 270.0), v2(5.0, 0.0)) });
    }
    idle(&mut s, 3);
    assert_eq!(s.players[1].poison_stack, POISON_MAX_STACK);
}

#[test]
fn double_knockout_is_a_draw() {
    let mut s = playing(MapKind::Plains);
    for p in &mut s.players {
        p.hp = 1;
        p.poison = POISON_TIME;
        p.poison_stack = 1;
    }
    idle(&mut s, POISON_INTERVAL);
    assert_eq!(s.phase, Phase::RoundEnd { winner: None });
    idle(&mut s, ROUND_END as u32);
    assert_eq!(s.phase, Phase::Countdown);
    assert_eq!([s.players[0].wins, s.players[1].wins], [0, 0]);
}

#[test]
fn loser_picks_a_card_and_match_ends_at_five_wins() {
    let mut s = playing(MapKind::Corridor);
    for round in 1..=MAX_WINS {
        s.players[1].hp = 0;
        s.step([Input::default(); 2]);
        idle(&mut s, ROUND_END as u32);
        if round < MAX_WINS {
            let Phase::Select { loser: 1, offers } = s.phase else { panic!("{:?}", s.phase) };
            // 勝者の操作では選べない
            s.step([Input { choice: 1, ..Input::default() }, Input::default()]);
            assert!(matches!(s.phase, Phase::Select { .. }));
            s.step([Input::default(), Input { choice: 2, ..Input::default() }]);
            assert!(s.players[1].has(offers[1]));
            assert_eq!(s.players[1].hp, s.players[1].stats.max_hp);
            idle(&mut s, COUNTDOWN as u32);
        }
    }
    assert_eq!(s.phase, Phase::MatchOver { winner: 0 });
    let frame = s.frame;
    s.step([press(Input::REMATCH), Input::default()]);
    assert!(s.wants_rematch(0) && !s.wants_rematch(1));
    s.step([Input::default(), press(Input::REMATCH)]);
    assert_eq!(s.phase, Phase::Countdown);
    assert_eq!(s.players[0].wins, 0);
    assert!(s.players[1].loadout.is_empty());
    assert_eq!(s.frame, frame + 2, "通信の同期のため、再戦してもフレーム番号は続く");
}

#[test]
fn unique_abilities_are_not_offered_twice() {
    for seed in 0..300 {
        let mut s = Sim::new(MapKind::Plains, seed);
        idle(&mut s, COUNTDOWN as u32);
        s.players[0].gain(Ability::Teleport);
        s.players[0].gain(Ability::Hill);
        s.players[0].hp = 0;
        idle(&mut s, 1 + ROUND_END as u32);
        let Phase::Select { offers, .. } = s.phase else { panic!() };
        assert!(!offers.contains(&Ability::Teleport) && !offers.contains(&Ability::Hill));
        assert!(offers[0] != offers[1] && offers[1] != offers[2] && offers[0] != offers[2]);
    }
}

#[test]
fn healing_does_not_shrink_boosted_hp() {
    // v1では自信過剰でHPが3倍のときに吸血すると、HPが上限まで下がっていた
    let mut p = Sim::new(MapKind::Plains, 1).players[0];
    p.hp = 300;
    p.heal(10);
    assert_eq!(p.hp, 300);
    p.hp = 95;
    p.heal(10);
    assert_eq!(p.hp, 100);
}

#[test]
fn confidence_doubles_hp_until_hits_stop() {
    let mut s = playing(MapKind::Plains);
    face_off(&mut s, 200.0);
    s.players[0].gain(Ability::Confidence);
    s.players[0].hp = 60;
    s.players[1].hp = 100;
    s.step([press(Input::FIRE), Input::default()]);
    idle(&mut s, 30);
    assert_eq!(s.players[0].hp, 60 * CONFIDENCE_HP);
    idle(&mut s, CONFIDENCE_TIME as u32);
    assert_eq!(s.players[0].hp, 60);
}

#[test]
fn stacked_big_boy_can_still_move() {
    // v1では2回重ねると、開始位置で壁に埋まって動けなくなった
    for map in MapKind::ALL {
        let mut s = playing(map);
        for p in &mut s.players {
            (0..4).for_each(|_| p.gain(Ability::BigBoy));
        }
        let start = [s.players[0].pos, s.players[1].pos];
        for _ in 0..10 {
            s.step([press(Input::RIGHT), press(Input::LEFT)]);
        }
        assert!(s.players[0].pos.x > start[0].x && s.players[1].pos.x < start[1].x, "{map:?}");
    }
}

#[test]
fn emergency_guard_does_not_give_free_skills_on_cooldown() {
    let mut s = playing(MapKind::Plains);
    s.players[0].gain(Ability::Emergency);
    s.players[0].gain(Ability::TacReload);
    s.players[0].ammo = 1;
    s.players[0].guard_wait = 100;
    s.step([press(Input::FIRE), Input::default()]);
    assert!(s.players[0].is_guarding());
    assert_eq!(s.players[0].ammo, 0);
    assert_eq!(s.players[0].guard_wait, 99);
}

#[test]
fn the_world_clears_only_enemy_bullets_in_range() {
    let mut s = playing(MapKind::Plains);
    face_off(&mut s, 500.0);
    s.players[1].gain(Ability::TheWorld);
    let near = s.players[1].pos + v2(-150.0, 0.0);
    s.bullets.push(bullet(near, v2(0.0, 0.1)));
    s.bullets.push(Bullet { owner: 1, ..bullet(near, v2(0.0, 0.1)) });
    s.bullets.push(bullet(near + v2(-200.0, 0.0), v2(0.0, 0.1)));
    s.step([Input::default(), press(Input::GUARD)]);
    assert_eq!(s.bullets.iter().map(|b| b.owner).collect::<Vec<_>>(), [1, 0]);
}

#[test]
fn ability_order_does_not_matter_for_shotgun_range() {
    let stats = |abilities: &[Ability]| {
        let mut l = ability::Loadout::default();
        abilities.iter().for_each(|&a| l.push(a));
        Stats::new(&l)
    };
    let a = stats(&[Ability::Shotgun, Ability::Rising]);
    let b = stats(&[Ability::Rising, Ability::Shotgun]);
    assert_eq!(a, b);
    assert_eq!(a.bullet_life, 8);
    assert_eq!(stats(&[Ability::Hill]).bullet_flags, flags::DRAIN);
}

#[test]
fn every_ability_has_text_and_valid_stats() {
    for &a in Ability::ALL {
        let i = a.info();
        assert!([i.name, i.title, i.merit, i.demerit, i.detail, i.tips].iter().all(|t| !t.is_empty()));
        let mut l = ability::Loadout::default();
        (0..ability::Loadout::CAP).for_each(|_| l.push(a));
        let s = Stats::new(&l);
        assert!(s.max_hp >= 1 && s.damage >= 1 && s.max_ammo >= 1 && s.speed > 0.0, "{a:?}");
    }
}

/// ランダムな能力を持たせたCPU同士を長時間戦わせ、状態が壊れないことを確かめる
#[test]
fn bots_play_whole_matches_deterministically() {
    for seed in 0..6u64 {
        let map = MapKind::ALL[seed as usize % 3];
        let run = || {
            let mut s = Sim::new(map, seed);
            let mut bots = [Bot::new(0, Level::Normal, seed), Bot::new(1, Level::Easy, seed + 99)];
            let mut matches = 0;
            for _ in 0..60 * 60 * 8 {
                let inputs = [bots[0].think(&s), bots[1].think(&s)];
                s.step(inputs);
                matches += s.events.iter().filter(|e| matches!(e, Event::MatchOver { .. })).count();
                for p in &s.players {
                    assert!(p.pos.x.is_finite() && !blocked(&s.walls, p.pos, p.stats.radius));
                }
                assert!(s.bullets.len() <= MAX_BULLETS);
            }
            (s.checksum(), matches)
        };
        let first = run();
        assert_eq!(first, run());
        assert!(first.1 >= 1, "seed {seed}: 8分間で1試合も終わらない");
    }
}
