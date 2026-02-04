//! Hyprland IPC integration for tear dock.
//!
//! This crate provides IPC event listening and window state tracking
//! for Hyprland compositor integration.

pub mod ipc;
pub mod types;
pub mod window;

pub use ipc::{EventStream, IpcError};
pub use types::{HyprlandEvent, Window};
pub use window::WindowTracker;
