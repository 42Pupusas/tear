//! Window state tracking.
//!
//! This module provides utilities for tracking active windows from Hyprland.

use crate::types::{HyprlandEvent, Window};
use std::collections::HashMap;

/// Tracks the state of windows in Hyprland.
///
/// This maintains a list of active windows and updates them based on
/// events received from the IPC stream.
#[derive(Debug, Clone, Default)]
pub struct WindowTracker {
    /// Map of window address to window info.
    windows: HashMap<String, Window>,
    /// Currently focused window address (if any).
    focused: Option<String>,
    /// Current workspace ID.
    current_workspace: i32,
}

impl WindowTracker {
    /// Create a new window tracker.
    #[must_use]
    pub fn new() -> Self {
        Self {
            windows: HashMap::new(),
            focused: None,
            current_workspace: 1,
        }
    }

    /// Update tracker state based on an event.
    ///
    /// Returns `true` if the event caused a change in tracked windows.
    pub fn handle_event(&mut self, event: &HyprlandEvent) -> bool {
        match event {
            HyprlandEvent::WindowOpened {
                address,
                workspace_id,
                class,
                title,
            } => {
                let window = Window::new(
                    address.clone(),
                    class.clone(),
                    title.clone(),
                    *workspace_id,
                    false,
                );
                self.windows.insert(address.clone(), window);
                true
            }
            HyprlandEvent::WindowClosed { address } => {
                if self.focused.as_ref() == Some(address) {
                    self.focused = None;
                }
                self.windows.remove(address).is_some()
            }
            HyprlandEvent::WindowFocused { address } => {
                // Update old focused window
                if let Some(old_addr) = &self.focused {
                    if let Some(window) = self.windows.get_mut(old_addr) {
                        window.focused = false;
                    }
                }

                // Update new focused window
                if address.is_empty() {
                    self.focused = None;
                } else {
                    self.focused = Some(address.clone());
                    // Try to find and update the window
                    // Note: activewindow event doesn't give us the address directly
                    // We might need to query all windows to find the match
                    for window in self.windows.values_mut() {
                        window.focused = false;
                    }
                }
                true
            }
            HyprlandEvent::WindowTitleChanged { address, title } => {
                if let Some(window) = self.windows.get_mut(address) {
                    window.title.clone_from(title);
                    true
                } else {
                    false
                }
            }
            HyprlandEvent::WorkspaceChanged { workspace_id } => {
                self.current_workspace = *workspace_id;
                true
            }
            HyprlandEvent::Unknown { .. } => false,
        }
    }

    /// Get all tracked windows.
    #[must_use]
    pub fn windows(&self) -> Vec<&Window> {
        self.windows.values().collect()
    }

    /// Get windows on the current workspace.
    #[must_use]
    pub fn current_workspace_windows(&self) -> Vec<&Window> {
        self.windows
            .values()
            .filter(|w| w.workspace_id == self.current_workspace)
            .collect()
    }

    /// Get all tracked windows (mutable).
    pub fn windows_mut(&mut self) -> Vec<&mut Window> {
        self.windows.values_mut().collect()
    }

    /// Get the currently focused window.
    #[must_use]
    pub fn focused_window(&self) -> Option<&Window> {
        self.focused
            .as_ref()
            .and_then(|addr| self.windows.get(addr))
    }

    /// Get the current workspace ID.
    #[must_use]
    pub const fn current_workspace(&self) -> i32 {
        self.current_workspace
    }

    /// Clear all tracked windows.
    pub fn clear(&mut self) {
        self.windows.clear();
        self.focused = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_window_tracker_open_close() {
        let mut tracker = WindowTracker::new();

        let open_event = HyprlandEvent::WindowOpened {
            address: "0x123".to_string(),
            workspace_id: 1,
            class: "firefox".to_string(),
            title: "Mozilla Firefox".to_string(),
        };

        assert!(tracker.handle_event(&open_event));
        assert_eq!(tracker.windows().len(), 1);

        let close_event = HyprlandEvent::WindowClosed {
            address: "0x123".to_string(),
        };

        assert!(tracker.handle_event(&close_event));
        assert_eq!(tracker.windows().len(), 0);
    }

    #[test]
    fn test_window_tracker_focus() {
        let mut tracker = WindowTracker::new();

        tracker.handle_event(&HyprlandEvent::WindowOpened {
            address: "0x123".to_string(),
            workspace_id: 1,
            class: "firefox".to_string(),
            title: "Firefox".to_string(),
        });

        tracker.handle_event(&HyprlandEvent::WindowFocused {
            address: "0x123".to_string(),
        });

        assert_eq!(tracker.focused, Some("0x123".to_string()));
    }

    #[test]
    fn test_window_tracker_workspace() {
        let mut tracker = WindowTracker::new();

        tracker.handle_event(&HyprlandEvent::WindowOpened {
            address: "0x1".to_string(),
            workspace_id: 1,
            class: "app1".to_string(),
            title: "App 1".to_string(),
        });

        tracker.handle_event(&HyprlandEvent::WindowOpened {
            address: "0x2".to_string(),
            workspace_id: 2,
            class: "app2".to_string(),
            title: "App 2".to_string(),
        });

        assert_eq!(tracker.current_workspace(), 1);
        assert_eq!(tracker.current_workspace_windows().len(), 1);

        tracker.handle_event(&HyprlandEvent::WorkspaceChanged { workspace_id: 2 });
        assert_eq!(tracker.current_workspace(), 2);
        assert_eq!(tracker.current_workspace_windows().len(), 1);
    }

    #[test]
    fn test_window_title_changed() {
        let mut tracker = WindowTracker::new();

        tracker.handle_event(&HyprlandEvent::WindowOpened {
            address: "0x123".to_string(),
            workspace_id: 1,
            class: "firefox".to_string(),
            title: "Old Title".to_string(),
        });

        tracker.handle_event(&HyprlandEvent::WindowTitleChanged {
            address: "0x123".to_string(),
            title: "New Title".to_string(),
        });

        let windows = tracker.windows();
        let window = windows.first().unwrap();
        assert_eq!(window.title, "New Title");
    }
}
