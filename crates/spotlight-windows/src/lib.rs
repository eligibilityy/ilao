//! Windows Adapters: the parts of the launcher that talk to Win32 directly.
//!
//! Window handles cross this boundary as plain `isize` values so callers don't need
//! the `windows` crate (Tauri uses its own copy of it).

#[cfg(windows)]
pub mod appearance;
#[cfg(windows)]
pub mod apps;
#[cfg(windows)]
pub mod clipboard;
#[cfg(windows)]
pub mod focus;
#[cfg(windows)]
pub mod notify;
#[cfg(windows)]
pub mod startup;
#[cfg(windows)]
pub mod window;
