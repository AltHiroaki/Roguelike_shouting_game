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
        pos, prev: pos, vel, radius: 4.0, damage: 20.0, owner: 0, flags: 0, bounces_left: 0, age: 0, life: 600,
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
    s.players[1].hp = 2;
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
        s.bullets.push(Bullet { damage: 1.0, flags: flags::POISON, ..bullet(v2(480.0, 270.0), v2(5.0, 0.0)) });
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

// ---------------------------------------------------------------- 能力

/// 0番に能力を持たせ、壁のない場所で向かい合わせる
fn duel_with(abilities: &[Ability], distance: f32) -> Sim {
    let mut s = playing(MapKind::Plains);
    face_off(&mut s, distance);
    abilities.iter().for_each(|&a| s.players[0].gain(a));
    s.players[0].ammo = s.players[0].stats.max_ammo;
    s.players[0].hp = s.players[0].stats.max_hp;
    s
}
/// 0番が1発撃ち、`n`フレーム待つ
fn fire(s: &mut Sim, n: u32) {
    s.step([press(Input::FIRE), Input::default()]);
    idle(s, n);
}
fn lost(s: &Sim, i: usize) -> i32 {
    s.players[i].stats.max_hp - s.players[i].hp
}

#[test]
fn drain_heals_more_when_nearly_dead() {
    let healed = |hp: i32| {
        let mut s = duel_with(&[Ability::Hill], 200.0);
        s.players[0].hp = hp;
        fire(&mut s, 30);
        s.players[0].hp - hp
    };
    assert!(healed(10) > healed(80) && healed(80) > 0);
}

#[test]
fn accelerating_bullet_hurts_more_from_afar() {
    let damage = |distance: f32| {
        let mut s = duel_with(&[Ability::Rising], distance);
        fire(&mut s, 60);
        lost(&s, 1)
    };
    assert!(damage(60.0) < DAMAGE as i32 && damage(500.0) > DAMAGE as i32);
}

#[test]
fn blast_reaches_behind_wall_but_not_its_owner() {
    let mut s = playing(MapKind::Plains);
    s.players[0].gain(Ability::Impact);
    // x=330 の壁を挟んで立つ
    s.players[0].pos = v2(290.0, 270.0);
    s.players[1].pos = v2(370.0, 270.0);
    fire(&mut s, 20);
    assert!(lost(&s, 1) > 0);
    assert_eq!(lost(&s, 0), 0);
    assert!(s.players[1].pos.x > 370.0, "爆風で押される");
}

#[test]
fn last_danmaku_shot_goes_everywhere() {
    let mut s = duel_with(&[Ability::Danmaku], 500.0);
    s.players[0].ammo = 2;
    fire(&mut s, 0);
    assert_eq!(s.bullets.len(), 5);
    idle(&mut s, FIRE_INTERVAL as u32);
    fire(&mut s, 0);
    assert_eq!(s.bullets.len(), 5 + 5 + RING_BULLETS as usize);
}

#[test]
fn third_burst_shot_is_stronger() {
    let mut s = duel_with(&[Ability::ReelGun], 600.0);
    fire(&mut s, BURST_INTERVAL as u32 * 2);
    let d: Vec<f32> = s.bullets.iter().map(|b| b.damage).collect();
    assert_eq!(d.len(), 3);
    assert_eq!(d[0], d[1]);
    assert_eq!(d[2], d[0] * BURST_FINISH);
}

#[test]
fn shower_bullets_stop_and_stay() {
    let mut s = duel_with(&[Ability::Shower], 600.0);
    fire(&mut s, 120);
    assert_eq!(s.bullets.len(), 8);
    assert!(s.bullets.iter().all(|b| b.vel.len() < 0.5));
    idle(&mut s, MINE_LIFE as u32);
    assert!(s.bullets.is_empty());
}

#[test]
fn ricochet_grows_and_split_multiplies() {
    for (flag, bullets, damage) in [(flags::RICOCHET, 1, 30.0), (flags::SPLIT, 3, 20.0)] {
        let mut s = playing(MapKind::Plains);
        s.players[0].pos = v2(60.0, 60.0);
        s.bullets.push(Bullet { bounces_left: 3, flags: flag, ..bullet(v2(300.0, 270.0), v2(5.0, 0.0)) });
        idle(&mut s, 8);
        assert_eq!(s.bullets.len(), bullets);
        assert!(s.bullets.iter().all(|b| b.damage == damage));
    }
}

