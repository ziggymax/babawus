//! The platform layer: everything in `babawus-core` that depends on the operating system.
//!
//! See "Platform layer" in Requirements.md. Each operating system has a submodule, chosen at
//! compile time, that implements the ports of [`crate::ports`].

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::*;
