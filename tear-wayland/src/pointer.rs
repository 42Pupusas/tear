//! Pointer event handling for Wayland.
//!
//! This module provides types and utilities for handling mouse/pointer events
//! including enter/leave, motion, and button press/release.

/// Pointer event types that can occur on a surface.
#[derive(Debug, Clone, PartialEq)]
pub enum PointerEvent {
    /// Pointer entered the surface.
    Enter {
        /// Surface-local X coordinate.
        surface_x: f64,
        /// Surface-local Y coordinate.
        surface_y: f64,
    },
    /// Pointer left the surface.
    Leave,
    /// Pointer moved within the surface.
    Motion {
        /// Surface-local X coordinate.
        surface_x: f64,
        /// Surface-local Y coordinate.
        surface_y: f64,
    },
    /// Mouse button was pressed.
    ButtonPress {
        /// Button code (`BTN_LEFT` = 0x110, `BTN_RIGHT` = 0x111, `BTN_MIDDLE` = 0x112).
        button: u32,
        /// Surface-local X coordinate at time of press.
        surface_x: f64,
        /// Surface-local Y coordinate at time of press.
        surface_y: f64,
    },
    /// Mouse button was released.
    ButtonRelease {
        /// Button code (`BTN_LEFT` = 0x110, `BTN_RIGHT` = 0x111, `BTN_MIDDLE` = 0x112).
        button: u32,
        /// Surface-local X coordinate at time of release.
        surface_x: f64,
        /// Surface-local Y coordinate at time of release.
        surface_y: f64,
    },
}

/// Mouse button codes (Linux input event codes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum MouseButton {
    /// Left mouse button.
    Left = 0x110,
    /// Right mouse button.
    Right = 0x111,
    /// Middle mouse button (scroll wheel click).
    Middle = 0x112,
}

impl MouseButton {
    /// Try to convert a button code to a `MouseButton`.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            0x110 => Some(Self::Left),
            0x111 => Some(Self::Right),
            0x112 => Some(Self::Middle),
            _ => None,
        }
    }

    /// Get the button code as a u32.
    #[must_use]
    pub const fn code(self) -> u32 {
        self as u32
    }
}

impl PointerEvent {
    /// Get the surface-local coordinates if this event has them.
    #[must_use]
    pub const fn position(&self) -> Option<(f64, f64)> {
        match *self {
            Self::Enter {
                surface_x,
                surface_y,
            }
            | Self::Motion {
                surface_x,
                surface_y,
            }
            | Self::ButtonPress {
                surface_x,
                surface_y,
                ..
            }
            | Self::ButtonRelease {
                surface_x,
                surface_y,
                ..
            } => Some((surface_x, surface_y)),
            Self::Leave => None,
        }
    }

    /// Check if this is a button press event.
    #[must_use]
    pub const fn is_button_press(&self) -> bool {
        matches!(self, Self::ButtonPress { .. })
    }

    /// Check if this is a button release event.
    #[must_use]
    pub const fn is_button_release(&self) -> bool {
        matches!(self, Self::ButtonRelease { .. })
    }

    /// Check if this is a motion event.
    #[must_use]
    pub const fn is_motion(&self) -> bool {
        matches!(self, Self::Motion { .. })
    }

    /// Check if this is an enter event.
    #[must_use]
    pub const fn is_enter(&self) -> bool {
        matches!(self, Self::Enter { .. })
    }

    /// Check if this is a leave event.
    #[must_use]
    pub const fn is_leave(&self) -> bool {
        matches!(self, Self::Leave)
    }

    /// Get the button code if this is a button event.
    #[must_use]
    pub const fn button(&self) -> Option<u32> {
        match *self {
            Self::ButtonPress { button, .. } | Self::ButtonRelease { button, .. } => Some(button),
            _ => None,
        }
    }

    /// Check if this is a left-click press.
    #[must_use]
    pub const fn is_left_click(&self) -> bool {
        matches!(self, Self::ButtonPress { button: 0x110, .. })
    }
}

/// State tracker for pointer events within a surface.
///
/// This helps manage the current pointer position and button states.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Default)]
pub struct PointerState {
    /// Whether the pointer is currently inside the surface.
    pub inside: bool,
    /// Current surface-local X coordinate (if inside).
    pub x: f64,
    /// Current surface-local Y coordinate (if inside).
    pub y: f64,
    /// Whether left button is currently pressed.
    pub left_pressed: bool,
    /// Whether right button is currently pressed.
    pub right_pressed: bool,
    /// Whether middle button is currently pressed.
    pub middle_pressed: bool,
}

