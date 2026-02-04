//! Common types for Hyprland integration.

use serde::{Deserialize, Serialize};

/// Represents an active window in Hyprland.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Window {
    /// Window address/identifier.
    pub address: String,
    /// Window class (application name).
    pub class: String,
    /// Window title.
    pub title: String,
    /// Workspace ID the window is on.
    pub workspace_id: i32,
    /// Whether this window is currently focused.
    pub focused: bool,
}

impl Window {
    /// Create a new window.
    #[must_use]
    pub const fn new(
        address: String,
        class: String,
        title: String,
        workspace_id: i32,
        focused: bool,
    ) -> Self {
        Self {
            address,
            class,
            title,
            workspace_id,
            focused,
        }
    }

    /// Get a display name for this window (class or title).
    #[must_use]
    pub fn display_name(&self) -> &str {
        if self.class.is_empty() {
            &self.title
        } else {
            &self.class
        }
    }
}

/// Events that can be received from Hyprland IPC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HyprlandEvent {
    /// A new window was opened.
    WindowOpened {
        /// Window address.
        address: String,
        /// Workspace ID.
        workspace_id: i32,
        /// Window class.
        class: String,
        /// Window title.
        title: String,
    },
    /// A window was closed.
    WindowClosed {
        /// Window address.
        address: String,
    },
    /// Window focus changed.
    WindowFocused {
        /// Window address (empty if no window focused).
        address: String,
    },
    /// Active window title changed.
    WindowTitleChanged {
        /// Window address.
        address: String,
        /// New title.
        title: String,
    },
    /// Workspace changed.
    WorkspaceChanged {
        /// Workspace ID.
        workspace_id: i32,
    },
    /// Unknown event (for forward compatibility).
    Unknown {
        /// Event name.
        name: String,
        /// Event data.
        data: String,
    },
}

impl HyprlandEvent {
    /// Parse an event from Hyprland IPC event stream.
    ///
    /// Events are in the format: `EVENTNAME>>DATA`
    #[must_use]
    pub fn parse(line: &str) -> Option<Self> {
        let (event_name, data) = line.split_once(">>")?;

        match event_name {
            "openwindow" => {
                // Format: ADDRESS,WORKSPACE,CLASS,TITLE
                let parts: Vec<&str> = data.splitn(4, ',').collect();
                if parts.len() >= 4 {
                    Some(Self::WindowOpened {
                        address: parts[0].to_string(),
                        workspace_id: parts[1].parse().ok()?,
                        class: parts[2].to_string(),
                        title: parts[3].to_string(),
                    })
                } else {
                    None
                }
            }
            "closewindow" => {
                // Format: ADDRESS
                Some(Self::WindowClosed {
                    address: data.to_string(),
                })
            }
            "activewindow" => {
                // Format: CLASS,TITLE or empty for no focus
                if data.is_empty() {
                    Some(Self::WindowFocused {
                        address: String::new(),
                    })
                } else {
                    // We get class and title, but not address
                    // This is a limitation of Hyprland's event format
                    // We'll need to track windows separately to map back
                    Some(Self::WindowFocused {
                        address: data.to_string(),
                    })
                }
            }
            "windowtitle" => {
                // Format: ADDRESS,TITLE (not documented but inferred)
                if let Some((address, title)) = data.split_once(',') {
                    Some(Self::WindowTitleChanged {
                        address: address.to_string(),
                        title: title.to_string(),
                    })
                } else {
                    None
                }
            }
            "workspace" => {
                // Format: WORKSPACEID
                Some(Self::WorkspaceChanged {
                    workspace_id: data.parse().ok()?,
                })
            }
            _ => Some(Self::Unknown {
                name: event_name.to_string(),
                data: data.to_string(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_window_display_name() {
        let window = Window::new(
            "0x123".to_string(),
            "firefox".to_string(),
            "Mozilla Firefox".to_string(),
            1,
            false,
        );
        assert_eq!(window.display_name(), "firefox");

        let window_no_class = Window::new(
            "0x456".to_string(),
            String::new(),
            "Some Title".to_string(),
            1,
            false,
        );
        assert_eq!(window_no_class.display_name(), "Some Title");
    }

    #[test]
    fn test_parse_window_opened() {
        let event = HyprlandEvent::parse("openwindow>>0x123,1,firefox,Mozilla Firefox");
        assert_eq!(
            event,
            Some(HyprlandEvent::WindowOpened {
                address: "0x123".to_string(),
                workspace_id: 1,
                class: "firefox".to_string(),
                title: "Mozilla Firefox".to_string(),
            })
        );
    }

    #[test]
    fn test_parse_window_closed() {
        let event = HyprlandEvent::parse("closewindow>>0x123");
        assert_eq!(
            event,
            Some(HyprlandEvent::WindowClosed {
                address: "0x123".to_string(),
            })
        );
    }

    #[test]
    fn test_parse_window_focused() {
        let event = HyprlandEvent::parse("activewindow>>firefox,Mozilla Firefox");
        assert_eq!(
            event,
            Some(HyprlandEvent::WindowFocused {
                address: "firefox,Mozilla Firefox".to_string(),
            })
        );

        // No focus
        let event = HyprlandEvent::parse("activewindow>>");
        assert_eq!(
            event,
            Some(HyprlandEvent::WindowFocused {
                address: String::new(),
            })
        );
    }

    #[test]
    fn test_parse_workspace_changed() {
        let event = HyprlandEvent::parse("workspace>>5");
        assert_eq!(
            event,
            Some(HyprlandEvent::WorkspaceChanged { workspace_id: 5 })
        );
    }

    #[test]
    fn test_parse_unknown_event() {
        let event = HyprlandEvent::parse("somenewevent>>data");
        assert_eq!(
            event,
            Some(HyprlandEvent::Unknown {
                name: "somenewevent".to_string(),
                data: "data".to_string(),
            })
        );
    }

    #[test]
    fn test_parse_invalid() {
        assert_eq!(HyprlandEvent::parse("noseperator"), None);
        assert_eq!(HyprlandEvent::parse("openwindow>>invaliddata"), None);
    }
}
