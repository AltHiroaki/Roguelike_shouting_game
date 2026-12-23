use arena_core::{Event, Input, MapKind, Sim};

use crate::message::{Inputs, Message, MAX_INPUTS, PROTOCOL};
use crate::session::Session;

const HELLO_INTERVAL_MS: f64 = 250.0;
const TIMEOUT_MS: f64 = 10_000.0;
const UNSTABLE_MS: f64 = 600.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    PeerLeft,
    Timeout,
    VersionMismatch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// 接続直後。どちらの端末も準備中
    Handshake,
    Playing,
    Ended(EndReason),
}

enum Role {
    Host { seed: u64, map: MapKind },
    Guest,
}

/// 接続済みの相手との対戦。実際の送受信は呼び出し側が行い、時刻も外から渡す。
pub struct Online {
    role: Role,
    status: Status,
    session: Option<Session>,
    outbox: Vec<Vec<u8>>,
    last_heard: Option<f64>,
    last_hello: f64,
    peer_frame: u32,
    peer_ack: u32,
    peer_lead: i8,
    peer_time: u32,
    peer_time_at: f64,
    peer_check: (u32, u32),
    my_checks: Vec<(u32, u32)>,
    offset: f32,
    rtt_ms: Option<f32>,
    pub desynced: bool,
}

impl Online {
    pub fn host(map: MapKind, seed: u64) -> Online {
        Online::new(Role::Host { seed, map })
    }
    pub fn guest() -> Online {
        Online::new(Role::Guest)
    }
    fn new(role: Role) -> Online {
        Online {
            role,
            status: Status::Handshake,
            session: None,
            outbox: Vec::new(),
            last_heard: None,
            last_hello: f64::MIN,
            peer_frame: 0,
            peer_ack: 0,
            peer_lead: 0,
            peer_time: 0,
            peer_time_at: 0.0,
            peer_check: (0, 0),
            my_checks: Vec::new(),
            offset: 0.0,
            rtt_ms: None,
            desynced: false,
        }
    }

