//! Shared behavior and procedural kitten illustrations, also exported to the offline playground.
pub mod motion;
pub mod art;
pub mod stage;
pub mod poses;
#[cfg(target_arch="wasm32")]
mod web;