#[test]
fn three_cold_hits_freeze_once() {
    let mut s = duel_with(&[], 200.0);
    let target = s.players[1].pos;
    for _ in 0..COLD_HITS * 2 {
        s.bullets.push(Bullet { damage: 1.0, flags: flags::COLD, ..bullet(target - v2(20.0, 0.0), v2(5.0, 0.0)) });
    }
    idle(&mut s, 2);
    assert!(s.players[1].frozen > 0);
    let at = s.players[1].pos;
    s.step([Input::default(), press(Input::RIGHT)]);
    assert_eq!(s.players[1].pos, at);
    idle(&mut s, FREEZE_TIME as u32);
    s.step([Input::default(), press(Input::RIGHT)]);
    assert!(s.players[1].pos.x > at.x);
}

#[test]
fn trio_cycles_through_three_shots() {
    let mut s = duel_with(&[Ability::ThreeInOne], 600.0);
    let mut seen = Vec::new();
    for _ in 0..4 {
        s.bullets.clear();
        fire(&mut s, 0);
        let b = s.bullets[0];
        seen.push((s.bullets.len(), b.vel.len().round(), b.damage));
        idle(&mut s, FIRE_INTERVAL as u32);
    }
    assert_eq!(seen[0], (3, 10.0, 20.0));
    assert_eq!(seen[1], (1, 20.0, 20.0));
    assert_eq!(seen[2], (1, 10.0, DAMAGE * TRIO_DAMAGE));
    assert_eq!(seen[3], seen[0]);
}

#[test]
fn guard_cures_poison() {
    let mut s = duel_with(&[], 200.0);
    s.players[1].poison = POISON_TIME;
    s.players[1].poison_stack = 3;
    s.step([Input::default(), press(Input::GUARD)]);
    assert_eq!((s.players[1].poison, s.players[1].poison_stack), (0, 0));
}

#[test]
fn ghost_bullet_gets_stronger_through_a_wall() {
    let mut s = playing(MapKind::Plains);
    s.players[0].gain(Ability::Ghost);
    s.players[0].pos = v2(200.0, 270.0);
    s.players[1].pos = v2(450.0, 270.0);
    fire(&mut s, 40);
    assert_eq!(lost(&s, 1), (s.players[0].stats.damage * GHOST_DAMAGE).round() as i32);
}

#[test]
fn quick_loads_one_by_one_while_shooting() {
    let mut s = duel_with(&[Ability::Quick], 500.0);
    s.players[0].ammo = 1;
    fire(&mut s, 0);
    assert_eq!(s.players[0].ammo, 0);
    assert!(!s.players[0].is_reloading());
    let one = s.players[0].stats.reload as u32;
    idle(&mut s, one);
    assert_eq!(s.players[0].ammo, 1);
    idle(&mut s, one * 10);
    assert_eq!(s.players[0].ammo, AMMO);
}

#[test]
fn heat_builds_until_reload() {
    let mut s = duel_with(&[Ability::BigCapacity], 700.0);
    let mut last = 0.0;
    for _ in 0..s.players[0].stats.max_ammo {
        s.bullets.clear();
        fire(&mut s, 0);
        assert!(s.bullets[0].damage > last);
        last = s.bullets[0].damage;
        idle(&mut s, FIRE_INTERVAL as u32);
    }
    idle(&mut s, 61);
    s.bullets.clear();
    fire(&mut s, 0);
    assert_eq!(s.bullets[0].damage, DAMAGE);
}

#[test]
fn shotgun_pushes_both_players_apart() {
    let mut s = duel_with(&[Ability::Shotgun], 80.0);
    fire(&mut s, 40);
    assert!(s.players[0].pos.x < 290.0);
    assert!(s.phase != Phase::Playing || s.players[1].pos.x > 390.0);
}

#[test]
fn running_builds_speed_and_stopping_loses_it() {
    let mut s = duel_with(&[Ability::Idaten], 600.0);
    let dash = |s: &mut Sim, button| {
        let x = s.players[0].pos.x;
        s.step([press(button), Input::default()]);
        (s.players[0].pos.x - x).abs()
    };
    let first = dash(&mut s, Input::RIGHT);
    // 向きを変えても、走り続けていれば速さは落ちない
    for n in 0..RUN_TIME {
        dash(&mut s, if n / 20 % 2 == 0 { Input::LEFT } else { Input::RIGHT });
    }
    assert!(dash(&mut s, Input::LEFT) > first * 1.5);
    assert!(s.players[0].is_sprinting());
    idle(&mut s, 30);
    assert_eq!(s.players[0].run, 0);
}

