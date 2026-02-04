//! Niri IPC interface.

use crate::types::{NiriEvent, Window};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use thiserror::Error;

/// Errors that can occur during IPC operations.
#[derive(Debug, Error)]
pub enum IpcError {
    /// Failed to execute niri msg command.
    #[error("Failed to execute niri msg: {0}")]
    CommandFailed(#[from] std::io::Error),

    /// Failed to parse JSON response.
    #[error("Failed to parse JSON: {0}")]
    ParseError(#[from] serde_json::Error),

    /// Niri is not running.
    #[error("Niri is not running or niri msg command not found")]
    NiriNotFound,
}

/// Get all currently open windows.
///
/// # Errors
///
/// Returns an error if the command fails or JSON parsing fails.
pub fn get_windows() -> Result<Vec<Window>, IpcError> {
    let output = Command::new("niri")
        .args(["msg", "-j", "windows"])
        .output()?;

    if !output.status.success() {
        return Err(IpcError::NiriNotFound);
    }

    let windows: Vec<Window> = serde_json::from_slice(&output.stdout)?;
    Ok(windows)
}

/// Get the currently focused window.
///
/// # Errors
///
/// Returns an error if the command fails or JSON parsing fails.
pub fn get_focused_window() -> Result<Option<Window>, IpcError> {
    let output = Command::new("niri")
        .args(["msg", "-j", "focused-window"])
        .output()?;

    if !output.status.success() {
        return Ok(None);
    }

    // Niri returns empty output if no window is focused
    if output.stdout.is_empty() {
        return Ok(None);
    }

    let window: Window = serde_json::from_slice(&output.stdout)?;
    Ok(Some(window))
}

/// Event stream that continuously receives events from Niri.
pub struct EventStream {
    reader: BufReader<std::process::ChildStdout>,
}

impl EventStream {
    /// Connect to Niri's event stream.
    ///
    /// # Errors
    ///
    /// Returns an error if starting the event stream fails.
    pub fn connect() -> Result<Self, IpcError> {
        let mut child = Command::new("niri")
            .args(["msg", "-j", "event-stream"])
            .stdout(Stdio::piped())
            .spawn()?;

        let stdout = child.stdout.take().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::Other, "Failed to capture stdout")
        })?;

        Ok(Self {
            reader: BufReader::new(stdout),
        })
    }

    /// Read the next event from the stream.
    ///
    /// Returns `None` if the stream is closed.
    ///
    /// # Errors
    ///
    /// Returns an error if reading from the stream fails.
    pub fn next_event(&mut self) -> Result<Option<NiriEvent>, IpcError> {
        let mut line = String::new();
        let bytes_read = self.reader.read_line(&mut line)?;

        if bytes_read == 0 {
            return Ok(None);
        }

        // Skip the "Started reading events." message
        if line.trim() == "Started reading events." {
            return self.next_event();
        }

        // Try to parse as JSON event
        match serde_json::from_str(line.trim()) {
            Ok(event) => Ok(Some(event)),
            Err(_) => {
                // Skip unparseable events
                self.next_event()
            }
        }
    }

    /// Get an iterator over events.
    pub fn events(&mut self) -> EventIterator<'_> {
        EventIterator { stream: self }
    }
}

/// Iterator over Niri events.
pub struct EventIterator<'a> {
    stream: &'a mut EventStream,
}

impl Iterator for EventIterator<'_> {
    type Item = Result<NiriEvent, IpcError>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.stream.next_event() {
            Ok(Some(event)) => Some(Ok(event)),
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_windows() {
        // This test will only pass if niri is running
        if let Ok(windows) = get_windows() {
            println!("Found {} windows", windows.len());
            for window in windows {
                println!("  - {} ({})", window.display_name(), window.id);
            }
        }
    }
}
