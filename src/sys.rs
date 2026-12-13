//! The parts that talk to the operating system, under the same names on every
//! system. `win.rs`, `linux.rs` and `mac.rs` hold the real code.

#[cfg(target_os = "linux")]
pub use crate::linux::*;
#[cfg(target_os = "macos")]
pub use crate::mac::*;
#[cfg(windows)]
pub use crate::win::*;

pub struct MonitorInfo {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub primary: bool,
}

impl MonitorInfo {
    pub fn w(&self) -> i32 {
        self.right - self.left
    }
    pub fn h(&self) -> i32 {
        self.bottom - self.top
    }
    pub fn cx(&self) -> i32 {
        self.left + self.w() / 2
    }
    pub fn cy(&self) -> i32 {
        self.top + self.h() / 2
    }
}
