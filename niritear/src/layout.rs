//! Icon layout calculation for the dock.

use tear_config::Config;

/// Unified window representation that works with any compositor.
#[derive(Debug, Clone)]
pub struct Window {
    /// Window address/identifier.
    pub address: String,
    /// Window class/app ID.
    pub class: String,
    /// Window title.
    pub title: String,
    /// Whether this window is focused.
    pub focused: bool,
}

impl Window {
    /// Create from Niri window.
    #[must_use]
    pub fn from_niri(w: &tear_niri::Window) -> Self {
        Self {
            address: w.id.to_string(),
            class: w.app_id.clone().unwrap_or_default(),
            title: w.title.clone().unwrap_or_default(),
            focused: w.is_focused,
        }
    }

    /// Get display name.
    #[must_use]
    pub fn display_name(&self) -> &str {
        if self.class.is_empty() {
            &self.title
        } else {
            &self.class
        }
    }
}

/// Type of icon in the dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconType {
    /// Pinned application.
    Pinned,
    /// Active window.
    Active,
}

/// Represents a positioned icon in the dock.
#[derive(Debug, Clone)]
pub struct IconPosition {
    /// X coordinate of the icon's top-left corner.
    pub x: u32,
    /// Y coordinate of the icon's top-left corner.
    pub y: u32,
    /// Icon width.
    pub width: u32,
    /// Icon height.
    pub height: u32,
    /// Icon index within its type (pinned or active).
    pub index: usize,
    /// Display label for the icon.
    pub label: String,
    /// Type of icon (pinned or active).
    pub icon_type: IconType,
    /// Window address (for active windows).
    pub window_address: Option<String>,
}

/// Calculate icon positions for the dock layout.
///
/// Returns a list of positioned icons based on the dock configuration.
#[must_use]
pub fn calculate_layout(config: &Config, dock_width: u32, dock_height: u32) -> Vec<IconPosition> {
    let icon_size = config.dock.style.icon_size;
    let padding = config.dock.style.padding;
    let spacing = config.dock.style.spacing;

    let mut positions = Vec::new();

    // Calculate starting X position (left-aligned with padding)
    let mut current_x = padding;

    // Calculate Y position (vertically centered)
    let y = (dock_height.saturating_sub(icon_size)) / 2;

    // Create positions for each pinned app
    for (index, app) in config.dock.pinned.apps.iter().enumerate() {
        // Check if we have space for this icon
        if current_x + icon_size + padding > dock_width {
            break; // No more space, stop adding icons
        }

        positions.push(IconPosition {
            x: current_x,
            y,
            width: icon_size,
            height: icon_size,
            index,
            label: app.name.clone(),
            icon_type: IconType::Pinned,
            window_address: None,
        });

        // Move to next icon position
        current_x += icon_size + spacing;
    }

    positions
}

/// Calculate icon positions including both pinned apps and active windows.
#[must_use]
pub fn calculate_hybrid_layout(
    config: &Config,
    dock_width: u32,
    dock_height: u32,
    active_windows: &[Window],
) -> Vec<IconPosition> {
    let icon_size = config.dock.style.icon_size;
    let padding = config.dock.style.padding;
    let spacing = config.dock.style.spacing;

    let mut positions = Vec::new();
    let mut current_x = padding;
    let y = (dock_height.saturating_sub(icon_size)) / 2;

    // Add pinned apps first
    for (index, app) in config.dock.pinned.apps.iter().enumerate() {
        if current_x + icon_size + padding > dock_width {
            break;
        }

        positions.push(IconPosition {
            x: current_x,
            y,
            width: icon_size,
            height: icon_size,
            index,
            label: app.name.clone(),
            icon_type: IconType::Pinned,
            window_address: None,
        });

        current_x += icon_size + spacing;
    }

    // Add separator space if we have both pinned apps and active windows
    if !config.dock.pinned.apps.is_empty() && !active_windows.is_empty() {
        current_x += spacing * 2; // Extra space for visual separation
    }

    // Add active windows
    for (index, window) in active_windows.iter().enumerate() {
        if current_x + icon_size + padding > dock_width {
            break;
        }

        positions.push(IconPosition {
            x: current_x,
            y,
            width: icon_size,
            height: icon_size,
            index,
            label: window.display_name().to_string(),
            icon_type: IconType::Active,
            window_address: Some(window.address.clone()),
        });

        current_x += icon_size + spacing;
    }

    positions
}

