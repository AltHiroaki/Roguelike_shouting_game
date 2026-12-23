//! ロールバック通信。
//!
//! 端末同士は操作([`arena_core::Input`])だけを送り合い、対戦の計算は両方の端末が
//! それぞれ行う。相手の操作が届く前は予測で先に進め、予測が外れたら
//! 過去の状態まで戻って計算し直す。そのため、自分の操作は通信の遅れを待たずに反映される。

pub mod message;
pub mod online;
pub mod session;

pub use online::{EndReason, Online, Status};
pub use session::Session;