    pub fn status(&self) -> Status {
        self.status
    }
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }
    /// 往復の通信時間(ミリ秒)
    pub fn rtt_ms(&self) -> Option<f32> {
        self.rtt_ms
    }
    pub fn is_unstable(&self, now_ms: f64) -> bool {
        self.status == Status::Playing && self.last_heard.is_some_and(|t| now_ms - t > UNSTABLE_MS)
    }

    /// 進行速度の倍率。先に進みすぎた側が少し遅くなり、両端末の時刻がそろう。
    pub fn pace(&self) -> f32 {
        1.0 - (self.offset * 0.03).clamp(-0.05, 0.1)
    }

    /// 送るべきデータを取り出す
    pub fn drain_outbox(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.outbox)
    }

    pub fn leave(&mut self) {
        if !matches!(self.status, Status::Ended(_)) {
            self.push(Message::Bye);
            self.status = Status::Ended(EndReason::PeerLeft);
        }
    }

    pub fn receive(&mut self, bytes: &[u8], now_ms: f64) {
        if matches!(self.status, Status::Ended(_)) {
            return;
        }
        let Some(msg) = Message::decode(bytes) else { return };
        self.last_heard = Some(now_ms);
        match msg {
            Message::Hello { protocol } => {
                if let Role::Host { seed, map } = self.role {
                    // 版が違っても返信はする。相手側でも版違いだと分かるようにするため
                    self.push(Message::Start { protocol: PROTOCOL, seed, map: map as u8 });
                    if protocol != PROTOCOL {
                        self.status = Status::Ended(EndReason::VersionMismatch);
                    } else if self.session.is_none() {
                        self.start(map, seed, 0);
                    }
                }
            }
            Message::Start { protocol, seed, map } => {
                if matches!(self.role, Role::Guest) && self.session.is_none() {
                    match MapKind::from_index(map) {
                        Some(map) if protocol == PROTOCOL => self.start(map, seed, 1),
                        _ => self.status = Status::Ended(EndReason::VersionMismatch),
                    }
                }
            }
            Message::Inputs(m) => self.receive_inputs(m, now_ms),
            Message::Bye => self.status = Status::Ended(EndReason::PeerLeft),
        }
    }

    fn start(&mut self, map: MapKind, seed: u64, slot: usize) {
        self.session = Some(Session::new(Sim::new(map, seed), slot));
        self.status = Status::Playing;
    }

    fn receive_inputs(&mut self, m: Inputs, now_ms: f64) {
        let Some(s) = &mut self.session else { return };
        s.receive(m.start, &m.inputs);
        self.peer_ack = self.peer_ack.max(m.ack.min(s.local_inputs().len() as u32));
        // 順番が入れ替わって届いた古い通知で、時刻合わせを乱さない
        if m.frame < self.peer_frame {
            return;
        }
        self.peer_frame = m.frame;
        self.peer_lead = m.lead;
        self.peer_time = m.time_ms;
        self.peer_time_at = now_ms;
        if m.echo_ms != 0 {
            let rtt = (now_ms as u32).wrapping_sub(m.echo_ms) as f32;
            if rtt < 5000.0 {
                self.rtt_ms = Some(self.rtt_ms.map_or(rtt, |r| r + (rtt - r) * 0.1));
            }
        }
        if m.check.0 > self.peer_check.0 {
            self.peer_check = m.check;
            self.compare_checks();
        }
    }

    fn compare_checks(&mut self) {
        let (frame, sum) = self.peer_check;
        if self.my_checks.iter().any(|&(f, s)| f == frame && s != sum) {
            self.desynced = true;
        }
    }

    /// 1/60秒ごとに呼ぶ。新しく起きた演出を返す。
    pub fn tick(&mut self, input: Input, now_ms: f64) -> Vec<Event> {
        let heard = *self.last_heard.get_or_insert(now_ms);
        if !matches!(self.status, Status::Ended(_)) && now_ms - heard > TIMEOUT_MS {
            self.push(Message::Bye);
            self.status = Status::Ended(EndReason::Timeout);
        }
        match self.status {
            Status::Ended(_) => return Vec::new(),
            Status::Handshake => {
                if matches!(self.role, Role::Guest) && now_ms - self.last_hello >= HELLO_INTERVAL_MS {
                    self.last_hello = now_ms;
                    self.push(Message::Hello { protocol: PROTOCOL });
                }
                return Vec::new();
            }
            Status::Playing => {}
        }
        let Some(s) = &mut self.session else { return Vec::new() };
        let events = s.advance(input);

        let check = s.last_check();
        if self.my_checks.last() != Some(&check) {
            self.my_checks.push(check);
            if self.my_checks.len() > 8 {
                self.my_checks.remove(0);
            }
            self.compare_checks();
        }

        let s = self.session.as_ref().expect("対戦中");
        let frame = s.sim().frame;
        let lead = (frame as i64 - self.peer_frame as i64).clamp(-100, 100) as i8;
        let offset = (lead as f32 - self.peer_lead as f32) / 2.0;
        self.offset += (offset - self.offset) * 0.05;

        let mine = s.local_inputs();
        let start = (self.peer_ack as usize).min(mine.len());
        let end = mine.len().min(start + MAX_INPUTS);
        // 受け取ってから返すまでの待ち時間は、往復時間に含めない
        let held = (now_ms - self.peer_time_at) as u32;
        let msg = Inputs {
            frame,
            ack: s.received(),
            lead,
            time_ms: (now_ms as u32).max(1),
            echo_ms: if self.peer_time == 0 { 0 } else { self.peer_time.wrapping_add(held).max(1) },
            check,
            start: start as u32,
            inputs: mine[start..end].to_vec(),
        };
        self.push(Message::Inputs(msg));
        events
    }

    fn push(&mut self, m: Message) {
        self.outbox.push(m.encode());
    }
}
