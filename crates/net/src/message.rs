//! 端末間でやり取りするメッセージ。相手の実装を信用せず、壊れた入力は`None`にする。

use arena_core::Input;

/// 通信形式か対戦ルールを変えたら増やす。違う版どうしの対戦を接続時に断るために使う。
pub const PROTOCOL: u16 = 3;

/// 1通に載せる入力の上限。これより多く未達の入力がたまる前に、両端末とも進行を止める。
pub const MAX_INPUTS: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// 参加者 → ホスト。`Start`が返るまで繰り返し送る
    Hello { protocol: u16 },
    /// ホスト → 参加者
    Start { protocol: u16, seed: u64, map: u8 },
    Inputs(Inputs),
    /// 自分から退出した
    Bye,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inputs {
    /// 送信側が今いるフレーム
    pub frame: u32,
    /// 相手の入力を何フレーム分受け取り済みか
    pub ack: u32,
    /// 送信側から見て、相手よりどれだけ先に進んでいるか
    pub lead: i8,
    pub time_ms: u32,
    /// 最後に受け取った相手の`time_ms`(往復時間の計測用)
    pub echo_ms: u32,
    /// 両者の入力が確定したフレームの番号と状態の要約値
    pub check: (u32, u32),
    /// `inputs[0]`が何フレーム目の入力か
    pub start: u32,
    pub inputs: Vec<Input>,
}

impl Message {
    pub fn encode(&self) -> Vec<u8> {
        let mut o = Vec::with_capacity(64);
        match self {
            Message::Hello { protocol } => {
                o.push(1);
                o.extend(protocol.to_le_bytes());
            }
            Message::Start { protocol, seed, map } => {
                o.push(2);
                o.extend(protocol.to_le_bytes());
                o.extend(seed.to_le_bytes());
                o.push(*map);
            }
            Message::Inputs(m) => {
                o.push(3);
                for v in [m.frame, m.ack, m.time_ms, m.echo_ms, m.check.0, m.check.1, m.start] {
                    o.extend(v.to_le_bytes());
                }
                o.push(m.lead as u8);
                debug_assert!(m.inputs.len() <= MAX_INPUTS);
                o.push(m.inputs.len() as u8);
                for i in &m.inputs {
                    o.extend(i.to_bytes());
                }
            }
            Message::Bye => o.push(4),
        }
        o
    }

    pub fn decode(bytes: &[u8]) -> Option<Message> {
        let mut r = Reader(bytes);
        let m = match r.u8()? {
            1 => Message::Hello { protocol: r.u16()? },
            2 => Message::Start { protocol: r.u16()?, seed: r.u64()?, map: r.u8()? },
            3 => {
                let mut m = Inputs {
                    frame: r.u32()?,
                    ack: r.u32()?,
                    time_ms: r.u32()?,
                    echo_ms: r.u32()?,
                    check: (r.u32()?, r.u32()?),
                    start: r.u32()?,
                    lead: r.u8()? as i8,
                    inputs: Vec::new(),
                };
                let n = r.u8()? as usize;
                if n > MAX_INPUTS {
                    return None;
                }
                for _ in 0..n {
                    m.inputs.push(Input::from_bytes(r.take()?));
                }
                Message::Inputs(m)
            }
            4 => Message::Bye,
            _ => return None,
        };
        r.0.is_empty().then_some(m)
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }
    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }
    fn u64(&mut self) -> Option<u64> {
        self.take().map(u64::from_le_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_reject_garbage() {
        let msgs = [
            Message::Hello { protocol: 7 },
            Message::Start { protocol: 7, seed: u64::MAX - 3, map: 2 },
            Message::Inputs(Inputs {
                frame: 100,
                ack: 98,
                lead: -3,
                time_ms: 5,
                echo_ms: 6,
                check: (60, 0xDEAD_BEEF),
                start: 97,
                inputs: vec![Input { buttons: 0x51, choice: 2, aim: 54321 }; 5],
            }),
            Message::Bye,
        ];
        for m in msgs {
            let b = m.encode();
            assert_eq!(Message::decode(&b), Some(m));
            for cut in 0..b.len() {
                assert_eq!(Message::decode(&b[..cut]), None);
            }
            let mut long = b.clone();
            long.push(0);
            assert_eq!(Message::decode(&long), None);
        }
        assert_eq!(Message::decode(&[3; 40]), None);
        assert_eq!(Message::decode(&[99]), None);
    }
}
