//! Configuration parsing for the tear dock application.
//!
//! This crate provides TOML-based configuration with serde integration.

pub mod schema;

pub use schema::{Config, DockConfig, HyprlandConfig, Layer, PinnedApp, Position, StyleConfig};

use std::fs;
use std::path::Path;
use thiserror::Error;

/// Errors that can occur during configuration loading.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Failed to read config file: {0}")]
    IoError(#[from] std::io::Error),

    #[error("Failed to parse TOML config: {0}")]
    ParseError(#[from] toml::de::Error),

    #[error("Failed to serialize config: {0}")]
    SerializeError(#[from] toml::ser::Error),
}

impl Config {
    /// Load configuration from a TOML file.
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self, ConfigError> {
        let contents = fs::read_to_string(path)?;
        let config: Self = toml::from_str(&contents)?;
        Ok(config)
    }

    /// Serialize configuration to TOML string.
    pub fn to_toml_string(&self) -> Result<String, ConfigError> {
        Ok(toml::to_string_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert_eq!(config.dock.position, Position::Bottom);
        assert_eq!(config.dock.layer, Layer::Bottom);
        assert_eq!(config.dock.height, 64);
        assert!(config.dock.auto_hide);
        assert_eq!(config.dock.hide_delay_ms, 2000);
    }

    #[test]
    fn test_config_serialization() {
        let config = Config::default();
        let toml_str = config.to_toml_string().expect("serialization failed");
        assert!(toml_str.contains("[dock]"));
        assert!(toml_str.contains("[hyprland]"));
    }

    #[test]
    fn test_config_deserialization() {
        let toml_str = r##"
            [dock]
            position = "top"
            layer = "overlay"
            height = 48
            auto_hide = false
            hide_delay_ms = 1000

            [dock.style]
            background = "#000000ff"
            icon_size = 32
            padding = 4
            spacing = 2
            hover_brightness = 1.5
            click_flash_duration_ms = 200

            [dock.pinned]
            apps = []

            [hyprland]
            show_active_windows = false
            current_workspace_only = true
        "##;

        let config: Config = toml::from_str(toml_str).expect("deserialization failed");
        assert_eq!(config.dock.position, Position::Top);
        assert_eq!(config.dock.layer, Layer::Overlay);
        assert_eq!(config.dock.height, 48);
        assert!(!config.dock.auto_hide);
        assert!(!config.hyprland.show_active_windows);
        assert!(config.hyprland.current_workspace_only);
    }

    #[test]
    fn test_pinned_apps() {
        let toml_str = r##"
            [dock]
            position = "bottom"
            layer = "bottom"
            height = 64
            auto_hide = true
            hide_delay_ms = 2000

            [dock.style]
            background = "#1e1e2eff"
            icon_size = 48
            padding = 8
            spacing = 4
            hover_brightness = 1.2
            click_flash_duration_ms = 100

            [dock.pinned]
            apps = [
                { name = "Firefox", command = "firefox", icon = "firefox" },
                { name = "Terminal", command = "kitty" },
            ]

            [hyprland]
            show_active_windows = true
            current_workspace_only = false
        "##;

        let config: Config = toml::from_str(toml_str).expect("deserialization failed");
        assert_eq!(config.dock.pinned.apps.len(), 2);
        assert_eq!(config.dock.pinned.apps[0].name, "Firefox");
        assert_eq!(config.dock.pinned.apps[0].command, "firefox");
        assert_eq!(config.dock.pinned.apps[0].icon, Some("firefox".to_string()));
        assert_eq!(config.dock.pinned.apps[1].icon, None);
    }
}
