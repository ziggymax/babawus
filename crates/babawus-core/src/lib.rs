//! All Babawus logic: versioning, configuration, log, name rules, verdicts, and the media
//! that udisks2 reports.
//!
//! This crate must stay free of UI code.

pub mod app;
pub mod autostart;
pub mod backup_screen;
pub mod choose_screen;
pub mod config;
pub mod copy;
pub mod coverage_screen;
pub mod debug;
pub mod error;
pub mod exclude;
pub mod format;
pub mod format_screen;
pub mod fs;
pub mod help;
pub mod history_screen;
pub mod identity;
pub mod language;
pub mod lock;
pub mod log;
pub mod media;
pub mod medium;
pub mod names;
pub mod names_screen;
pub mod ports;
pub mod reminder;
pub mod restore;
pub mod restore_screen;
pub mod run;
pub mod scan;
pub mod settings;
pub mod setup_screen;
mod skipped_list;
pub mod start_screen;
pub mod text;
mod text_copy;
pub mod time;
pub mod verdict;
pub mod verdict_screen;
pub mod versions;
pub mod work;

/// The version of Babawus.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
