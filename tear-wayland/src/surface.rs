//! Layer shell surface management.
//!
//! This module provides abstractions over Wayland layer shell surfaces for creating
//! dock-style applications that can be positioned at screen edges.

/// Configuration for creating a layer surface.
#[derive(Debug, Clone)]
pub struct LayerSurfaceConfig {
    /// Namespace for the layer surface (used for identification).
    pub namespace: String,
    /// Which layer to place the surface on.
    pub layer: Layer,
    /// Which edge to position the dock at.
    pub edge: DockEdge,
    /// Exclusive zone in pixels (space reserved for this surface).
    pub exclusive_zone: i32,
    /// Width of the surface in pixels (0 = compositor chooses).
    pub width: u32,
    /// Height of the surface in pixels (0 = compositor chooses).
    pub height: u32,
}

/// Layer shell layer priority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Background,
    Bottom,
    Top,
    Overlay,
}

impl From<Layer> for smithay_client_toolkit::shell::wlr_layer::Layer {
    fn from(layer: Layer) -> Self {
        match layer {
            Layer::Background => Self::Background,
            Layer::Bottom => Self::Bottom,
            Layer::Top => Self::Top,
            Layer::Overlay => Self::Overlay,
        }
    }
}

impl From<tear_config::Layer> for Layer {
    fn from(layer: tear_config::Layer) -> Self {
        match layer {
            tear_config::Layer::Background => Self::Background,
            tear_config::Layer::Bottom => Self::Bottom,
            tear_config::Layer::Top => Self::Top,
            tear_config::Layer::Overlay => Self::Overlay,
        }
    }
}

/// Dock edge position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockEdge {
    Top,
    Bottom,
    Left,
    Right,
}

impl From<DockEdge> for smithay_client_toolkit::shell::wlr_layer::Anchor {
    fn from(edge: DockEdge) -> Self {
        match edge {
            // Bottom dock: anchored to bottom, left, and right
            DockEdge::Bottom => Self::BOTTOM | Self::LEFT | Self::RIGHT,
            // Top dock: anchored to top, left, and right
            DockEdge::Top => Self::TOP | Self::LEFT | Self::RIGHT,
            // Left dock: anchored to left, top, and bottom
            DockEdge::Left => Self::LEFT | Self::TOP | Self::BOTTOM,
            // Right dock: anchored to right, top, and bottom
            DockEdge::Right => Self::RIGHT | Self::TOP | Self::BOTTOM,
        }
    }
}

impl From<tear_config::Position> for DockEdge {
    fn from(position: tear_config::Position) -> Self {
        match position {
            tear_config::Position::Top => Self::Top,
            tear_config::Position::Bottom => Self::Bottom,
            tear_config::Position::Left => Self::Left,
            tear_config::Position::Right => Self::Right,
        }
    }
}
