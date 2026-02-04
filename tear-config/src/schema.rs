//! Configuration schema definitions.

use serde::{Deserialize, Serialize};

/// Main configuration for the tear dock.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Config {
    #[serde(default)]
    pub dock: DockConfig,
    #[serde(default)]
    pub hyprland: HyprlandConfig,
}

/// Dock-specific configuration.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DockConfig {
    pub position: Position,
    pub layer: Layer,
    pub height: u32,
    pub auto_hide: bool,
    pub hide_delay_ms: u64,
    pub style: StyleConfig,
    pub pinned: PinnedAppsConfig,
}

/// Pinned applications configuration.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct PinnedAppsConfig {
    pub apps: Vec<PinnedApp>,
}

/// A single pinned application.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PinnedApp {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub icon: Option<String>,
}

/// Style configuration.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StyleConfig {
    pub background: String,
    pub icon_size: u32,
    pub padding: u32,
    pub spacing: u32,
    pub hover_brightness: f32,
    pub click_flash_duration_ms: u64,
}

/// Dock position on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Position {
    Top,
    Bottom,
    Left,
    Right,
}

/// Layer shell layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Layer {
    Background,
    Bottom,
    Top,
    Overlay,
}

/// Hyprland-specific configuration.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HyprlandConfig {
    #[serde(default = "default_true")]
    pub show_active_windows: bool,
    #[serde(default)]
    pub current_workspace_only: bool,
}

impl Default for HyprlandConfig {
    fn default() -> Self {
        Self {
            show_active_windows: true,
            current_workspace_only: false,
        }
    }
}

const fn default_true() -> bool {
    true
}

impl Default for DockConfig {
    fn default() -> Self {
        Self {
            position: Position::Bottom,
            layer: Layer::Bottom,
            height: 64,
            auto_hide: true,
            hide_delay_ms: 2000,
            style: StyleConfig::default(),
            pinned: PinnedAppsConfig::default(),
        }
    }
}


impl Default for StyleConfig {
    fn default() -> Self {
        Self {
            background: "#1e1e2eff".to_string(),
            icon_size: 48,
            padding: 8,
            spacing: 4,
            hover_brightness: 1.2,
            click_flash_duration_ms: 100,
        }
    }
}
