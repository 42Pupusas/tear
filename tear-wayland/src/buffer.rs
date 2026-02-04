//! SHM buffer management for Wayland surfaces.
//!
//! This module handles shared memory buffers for drawing to Wayland surfaces.
//! Uses `wl_shm` protocol for buffer allocation and pixel manipulation.

use std::os::fd::{AsFd, FromRawFd};
use thiserror::Error;
use wayland_client::protocol::{wl_buffer, wl_buffer::WlBuffer, wl_shm, wl_shm_pool};
use wayland_client::QueueHandle;

/// Errors that can occur during buffer operations.
#[derive(Debug, Error)]
pub enum BufferError {
    #[error("Failed to create shared memory file: {0}")]
    ShmCreate(#[from] std::io::Error),

    #[error("Failed to set file size: {0}")]
    SetSize(String),

    #[error("Failed to map memory: {0}")]
    Mmap(String),

    #[error("Invalid buffer dimensions: {width}x{height}")]
    InvalidDimensions { width: u32, height: u32 },
}

/// A shared memory buffer for drawing pixels.
///
/// This buffer uses `wl_shm` to share memory between the client and compositor.
/// Pixels are in ARGB8888 format (4 bytes per pixel).
pub struct ShmBuffer {
    width: u32,
    height: u32,
    stride: u32,
    mmap: memmap2::MmapMut,
    _pool: wl_shm_pool::WlShmPool,
    buffer: WlBuffer,
}

impl ShmBuffer {
    /// Create a new SHM buffer with the given dimensions.
    ///
    /// # Errors
    ///
    /// Returns an error if the buffer cannot be allocated or mapped.
    pub fn new<D>(
        shm: &wl_shm::WlShm,
        width: u32,
        height: u32,
        qh: &QueueHandle<D>,
    ) -> Result<Self, BufferError>
    where
        D: wayland_client::Dispatch<wl_shm_pool::WlShmPool, ()>
            + wayland_client::Dispatch<wl_buffer::WlBuffer, ()>
            + 'static,
    {
        if width == 0 || height == 0 {
            return Err(BufferError::InvalidDimensions { width, height });
        }

        let stride = width * 4; // 4 bytes per pixel (ARGB8888)
        let size = (stride * height) as usize;

        // Create anonymous shared memory file
        let fd = create_shm_fd()?;

        // Set the file size
        rustix::io::retry_on_intr(|| {
            rustix::fs::ftruncate(&fd, size as u64)
        })
        .map_err(|e| BufferError::SetSize(e.to_string()))?;

        // Memory map the file
        let mmap = unsafe {
            memmap2::MmapMut::map_mut(&fd)
                .map_err(|e| BufferError::Mmap(e.to_string()))?
        };

        // Create wl_shm_pool
        #[allow(clippy::cast_possible_wrap)]
        #[allow(clippy::cast_possible_truncation)]
        let pool = shm.create_pool(fd.as_fd(), size as i32, qh, ());

        // Create wl_buffer from pool
        #[allow(clippy::cast_possible_wrap)]
        let buffer = pool.create_buffer(
            0,                                    // offset
            width as i32,
            height as i32,
            stride as i32,
            wl_shm::Format::Argb8888,
            qh,
            (),
        );

        Ok(Self {
            width,
            height,
            stride,
            mmap,
            _pool: pool,
            buffer,
        })
    }

    /// Get the width of the buffer in pixels.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Get the height of the buffer in pixels.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Get the stride (bytes per row) of the buffer.
    #[must_use]
    pub const fn stride(&self) -> u32 {
        self.stride
    }

    /// Get a mutable slice of the pixel data.
    ///
    /// Pixels are in ARGB8888 format (4 bytes per pixel).
    /// The slice is organized as rows of pixels, with stride bytes per row.
    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.mmap
    }

    /// Get the underlying `WlBuffer`.
    #[must_use]
    pub const fn wl_buffer(&self) -> &WlBuffer {
        &self.buffer
    }

    /// Clear the buffer to a solid color.
    ///
    /// Color is in ARGB8888 format (0xAARRGGBB).
    pub fn clear(&mut self, color: u32) {
        let bytes = color.to_ne_bytes();
        for chunk in self.mmap.chunks_exact_mut(4) {
            chunk.copy_from_slice(&bytes);
        }
    }

