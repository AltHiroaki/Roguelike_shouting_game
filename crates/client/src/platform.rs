//! ブラウザの機能への窓口。実体は`web/play/bridge.js`にある。
//! デスクトップ版は開発用で、オンライン対戦と効果音は使えない。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub enum NetStatus {
    Idle,
    /// 仲介サーバーか相手に接続中
    Connecting,
    /// 部屋を作り、相手を待っている
    Waiting,
    Open,
    Closed,
    RoomNotFound,
    RoomFull,
    /// 仲介サーバーにつながらない
    NoSignal,
    /// 相手は見つかったが、直接の通信路が作れない
    Blocked,
    /// デスクトップ版など、通信機能がない環境
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Sound {
    Click,
    Shot,
    EnemyShot,
    Hit,
    Hurt,
    Blocked,
    Guard,
    Bounce,
    Reload,
    Teleport,
    TheWorld,
    Knockout,
    Tick,
    Go,
    Pick,
    Win,
    Lose,
    Explosion,
    Freeze,
    LastStand,
    Graze,
}

pub use imp::*;

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::{NetStatus, Sound};

    #[link(wasm_import_module = "env")]
    extern "C" {
        fn arena_now() -> f64;
        fn arena_random() -> f64;
        fn arena_is_touch() -> i32;
        fn arena_net_host(code: u32);
        fn arena_net_join(code: u32);
        fn arena_net_close();
        fn arena_net_status() -> i32;
        fn arena_net_send(ptr: *const u8, len: u32);
        fn arena_net_recv(ptr: *mut u8, cap: u32) -> i32;
        fn arena_invited_room() -> i32;
        fn arena_share(code: u32) -> i32;
        fn arena_sound(id: i32);
        fn arena_muted() -> i32;
        fn arena_set_muted(on: i32);
        fn arena_vibrate(ms: i32);
        fn arena_toggle_fullscreen() -> i32;
    }

    pub fn now_ms() -> f64 {
        unsafe { arena_now() }
    }
    pub fn random_seed() -> u64 {
        unsafe { arena_random() as u64 }
    }
    pub fn prefers_touch() -> bool {
        unsafe { arena_is_touch() != 0 }
    }
    pub fn net_host(code: u32) {
        unsafe { arena_net_host(code) }
    }
    pub fn net_join(code: u32) {
        unsafe { arena_net_join(code) }
    }
    pub fn net_close() {
        unsafe { arena_net_close() }
    }
    pub fn net_status() -> NetStatus {
        match unsafe { arena_net_status() } {
            0 => NetStatus::Idle,
            1 => NetStatus::Connecting,
            2 => NetStatus::Waiting,
            3 => NetStatus::Open,
            4 => NetStatus::Closed,
            5 => NetStatus::RoomNotFound,
            6 => NetStatus::RoomFull,
            7 => NetStatus::NoSignal,
            8 => NetStatus::Blocked,
            _ => NetStatus::Unsupported,
        }
    }
    pub fn net_send(data: &[u8]) {
        unsafe { arena_net_send(data.as_ptr(), data.len() as u32) }
    }
    pub fn net_recv() -> Option<Vec<u8>> {
        let mut buf = [0u8; 512];
        let n = unsafe { arena_net_recv(buf.as_mut_ptr(), buf.len() as u32) };
        (n > 0).then(|| buf[..(n as usize).min(buf.len())].to_vec())
    }
    /// 招待リンクから開かれたときの部屋番号
    pub fn invited_room() -> Option<u32> {
        u32::try_from(unsafe { arena_invited_room() }).ok()
    }
    /// 招待リンクを共有する。共有画面がなければコピーし、そのとき`true`を返す
    pub fn share_room(code: u32) -> bool {
        unsafe { arena_share(code) != 0 }
    }
    pub fn play(s: Sound) {
        unsafe { arena_sound(s as i32) }
    }
    pub fn muted() -> bool {
        unsafe { arena_muted() != 0 }
    }
    pub fn set_muted(on: bool) {
        unsafe { arena_set_muted(on as i32) }
    }
    pub fn vibrate(ms: i32) {
        unsafe { arena_vibrate(ms) }
    }
    /// 全画面に対応していない端末(iPhoneなど)では`false`
    pub fn toggle_fullscreen() -> bool {
        unsafe { arena_toggle_fullscreen() != 0 }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::{NetStatus, Sound};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Instant, SystemTime, UNIX_EPOCH};

    static MUTED: AtomicBool = AtomicBool::new(false);
    static FULL: AtomicBool = AtomicBool::new(false);

    pub fn now_ms() -> f64 {
        static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
    }
    pub fn random_seed() -> u64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
    }
    pub fn prefers_touch() -> bool {
        std::env::args().any(|a| a == "--touch")
    }
    pub fn net_host(_: u32) {}
    pub fn net_join(_: u32) {}
    pub fn net_close() {}
    pub fn net_status() -> NetStatus {
        NetStatus::Unsupported
    }
    pub fn net_send(_: &[u8]) {}
    pub fn net_recv() -> Option<Vec<u8>> {
        None
    }
    pub fn invited_room() -> Option<u32> {
        None
    }
    pub fn share_room(_: u32) -> bool {
        false
    }
    pub fn play(_: Sound) {}
    pub fn muted() -> bool {
        MUTED.load(Ordering::Relaxed)
    }
    pub fn set_muted(on: bool) {
        MUTED.store(on, Ordering::Relaxed);
    }
    pub fn vibrate(_: i32) {}
    pub fn toggle_fullscreen() -> bool {
        let on = !FULL.fetch_xor(true, Ordering::Relaxed);
        macroquad::window::set_fullscreen(on);
        true
    }
}