#[test]
fn near_miss_gives_ammo_only_to_small_boy() {
    for (abilities, ammo) in [(&[Ability::SmallBoy][..], 3), (&[][..], 2)] {
        let mut s = duel_with(abilities, 600.0);
        s.players[0].ammo = 2;
        let p = s.players[0].pos;
        s.bullets.push(Bullet { owner: 1, ..bullet(p + v2(-60.0, 25.0), v2(8.0, 0.0)) });
        idle(&mut s, 30);
        assert_eq!((s.players[0].ammo, lost(&s, 0)), (ammo, 0));
    }
}

#[test]
fn guard_reload_charges_one_shot() {
    let mut s = duel_with(&[Ability::TacReload], 700.0);
    s.players[0].ammo = 0;
    s.players[0].reload_left = 50;
    s.step([press(Input::GUARD), Input::default()]);
    assert_eq!((s.players[0].ammo, s.players[0].is_reloading()), (AMMO, false));
    fire(&mut s, FIRE_INTERVAL as u32);
    fire(&mut s, 0);
    assert_eq!(s.bullets.iter().map(|b| b.damage).collect::<Vec<_>>(), [DAMAGE * CHARGE_DAMAGE, DAMAGE]);
}

#[test]
fn guard_deflects_bullets_back() {
    let mut s = duel_with(&[], 200.0);
    s.players[1].gain(Ability::ExcDefense);
    s.step([press(Input::FIRE), Input::default()]);
    for _ in 0..50 {
        s.step([Input::default(), press(Input::GUARD)]);
    }
    assert_eq!(lost(&s, 1), 0);
    assert_eq!(lost(&s, 0), 16);
}

#[test]
fn shooting_ends_invisibility_with_a_strong_shot() {
    let mut s = duel_with(&[Ability::Invisible], 700.0);
    s.step([press(Input::GUARD), Input::default()]);
    assert!(s.players[0].invisible > 0);
    fire(&mut s, 0);
    assert_eq!(s.players[0].invisible, 0);
    assert_eq!(s.bullets[0].damage, DAMAGE * AMBUSH_DAMAGE);
}

#[test]
fn emergency_saves_once_per_round_even_from_poison() {
    let mut s = duel_with(&[Ability::Emergency], 600.0);
    s.players[0].hp = 1;
    s.players[0].poison = POISON_TIME;
    s.players[0].poison_stack = 3;
    idle(&mut s, POISON_INTERVAL);
    assert_eq!(s.players[0].hp, 1);
    assert!(s.players[0].is_guarding() && s.players[0].poison == 0);
    // 散弾の残りがガード越しに当たっても、すぐには倒れない
    let p = s.players[0].pos;
    s.bullets.extend([Bullet { owner: 1, ..bullet(p + v2(-30.0, 0.0), v2(8.0, 0.0)) }; 5]);
    idle(&mut s, LAST_STAND_TIME as u32 - 5);
    assert_eq!((s.players[0].hp, s.phase), (1, Phase::Playing));
    s.players[0].hp = 1;
    s.players[0].poison = POISON_TIME;
    s.players[0].poison_stack = 3;
    idle(&mut s, POISON_INTERVAL);
    assert_eq!(s.phase, Phase::RoundEnd { winner: Some(1) });
}

#[test]
fn teleport_blasts_where_it_left() {
    let mut s = duel_with(&[Ability::Teleport], 60.0);
    let mut guard = press(Input::GUARD);
    guard.set_aim(std::f32::consts::PI);
    s.step([guard, Input::default()]);
    assert!(s.players[0].pos.x < 150.0);
    assert_eq!(lost(&s, 1), TELEPORT_BLAST_DAMAGE as i32);
}

#[test]
fn thirst_stacks_speed_and_expires() {
    let mut s = duel_with(&[Ability::Thirst], 200.0);
    fire(&mut s, 30);
    fire(&mut s, 30);
    assert_eq!(s.players[0].thirst_stack, 2);
    assert!(s.players[0].current_speed() > PLAYER_SPEED);
    idle(&mut s, THIRST_TIME as u32);
    assert_eq!(s.players[0].current_speed(), PLAYER_SPEED);
}

