//! Control Desk native agent. Everything the phone can ask for lives in the shared modules;
//! `platform` only supplies small primitives, so behaviour is the same on the three systems.
pub mod agent;
pub mod auth;
pub mod autostart;
pub mod deck;
pub mod files;
pub mod http;
pub mod keys;
pub mod logging;
pub mod model;
pub mod obs;
pub mod platform;
pub mod process;
pub mod server;
pub mod sounds;
pub mod update;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub type Result<T> = std::result::Result<T, String>;
