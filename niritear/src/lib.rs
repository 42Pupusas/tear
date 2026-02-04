//! Niritear - A Wayland dock for Niri
//!
//! This library provides the core functionality for a configurable,
//! auto-hiding dock with support for pinned applications and active window tracking.

pub mod icons;
pub mod layout;

// Re-export main types
pub use layout::Window;

// Error type for the dock application
use thiserror::Error;

/// Errors that can occur in the dock application.
#[derive(Debug, Error)]
pub enum DockError {
    #[error("Wayland connection error: {0}")]
    WaylandConnect(#[from] wayland_client::ConnectError),

    #[error("Wayland protocol error: {0}")]
    WaylandProtocol(#[from] wayland_client::backend::WaylandError),

    #[error("Wayland globals error: {0}")]
    WaylandGlobals(#[from] wayland_client::globals::GlobalError),

    #[error("Wayland bind error: {0}")]
    WaylandBind(#[from] wayland_client::globals::BindError),

    #[error("Wayland dispatch error: {0}")]
    WaylandDispatch(#[from] wayland_client::DispatchError),

    #[error("Event loop error: {0}")]
    EventLoop(#[from] calloop::Error),

    #[error("SHM pool creation error: {0}")]
    ShmPoolCreate(String),

    #[error("SHM buffer creation error: {0}")]
    ShmBufferCreate(String),

    #[error("Buffer activation error: {0}")]
    BufferActivate(String),

    #[error("{0}")]
    Other(String),

    #[error("Niri IPC error: {0}")]
    NiriIpc(#[from] tear_niri::ipc::IpcError),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Drawing error: {0}")]
    Drawing(String),

    #[error("Integer conversion error: {0}")]
    IntConversion(#[from] std::num::TryFromIntError),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
