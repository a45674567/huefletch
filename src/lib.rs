#![forbid(unsafe_code)]
pub mod adapter;
pub mod bridge;
pub mod classic;
pub mod commands;
pub mod controls;
pub mod gestures;
pub mod menus;
pub mod midi;
pub mod migrate;
pub mod pad;
pub mod panel;
pub mod setups;
pub mod shortcuts;
pub mod storage;
pub mod studio;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PLUGIN_VERSION: &str = include_str!("../VERSION").trim_ascii();
pub const PROTOCOL: u64 = 5;
pub const PORTS: (u16, u16) = (50650, 50651);
