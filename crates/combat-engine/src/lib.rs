//! Deterministic, headless command evaluation and event reduction.
//!
//! The engine has no Tauri, DOM, SQLite, OS randomness, or wall-clock dependency.
//! Event IDs are supplied through a port, and replay applies recorded facts only.

mod contract;
mod engine;

pub use contract::*;
pub use engine::*;
