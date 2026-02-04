//! Hyprland IPC connection and event handling.
//!
//! This module provides functionality to connect to Hyprland's IPC socket
//! and listen for events.

use crate::types::HyprlandEvent;
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use thiserror::Error;

/// Errors that can occur during IPC operations.
#[derive(Debug, Error)]
pub enum IpcError {
    #[error("Failed to get Hyprland instance signature from environment")]
    NoInstanceSignature,

    #[error("Failed to get XDG_RUNTIME_DIR from environment")]
    NoRuntimeDir,

    #[error("Failed to connect to Hyprland IPC socket: {0}")]
    ConnectionFailed(#[from] std::io::Error),

    #[error("Hyprland IPC socket not found at: {0}")]
    SocketNotFound(PathBuf),
}

/// Connection to Hyprland's event socket.
///
/// This listens to the event stream from Hyprland's IPC.
pub struct EventStream {
    reader: BufReader<UnixStream>,
}

impl EventStream {
    /// Connect to Hyprland's event socket.
    ///
    /// # Errors
    ///
    /// Returns an error if the connection fails or environment variables are missing.
    pub fn connect() -> Result<Self, IpcError> {
        let socket_path = get_event_socket_path()?;

        if !socket_path.exists() {
            return Err(IpcError::SocketNotFound(socket_path));
        }

        let stream = UnixStream::connect(&socket_path)?;
        let reader = BufReader::new(stream);

        Ok(Self { reader })
    }

    /// Read the next event from the stream.
    ///
    /// This is a blocking operation. Returns `None` if the stream is closed.
    ///
    /// # Errors
    ///
    /// Returns an error if reading from the socket fails.
    pub fn next_event(&mut self) -> Result<Option<HyprlandEvent>, std::io::Error> {
        let mut line = String::new();
        let bytes_read = self.reader.read_line(&mut line)?;

        if bytes_read == 0 {
            // Stream closed
            return Ok(None);
        }

        // Parse the event
        Ok(HyprlandEvent::parse(line.trim()))
    }

    /// Get an iterator over events.
    ///
    /// This returns an iterator that yields events until the stream is closed
    /// or an error occurs.
    #[allow(clippy::missing_const_for_fn)] // False positive - returns mutable reference
    pub fn events(&mut self) -> EventIterator<'_> {
        EventIterator { stream: self }
    }
}

/// Iterator over Hyprland events.
pub struct EventIterator<'a> {
    stream: &'a mut EventStream,
}

impl Iterator for EventIterator<'_> {
    type Item = Result<HyprlandEvent, std::io::Error>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.stream.next_event() {
            Ok(Some(event)) => Some(Ok(event)),
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}

/// Get the path to Hyprland's event socket.
fn get_event_socket_path() -> Result<PathBuf, IpcError> {
    let runtime_dir = std::env::var("XDG_RUNTIME_DIR")
        .map_err(|_| IpcError::NoRuntimeDir)?;

    let instance_sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE")
        .map_err(|_| IpcError::NoInstanceSignature)?;

    let mut path = PathBuf::from(runtime_dir);
    path.push("hypr");
    path.push(instance_sig);
    path.push(".socket2.sock");

    Ok(path)
}

/// Get the path to Hyprland's command socket (for queries).
#[allow(dead_code)] // Reserved for future use
fn get_command_socket_path() -> Result<PathBuf, IpcError> {
    let runtime_dir = std::env::var("XDG_RUNTIME_DIR")
        .map_err(|_| IpcError::NoRuntimeDir)?;

    let instance_sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE")
        .map_err(|_| IpcError::NoInstanceSignature)?;

    let mut path = PathBuf::from(runtime_dir);
    path.push("hypr");
    path.push(instance_sig);
    path.push(".socket.sock");

    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_event_socket_path() {
        // Set test environment variables
        std::env::set_var("XDG_RUNTIME_DIR", "/run/user/1000");
        std::env::set_var("HYPRLAND_INSTANCE_SIGNATURE", "test123");

        let path = get_event_socket_path().unwrap();
        assert_eq!(
            path,
            PathBuf::from("/run/user/1000/hypr/test123/.socket2.sock")
        );
    }

    #[test]
    fn test_command_socket_path() {
        std::env::set_var("XDG_RUNTIME_DIR", "/run/user/1000");
        std::env::set_var("HYPRLAND_INSTANCE_SIGNATURE", "test123");

        let path = get_command_socket_path().unwrap();
        assert_eq!(
            path,
            PathBuf::from("/run/user/1000/hypr/test123/.socket.sock")
        );
    }

    #[test]
    fn test_missing_env_vars() {
        // Remove environment variables for test
        std::env::remove_var("HYPRLAND_INSTANCE_SIGNATURE");
        let result = get_event_socket_path();
        assert!(matches!(result, Err(IpcError::NoInstanceSignature)));

        // Restore and remove different var
        std::env::set_var("HYPRLAND_INSTANCE_SIGNATURE", "test");
        std::env::remove_var("XDG_RUNTIME_DIR");
        let result = get_event_socket_path();
        assert!(matches!(result, Err(IpcError::NoRuntimeDir)));
    }
}
