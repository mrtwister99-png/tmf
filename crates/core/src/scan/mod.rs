//! Scan dílna: 3D model z fotek pomocí průniku siluet (visual hull).
//! Čistá data a výpočty bez GPU a bez UI. Jednotky jsou metry, barvy sRGB 0–1.

pub mod export;
pub mod pipeline;
pub mod segment;
pub mod types;

pub use pipeline::{Stage, reconstruct};
pub use segment::Mask;
pub use types::*;
