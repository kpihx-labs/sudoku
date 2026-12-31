pub mod engine;
pub mod game;
pub mod logic;
pub mod rules;
pub mod scores;

#[cfg(target_arch = "wasm32")]
mod browser;
#[cfg(not(target_arch = "wasm32"))]
pub mod cli;
#[cfg(not(target_arch = "wasm32"))]
pub mod ui;
