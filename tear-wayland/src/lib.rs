//! Wayland layer shell abstractions for tear dock.
//!
//! This crate provides low-level Wayland integration using smithay-client-toolkit,
//! including layer shell surface management, SHM buffer allocation, and pointer events.

pub mod buffer;
pub mod pointer;
pub mod surface;

pub use buffer::{parse_hex_color, BufferError, ShmBuffer};
pub use pointer::{MouseButton, PointerEvent, PointerState};
pub use surface::{DockEdge, Layer, LayerSurfaceConfig};
