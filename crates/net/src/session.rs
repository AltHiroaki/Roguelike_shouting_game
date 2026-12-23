use std::collections::VecDeque;

use arena_core::{Event, Input, Sim};

/// 相手の入力が届かないまま先に進んでよいフレーム数。超えたら届くまで止まる。
pub const MAX_PREDICTION: u32 = 10;
/// 自分の入力を何フレーム後に適用するか。小さな遅れなら巻き戻しなしで吸収できる。
pub const INPUT_DELAY: u32 = 2;
/// 状態の照合をするフレーム間隔
pub const CHECK_INTERVAL: u32 = 60;

const HISTORY: usize = MAX_PREDICTION as usize + 2;
/// 計算し直しで少しずれて再発生した演出を、同じものとみなす幅
const EVENT_SLACK: u32 = 3;

/// 予測と巻き戻しつきの対戦1試合分。
pub struct Session {
    sim: Sim,
    local: usize,
    /// `inputs[slot][f]`は、フレーム`f`から`f+1`へ進めるときの入力
    inputs: [Vec<Input>; 2],
    /// 進める直前の状態と、そのとき相手の入力として使った値
    history: Vec<(Sim, Input)>,
    /// 相手を待って止まっている間に押されたボタン。進めるようになったときに使う
    held_buttons: u8,
    first_wrong: Option<u32>,
    shown: VecDeque<(u32, EventKey)>,
    next_check: u32,
    last_check: (u32, u32),
    pub rollback_frames: u32,
}

impl Session {
    pub fn new(sim: Sim, local: usize) -> Session {
        let delay = vec![Input::default(); INPUT_DELAY as usize];
        Session {
            history: vec![(sim.clone(), Input::default()); HISTORY],
            sim,
            local,
            inputs: [delay.clone(), delay],
            held_buttons: 0,
            first_wrong: None,
            shown: VecDeque::new(),
            next_check: CHECK_INTERVAL,
            last_check: (0, 0),
            rollback_frames: 0,
        }
    }

    pub fn sim(&self) -> &Sim {
        &self.sim
    }
    pub fn local_slot(&self) -> usize {
        self.local
    }
    /// 相手の入力を何フレーム分受け取ったか
    pub fn received(&self) -> u32 {
        self.inputs[1 - self.local].len() as u32
    }
    pub fn local_inputs(&self) -> &[Input] {
        &self.inputs[self.local]
    }
    /// 直近に確定した照合用の(フレーム, 要約値)
    pub fn last_check(&self) -> (u32, u32) {
        self.last_check
    }

    /// 相手から届いた入力を取り込む。重複や欠けがあってもよい。
    pub fn receive(&mut self, start: u32, inputs: &[Input]) {
        let remote = 1 - self.local;
        let have = self.received();
        if start > have {
            return; // 間が抜けている。相手が未達分から送り直してくる
        }
        for (f, &input) in (start..).zip(inputs).skip((have - start) as usize) {
            self.inputs[remote].push(input);
            let used = self.history[f as usize % HISTORY].1;
            if f < self.sim.frame && used != input && self.first_wrong.is_none() {
                self.first_wrong = Some(f);
            }
        }
    }

    pub fn can_advance(&self) -> bool {
        self.sim.frame < self.received() + MAX_PREDICTION
    }

    /// 予測の誤りを直してから1フレーム進め、新しく起きた演出を返す。
    /// 相手の入力を待っている間は進まない。
    pub fn advance(&mut self, mut input: Input) -> Vec<Event> {
        let mut fresh = Vec::new();
        self.repair(&mut fresh);
        if self.can_advance() {
            input.buttons |= std::mem::take(&mut self.held_buttons);
            self.inputs[self.local].push(input);
            self.step(&mut fresh);
        } else {
            // 射撃などは押した瞬間しか伝わらないので、捨てると操作が消えてしまう
            self.held_buttons |= input.buttons & (Input::FIRE | Input::GUARD | Input::RELOAD);
        }
        self.update_check();
        while self.shown.front().is_some_and(|(f, _)| f + 60 < self.sim.frame) {
            self.shown.pop_front();
        }
        fresh
    }

    fn repair(&mut self, fresh: &mut Vec<Event>) {
        self.rollback_frames = 0;
        let Some(from) = self.first_wrong.take() else { return };
        let target = self.sim.frame;
        self.rollback_frames = target - from;
        self.sim.copy_from(&self.history[from as usize % HISTORY].0);
        while self.sim.frame < target {
            self.step(fresh);
        }
    }

    fn step(&mut self, fresh: &mut Vec<Event>) {
        let f = self.sim.frame as usize;
        let remote = 1 - self.local;
        let theirs = self.inputs[remote].get(f).copied().unwrap_or_else(|| {
            self.inputs[remote].last().map_or(Input::default(), |i| i.predict_next())
        });
        let slot = &mut self.history[f % HISTORY];
        slot.0.copy_from(&self.sim);
        slot.1 = theirs;

        let mut inputs = [theirs; 2];
        inputs[self.local] = self.inputs[self.local][f];
        self.sim.step(inputs);

        // 計算し直した分も含め、まだ見せていない演出だけを取り出す
        let known = self.shown.len();
        for e in &self.sim.events {
            let key = event_key(e);
            let seen = self
                .shown
                .iter()
                .take(known)
                .any(|&(g, k)| k == key && g.abs_diff(self.sim.frame) <= slack(e));
            if !seen {
                fresh.push(*e);
                self.shown.push_back((self.sim.frame, key));
            }
        }
    }

    fn update_check(&mut self) {
        while self.next_check < self.sim.frame && self.next_check <= self.received() {
            let sim = &self.history[self.next_check as usize % HISTORY].0;
            debug_assert_eq!(sim.frame, self.next_check);
            self.last_check = (self.next_check, sim.checksum());
            self.next_check += CHECK_INTERVAL;
        }
    }
}

type EventKey = (u8, u8);

fn event_key(e: &Event) -> EventKey {
    match *e {
        Event::Shot { who, .. } => (0, who),
        Event::Hit { who, .. } => (1, who),
        Event::DamageOverTime { who, .. } => (2, who),
        Event::Heal { who, .. } => (3, who),
        Event::Bounce { .. } => (4, 0),
        Event::BulletGone { .. } => (5, 0),
        Event::Guard { who, .. } => (6, who),
        Event::Teleport { who, .. } => (7, who),
        Event::TheWorld { who, .. } => (8, who),
        Event::ReloadDone { who } => (9, who),
        Event::Knockout { who, .. } => (10, who),
        Event::CountdownTick { left } => (11, left),
        Event::RoundStart => (12, 0),
        Event::Picked { who, .. } => (13, who),
        Event::MatchOver { winner } => (14, winner),
        Event::Explosion { who, .. } => (15, who),
        Event::LastStand { who, .. } => (16, who),
        Event::Frozen { who, .. } => (17, who),
        Event::Deflect { who, .. } => (18, who),
        Event::Graze { who, .. } => (19, who),
    }
}

/// 連続して起きるのが普通の演出は、同じフレームのものだけを重複とみなす
fn slack(e: &Event) -> u32 {
    match e {
        Event::Hit { .. }
        | Event::Bounce { .. }
        | Event::BulletGone { .. }
        | Event::Heal { .. }
        | Event::Explosion { .. }
        | Event::Deflect { .. }
        | Event::Graze { .. } => 0,
        _ => EVENT_SLACK,
    }
}
