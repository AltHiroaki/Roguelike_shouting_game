//! 遅延・ゆらぎ・欠落のある通信を模擬し、両端末の状態が一致し続けることを確かめる。

use arena_core::bot::{Bot, Level};
use arena_core::rng::Rng;
use arena_core::{Event, Input, MapKind, Sim};
use arena_net::session::{INPUT_DELAY, MAX_PREDICTION};
use arena_net::{EndReason, Online, Session, Status};

struct Wire {
    delay_ms: f64,
    jitter_ms: f64,
    loss: f32,
    rng: Rng,
    /// (届く時刻, 宛先, 中身)
    flying: Vec<(f64, usize, Vec<u8>)>,
}

impl Wire {
    fn send(&mut self, now: f64, to: usize, data: Vec<u8>) {
        if self.rng.unit() >= self.loss {
            let at = now + self.delay_ms + self.rng.unit() as f64 * self.jitter_ms;
            self.flying.push((at, to, data));
        }
    }
    fn arrive(&mut self, now: f64) -> Vec<(usize, Vec<u8>)> {
        let (due, rest) = std::mem::take(&mut self.flying).into_iter().partition(|m| m.0 <= now);
        self.flying = rest;
        due.into_iter().map(|(_, to, d)| (to, d)).collect()
    }
}

struct Result {
    peers: [Online; 2],
    shots: [usize; 2],
    max_rollback: u32,
}

fn play(seconds: u32, delay_ms: f64, jitter_ms: f64, loss: f32, seed: u64) -> Result {
    let mut wire = Wire { delay_ms, jitter_ms, loss, rng: Rng(seed), flying: Vec::new() };
    let mut peers = [Online::host(MapKind::Corridor, seed), Online::guest()];
    let mut bots = [Bot::new(0, Level::Hard, 1), Bot::new(1, Level::Hard, 2)];
    let mut shots = [0; 2];
    let mut max_rollback = 0;
    // 参加者側の時計は少し速く進む
    let mut acc = [0.0f64; 2];
    let clock = [1.0, 1.01];
    for ms in 0..seconds as u64 * 1000 {
        let now = ms as f64;
        for (to, data) in wire.arrive(now) {
            peers[to].receive(&data, now);
        }
        for i in 0..2 {
            acc[i] += clock[i] * peers[i].pace() as f64;
            if acc[i] < 1000.0 / 60.0 {
                continue;
            }
            acc[i] -= 1000.0 / 60.0;
            let input = peers[i].session().map_or(Input::default(), |s| bots[i].think(s.sim()));
            let events = peers[i].tick(input, now);
            shots[i] += events.iter().filter(|e| matches!(e, Event::Shot { .. })).count();
            max_rollback = max_rollback.max(peers[i].session().map_or(0, |s| s.rollback_frames));
            for d in peers[i].drain_outbox() {
                wire.send(now, 1 - i, d);
            }
        }
    }
    Result { peers, shots, max_rollback }
}

fn assert_synced(r: &Result, min_frames: u32) {
    let s = [0, 1].map(|i| r.peers[i].session().expect("対戦が始まっている"));
    for p in &r.peers {
        assert_eq!(p.status(), Status::Playing);
        assert!(!p.desynced);
    }
    assert!(s[0].sim().frame > min_frames, "進んだフレーム: {}", s[0].sim().frame);
    assert!(s[0].sim().frame.abs_diff(s[1].sim().frame) <= MAX_PREDICTION + INPUT_DELAY);
    // 確定した入力の列が、両端末で一致している
    let n = s[0].received().min(s[1].received()) as usize;
    assert!(n > min_frames as usize);
    assert!(s[0].last_check().0 > min_frames - 120);
}

#[test]
fn perfect_network() {
    let r = play(60, 1.0, 0.0, 0.0, 1);
    assert_synced(&r, 3400);
    assert_eq!(r.shots[0], r.shots[1]);
}

#[test]
fn typical_mobile_network() {
    // 片道40〜70ms、欠落3%
    let r = play(120, 40.0, 30.0, 0.03, 2);
    assert_synced(&r, 6800);
    assert!(r.max_rollback > 0);
    let rtt = r.peers[0].rtt_ms().unwrap();
    assert!((80.0..160.0).contains(&rtt), "往復 {rtt}ms");
    // 巻き戻しても、発射の演出が大きく重複したり抜けたりしない
    let (a, b) = (r.shots[0] as f32, r.shots[1] as f32);
    assert!((a - b).abs() / a.max(b) < 0.05, "{a} と {b}");
}

#[test]
fn terrible_network_stays_in_sync() {
    let r = play(60, 90.0, 80.0, 0.25, 3);
    assert_synced(&r, 1500);
}

#[test]
fn detects_leave_and_silence() {
    let mut r = play(5, 10.0, 0.0, 0.0, 4);
    r.peers[0].leave();
    for d in r.peers[0].drain_outbox() {
        r.peers[1].receive(&d, 5000.0);
    }
    assert_eq!(r.peers[1].status(), Status::Ended(EndReason::PeerLeft));

    let mut r = play(5, 10.0, 0.0, 0.0, 4);
    r.peers[1].tick(Input::default(), 9000.0);
    assert_eq!(r.peers[1].status(), Status::Playing);
    assert!(r.peers[1].is_unstable(9000.0));
    r.peers[1].tick(Input::default(), 16000.0);
    assert_eq!(r.peers[1].status(), Status::Ended(EndReason::Timeout));
}

#[test]
fn garbage_is_ignored() {
    let mut r = play(5, 10.0, 0.0, 0.0, 5);
    let mut rng = Rng(9);
    for n in 0..2000 {
        let junk: Vec<u8> = (0..n % 90).map(|_| rng.next_u64() as u8).collect();
        if junk.first() != Some(&4) {
            r.peers[0].receive(&junk, 5000.0);
        }
    }
    r.peers[0].tick(Input::default(), 5000.0);
    assert_eq!(r.peers[0].status(), Status::Playing);
}

#[test]
fn click_during_stall_is_not_lost() {
    let mut s = Session::new(Sim::new(MapKind::Plains, 1), 0);
    while s.can_advance() {
        s.advance(Input::default());
    }
    s.advance(Input { buttons: Input::FIRE | Input::LEFT, ..Input::default() });
    s.advance(Input::default());
    let before = s.local_inputs().len();
    s.receive(s.received(), &[Input::default(); 2]);
    s.advance(Input::default());
    s.advance(Input::default());
    // 射撃は1回だけ届き、すでに離した移動キーは残らない
    let sent: Vec<u8> = s.local_inputs()[before..].iter().map(|i| i.buttons).collect();
    assert_eq!(sent, [Input::FIRE, 0]);
}
