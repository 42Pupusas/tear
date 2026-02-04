//! Types for Niri windows and events.

use serde::{Deserialize, Serialize};

/// Represents a window in Niri.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Window {
    /// Window ID.
    pub id: u64,
    /// Window title.
    pub title: Option<String>,
    /// Application ID (similar to window class).
    #[serde(rename = "app_id")]
    pub app_id: Option<String>,
    /// Process ID.
    pub pid: Option<u32>,
    /// Workspace ID the window is on.
    pub workspace_id: Option<u64>,
    /// Whether this window is currently focused.
    pub is_focused: bool,
    /// Whether the window is floating.
    pub is_floating: bool,
}

impl Window {
    /// Get a display name for this window (`app_id` or title).
    #[must_use]
    pub fn display_name(&self) -> &str {
        if let Some(app_id) = &self.app_id {
            if !app_id.is_empty() {
                return app_id;
            }
        }
        self.title.as_deref().unwrap_or("Unknown")
    }
}

/// Niri event stream events.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum NiriEvent {
    /// Windows list changed.
    WindowsChanged { windows: Vec<Window> },
    /// A window opened or changed.
    WindowOpenedOrChanged { window: Window },
    /// A window closed.
    WindowClosed { id: u64 },
    /// Window focus changed.
    WindowFocusChanged { id: Option<u64> },
    /// Workspaces changed.
    #[serde(rename_all = "camelCase")]
    WorkspacesChanged { workspaces: serde_json::Value },
    /// Keyboard layouts changed.
    #[serde(rename_all = "camelCase")]
    KeyboardLayoutsChanged { keyboard_layouts: serde_json::Value },
    /// Overview opened or closed.
    #[serde(rename_all = "camelCase")]
    OverviewOpenedOrClosed { is_open: bool },
    /// Config loaded.
    #[serde(rename_all = "camelCase")]
    ConfigLoaded { failed: bool },
    /// Casts changed.
    #[serde(rename_all = "camelCase")]
    CastsChanged { casts: serde_json::Value },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_window_display_name() {
        let window = Window {
            id: 1,
            title: Some("Terminal".to_string()),
            app_id: Some("Alacritty".to_string()),
            pid: Some(1234),
            workspace_id: Some(1),
            is_focused: false,
            is_floating: false,
        };
        assert_eq!(window.display_name(), "Alacritty");

        let window_no_app_id = Window {
            id: 2,
            title: Some("Browser".to_string()),
            app_id: None,
            pid: Some(5678),
            workspace_id: Some(1),
            is_focused: false,
            is_floating: false,
        };
        assert_eq!(window_no_app_id.display_name(), "Browser");
    }
}