#[test]
fn hitting_back_cancels_delayed_damage() {
    let mut s = duel_with(&[Ability::Delay], 200.0);
    let p = s.players[0].pos;
    s.bullets.push(Bullet { owner: 1, ..bullet(p + v2(-30.0, 0.0), v2(8.0, 0.0)) });
    s.step([Input::default(); 2]);
    idle(&mut s, 2);
    let total = |s: &Sim| s.players[0].delayed_damage + lost(s, 0);
    assert_eq!(total(&s), 20);
    assert!(lost(&s, 0) < 5, "すぐには減らない");
    fire(&mut s, 30);
    assert_eq!(total(&s), 20 - (DAMAGE * DELAY_PAYBACK).round() as i32);
}

#[test]
fn confidence_breaks_when_hurt_but_not_when_guarded() {
    let mut s = duel_with(&[Ability::Confidence], 600.0);
    let p = s.players[0].pos;
    let shot = Bullet { owner: 1, ..bullet(p + v2(-30.0, 0.0), v2(8.0, 0.0)) };
    s.step([press(Input::GUARD), Input::default()]);
    s.bullets.push(shot);
    idle(&mut s, 5);
    assert!(s.players[0].is_confident() && lost(&s, 0) > 0);
    idle(&mut s, GUARD_TIME as u32);
    s.bullets.push(shot);
    idle(&mut s, 5);
    assert!(!s.players[0].is_confident());
    idle(&mut s, CONFIDENCE_TIME as u32);
    assert!(s.players[0].is_confident());
}

#[test]
fn healing_zone_works_only_inside() {
    let run = |button: u8| {
        let mut s = duel_with(&[Ability::SelfRegen], 600.0);
        s.players[0].hp = 40;
        s.step([press(Input::GUARD), Input::default()]);
        for _ in 0..ZONE_TIME {
            s.step([press(button), Input::default()]);
        }
        s.players[0].hp
    };
    assert!(run(0) >= 80);
    assert!(run(Input::LEFT) < 50);
}

#[test]
fn bracing_needs_standing_still() {
    let mut s = duel_with(&[Ability::BuildUp], 600.0);
    idle(&mut s, BRACE_TIME as u32);
    assert!(s.players[0].is_braced());
    s.step([press(Input::LEFT), Input::default()]);
    assert!(!s.players[0].is_braced());
}

#[test]
fn the_world_stops_foe_and_all_bullets() {
    let mut s = duel_with(&[Ability::TheWorld], 400.0);
    s.bullets.push(Bullet { owner: 1, ..bullet(v2(500.0, 270.0), v2(-8.0, 0.0)) });
    s.step([press(Input::GUARD), Input::default()]);
    let (foe, shot, me) = (s.players[1].pos, s.bullets[0].pos, s.players[0].pos);
    s.step([press(Input::FIRE | Input::UP), press(Input::RIGHT | Input::FIRE)]);
    for _ in 0..WORLD_TIME - 3 {
        s.step([press(Input::UP), press(Input::RIGHT | Input::FIRE)]);
    }
    assert_eq!((s.players[1].pos, s.bullets[0].pos), (foe, shot));
    assert_eq!(s.bullets.len(), 2, "止まっている側は撃てず、撃った弾はその場に残る");
    assert!(s.players[0].pos.y < me.y);
    idle(&mut s, 5);
    assert!(!s.time_stopped() && s.bullets[0].pos.x < shot.x);
}

#[test]
fn ability_order_does_not_matter() {
    let stats = |abilities: &[Ability]| {
        let mut l = ability::Loadout::default();
        abilities.iter().for_each(|&a| l.push(a));
        Stats::new(&l)
    };
    for pair in [
        [Ability::Shotgun, Ability::Rising],
        [Ability::Shotgun, Ability::Shower],
        [Ability::Quick, Ability::BigCapacity],
    ] {
        assert_eq!(stats(&pair), stats(&[pair[1], pair[0]]));
    }
}

#[test]
fn every_ability_has_text_and_valid_stats() {
    for &a in Ability::ALL {
        let i = a.info();
        assert!([i.name, i.title, i.merit, i.demerit, i.detail, i.tips].iter().all(|t| !t.is_empty()));
        let mut l = ability::Loadout::default();
        (0..ability::Loadout::CAP).for_each(|_| l.push(a));
        let s = Stats::new(&l);
        assert!(s.max_hp >= 1 && s.damage >= 1.0 && s.max_ammo >= 1 && s.speed > 0.0, "{a:?}");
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
