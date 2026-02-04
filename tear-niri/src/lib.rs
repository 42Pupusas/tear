//! Niri IPC integration library.
//!
//! This crate provides functionality to interact with the Niri Wayland compositor
//! via its IPC interface using JSON.

pub mod ipc;
pub mod types;

pub use types::{NiriEvent, Window};
