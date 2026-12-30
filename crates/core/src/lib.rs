//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod bubble;
pub mod calc;
pub mod charge;
pub mod codes;
pub mod config;
pub mod date;
pub mod edit;
pub mod feeds;
pub mod i18n;
pub mod ics;
pub mod knob;
pub mod layout;
pub mod looks;
pub mod lunar;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod scroll;
pub mod search;
pub mod stash;
pub mod store;
pub mod switcher;
pub mod tasks;
pub mod toast;
pub mod tray_menu;
pub mod tray_recovery;
pub mod usage;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Smooth-U-Evo";