impl PointerState {
    /// Create a new pointer state.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            inside: false,
            x: 0.0,
            y: 0.0,
            left_pressed: false,
            right_pressed: false,
            middle_pressed: false,
        }
    }

    /// Update state based on a pointer event.
    #[allow(clippy::missing_const_for_fn)] // False positive - mutable self prevents const
    pub fn update(&mut self, event: &PointerEvent) {
        match *event {
            PointerEvent::Enter {
                surface_x,
                surface_y,
            } => {
                self.inside = true;
                self.x = surface_x;
                self.y = surface_y;
            }
            PointerEvent::Leave => {
                self.inside = false;
                // Reset button states on leave
                self.left_pressed = false;
                self.right_pressed = false;
                self.middle_pressed = false;
            }
            PointerEvent::Motion {
                surface_x,
                surface_y,
            } => {
                self.x = surface_x;
                self.y = surface_y;
            }
            PointerEvent::ButtonPress {
                button,
                surface_x,
                surface_y,
            } => {
                self.x = surface_x;
                self.y = surface_y;
                match MouseButton::from_code(button) {
                    Some(MouseButton::Left) => self.left_pressed = true,
                    Some(MouseButton::Right) => self.right_pressed = true,
                    Some(MouseButton::Middle) => self.middle_pressed = true,
                    None => {}
                }
            }
            PointerEvent::ButtonRelease {
                button,
                surface_x,
                surface_y,
            } => {
                self.x = surface_x;
                self.y = surface_y;
                match MouseButton::from_code(button) {
                    Some(MouseButton::Left) => self.left_pressed = false,
                    Some(MouseButton::Right) => self.right_pressed = false,
                    Some(MouseButton::Middle) => self.middle_pressed = false,
                    None => {}
                }
            }
        }
    }

    /// Check if any button is currently pressed.
    #[must_use]
    pub const fn any_button_pressed(&self) -> bool {
        self.left_pressed || self.right_pressed || self.middle_pressed
    }

    /// Get the current position if pointer is inside.
    #[must_use]
    pub const fn position(&self) -> Option<(f64, f64)> {
        if self.inside {
            Some((self.x, self.y))
        } else {
            None
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)] // Exact values in tests
mod tests {
    use super::*;

    #[test]
    fn test_pointer_state_enter_leave() {
        let mut state = PointerState::new();
        assert!(!state.inside);

        state.update(&PointerEvent::Enter {
            surface_x: 10.0,
            surface_y: 20.0,
        });
        assert!(state.inside);
        assert_eq!(state.x, 10.0);
        assert_eq!(state.y, 20.0);

        state.update(&PointerEvent::Leave);
        assert!(!state.inside);
    }

    #[test]
    fn test_pointer_state_motion() {
        let mut state = PointerState::new();

        state.update(&PointerEvent::Enter {
            surface_x: 0.0,
            surface_y: 0.0,
        });

        state.update(&PointerEvent::Motion {
            surface_x: 50.0,
            surface_y: 75.0,
        });

        assert_eq!(state.x, 50.0);
        assert_eq!(state.y, 75.0);
    }

    #[test]
    fn test_pointer_state_buttons() {
        let mut state = PointerState::new();

        state.update(&PointerEvent::Enter {
            surface_x: 10.0,
            surface_y: 10.0,
        });

        // Press left button
        state.update(&PointerEvent::ButtonPress {
            button: MouseButton::Left.code(),
            surface_x: 10.0,
            surface_y: 10.0,
        });
        assert!(state.left_pressed);
        assert!(!state.right_pressed);

        // Release left button
        state.update(&PointerEvent::ButtonRelease {
            button: MouseButton::Left.code(),
            surface_x: 10.0,
            surface_y: 10.0,
        });
        assert!(!state.left_pressed);
    }

    #[test]
    fn test_mouse_button_from_code() {
        assert_eq!(MouseButton::from_code(0x110), Some(MouseButton::Left));
        assert_eq!(MouseButton::from_code(0x111), Some(MouseButton::Right));
        assert_eq!(MouseButton::from_code(0x112), Some(MouseButton::Middle));
        assert_eq!(MouseButton::from_code(0x999), None);
    }

    #[test]
    fn test_pointer_event_helpers() {
        let enter = PointerEvent::Enter {
            surface_x: 10.0,
            surface_y: 20.0,
        };
        assert!(enter.is_enter());
        assert_eq!(enter.position(), Some((10.0, 20.0)));

        let leave = PointerEvent::Leave;
        assert!(leave.is_leave());
        assert_eq!(leave.position(), None);

        let click = PointerEvent::ButtonPress {
            button: 0x110,
            surface_x: 5.0,
            surface_y: 5.0,
        };
        assert!(click.is_button_press());
        assert!(click.is_left_click());
        assert_eq!(click.button(), Some(0x110));
    }
}
