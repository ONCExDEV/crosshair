pub mod art;
pub mod config;
pub mod library;
pub mod live;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod mac;
pub mod parts;
pub mod render;
pub mod shortcut;
pub mod update;
pub mod valorant;
#[cfg(unix)]
pub mod state;
pub mod sys;
#[cfg(unix)]
pub mod unix;
#[cfg(windows)]
pub mod win;

/// The name shown everywhere in the app. Change it here to rebrand.
pub const APP_NAME: &str = "Pinpoint";