/// Check if a point is within an icon's bounds.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn point_in_icon(icon: &IconPosition, x: f64, y: f64) -> bool {
    // Convert coordinates, handling negative values
    let x_u32 = if x >= 0.0 { x as u32 } else { return false };
    let y_u32 = if y >= 0.0 { y as u32 } else { return false };

    x_u32 >= icon.x
        && x_u32 < icon.x + icon.width
        && y_u32 >= icon.y
        && y_u32 < icon.y + icon.height
}

/// Find which icon (if any) contains the given point.
/// Returns the index in the icons array (not the icon's internal index field).
#[must_use]
pub fn find_icon_at_point(icons: &[IconPosition], x: f64, y: f64) -> Option<usize> {
    icons
        .iter()
        .enumerate()
        .find(|(_, icon)| point_in_icon(icon, x, y))
        .map(|(idx, _)| idx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tear_config::{Config, PinnedApp};

    #[test]
    fn test_calculate_layout_empty() {
        let config = Config::default();
        let positions = calculate_layout(&config, 1920, 64);
        assert_eq!(positions.len(), 0);
    }

    #[test]
    fn test_calculate_layout_with_apps() {
        let mut config = Config::default();
        config.dock.pinned.apps = vec![
            PinnedApp {
                name: "App1".to_string(),
                command: "app1".to_string(),
                icon: None,
            },
            PinnedApp {
                name: "App2".to_string(),
                command: "app2".to_string(),
                icon: None,
            },
        ];

        let positions = calculate_layout(&config, 1920, 64);
        assert_eq!(positions.len(), 2);

        // Check first icon
        assert_eq!(positions[0].index, 0);
        assert_eq!(positions[0].label, "App1");
        assert_eq!(positions[0].x, 8); // padding
        assert_eq!(positions[0].width, 48);

        // Check second icon (48 + 4 spacing)
        assert_eq!(positions[1].index, 1);
        assert_eq!(positions[1].label, "App2");
        assert_eq!(positions[1].x, 60); // 8 + 48 + 4
    }

    #[test]
    fn test_point_in_icon() {
        let icon = IconPosition {
            x: 10,
            y: 10,
            width: 48,
            height: 48,
            index: 0,
            label: "Test".to_string(),
            icon_type: IconType::Pinned,
            window_address: None,
        };

        assert!(point_in_icon(&icon, 10.0, 10.0)); // Top-left corner
        assert!(point_in_icon(&icon, 30.0, 30.0)); // Middle
        assert!(point_in_icon(&icon, 57.0, 57.0)); // Bottom-right (just inside)
        assert!(!point_in_icon(&icon, 58.0, 58.0)); // Just outside
        assert!(!point_in_icon(&icon, 5.0, 5.0)); // Outside top-left
    }

    #[test]
    fn test_find_icon_at_point() {
        let icons = vec![
            IconPosition {
                x: 10,
                y: 10,
                width: 48,
                height: 48,
                index: 0,
                label: "Icon1".to_string(),
                icon_type: IconType::Pinned,
                window_address: None,
            },
            IconPosition {
                x: 62,
                y: 10,
                width: 48,
                height: 48,
                index: 1,
                label: "Icon2".to_string(),
                icon_type: IconType::Pinned,
                window_address: None,
            },
        ];

        assert_eq!(find_icon_at_point(&icons, 30.0, 30.0), Some(0));
        assert_eq!(find_icon_at_point(&icons, 80.0, 30.0), Some(1));
        assert_eq!(find_icon_at_point(&icons, 5.0, 5.0), None);
        assert_eq!(find_icon_at_point(&icons, 200.0, 30.0), None);
    }

    #[test]
    fn test_layout_respects_width_limit() {
        let mut config = Config::default();
        // Add many apps
        for i in 0..100 {
            config.dock.pinned.apps.push(PinnedApp {
                name: format!("App{i}"),
                command: format!("app{i}"),
                icon: None,
            });
        }

        // Small dock width
        let positions = calculate_layout(&config, 200, 64);

        // Should stop adding icons when space runs out
        // 200 width - 8 padding on each side = 184 usable
        // Each icon: 48 + 4 spacing = 52 pixels
        // 184 / 52 = ~3.5, so should fit 3 icons
        assert!(positions.len() <= 4);

        // Verify no icon extends past the edge
        for pos in &positions {
            assert!(pos.x + pos.width + config.dock.style.padding <= 200);
        }
    }
}
