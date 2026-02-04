//! Common types for Hyprland integration.

use serde::{Deserialize, Serialize};

/// Represents an active window in Hyprland.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ActiveWindow {
    pub address: String,
    pub class: String,
    pub title: String,
    pub focused: bool,
}
