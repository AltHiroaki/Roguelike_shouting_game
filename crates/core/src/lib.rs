//! VECTOR ARENA の対戦ルール。
//!
//! 描画にも通信にも依存せず、同じ入力列からは必ず同じ結果になる([`Sim::step`])。
//! ロールバック通信はこの性質を前提にしているので、このクレートでは
//! 時刻・OSの乱数・`std` の三角関数を使わないこと。

pub mod ability;
pub mod bot;
pub mod bullet;
pub mod consts;
pub mod input;
pub mod map;
pub mod math;
pub mod player;
pub mod rng;
pub mod sim;
pub mod stats;

pub use ability::Ability;
pub use input::Input;
pub use map::{MapKind, Wall};
pub use math::V2;
pub use sim::{Event, Phase, Sim};