    /// Set a pixel at the given coordinates.
    ///
    /// Color is in ARGB8888 format (0xAARRGGBB).
    /// Returns `None` if coordinates are out of bounds.
    pub fn set_pixel(&mut self, x: u32, y: u32, color: u32) -> Option<()> {
        if x >= self.width || y >= self.height {
            return None;
        }

        let offset = (y * self.stride + x * 4) as usize;
        let bytes = color.to_ne_bytes();
        self.mmap[offset..offset + 4].copy_from_slice(&bytes);
        Some(())
    }

    /// Fill a rectangle with a solid color.
    ///
    /// Color is in ARGB8888 format (0xAARRGGBB).
    pub fn fill_rect(&mut self, x: u32, y: u32, width: u32, height: u32, color: u32) {
        let bytes = color.to_ne_bytes();

        let x_end = (x + width).min(self.width);
        let y_end = (y + height).min(self.height);

        for row in y..y_end {
            let offset = (row * self.stride + x * 4) as usize;
            let row_width = ((x_end - x) * 4) as usize;

            for chunk in self.mmap[offset..offset + row_width].chunks_exact_mut(4) {
                chunk.copy_from_slice(&bytes);
            }
        }
    }
}

/// Create an anonymous shared memory file descriptor.
fn create_shm_fd() -> Result<rustix::fd::OwnedFd, std::io::Error> {
    use rustix::fs::{MemfdFlags, SealFlags};

    // Try memfd_create first (modern Linux)
    rustix::fs::memfd_create("wl_shm", MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING)
        .inspect(|fd| {
            // Seal the memfd to prevent further modifications
            let _ = rustix::fs::fcntl_add_seals(fd, SealFlags::SHRINK | SealFlags::SEAL);
        })
        .or_else(|_| create_tmp_file())
}

/// Create a temporary file as fallback for older systems.
fn create_tmp_file() -> Result<rustix::fd::OwnedFd, std::io::Error> {
    use std::env;

    let runtime_dir = env::var("XDG_RUNTIME_DIR")
        .unwrap_or_else(|_| "/tmp".to_string());

    let mut path = std::path::PathBuf::from(runtime_dir);
    path.push("wl_shm-XXXXXX");

    // Create temporary file
    let template = std::ffi::CString::new(path.to_str().unwrap())?;
    let fd = unsafe {
        // mkstemp requires a mutable pointer but CString::as_ptr returns const
        #[allow(clippy::as_ptr_cast_mut)]
        let fd = libc::mkstemp(template.as_ptr().cast_mut());
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // Unlink immediately so file is deleted when closed
        libc::unlink(template.as_ptr());
        rustix::fd::OwnedFd::from_raw_fd(fd)
    };

    Ok(fd)
}

/// Parse a hex color string (e.g., "#1e1e2eff") to ARGB8888.
///
/// # Errors
///
/// Returns an error if the color string is invalid.
pub fn parse_hex_color(hex: &str) -> Result<u32, String> {
    let hex = hex.trim_start_matches('#');

    if hex.len() != 8 {
        return Err(format!("Invalid color format: expected 8 hex digits, got {}", hex.len()));
    }

    u32::from_str_radix(hex, 16)
        .map_err(|e| format!("Failed to parse hex color: {e}"))
        .map(|rgba| {
            // Convert RRGGBBAA to AARRGGBB
            let r = (rgba >> 24) & 0xFF;
            let g = (rgba >> 16) & 0xFF;
            let b = (rgba >> 8) & 0xFF;
            let a = rgba & 0xFF;
            (a << 24) | (r << 16) | (g << 8) | b
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_hex_color() {
        // #1e1e2eff = RGBA(30, 30, 46, 255)
        // Should convert to ARGB: 0xFF1E1E2E
        let color = parse_hex_color("#1e1e2eff").unwrap();
        assert_eq!(color, 0xFF1E1E2E);

        // #00000000 = transparent black
        let color = parse_hex_color("#00000000").unwrap();
        assert_eq!(color, 0x00000000);

        // #FFFFFFFF = opaque white
        let color = parse_hex_color("#FFFFFFFF").unwrap();
        assert_eq!(color, 0xFFFFFFFF);
    }

    #[test]
    fn test_parse_hex_color_invalid() {
        assert!(parse_hex_color("#123").is_err());
        assert!(parse_hex_color("#12345678Z").is_err());
        assert!(parse_hex_color("12345678").is_ok()); // Missing # is ok
    }
}
