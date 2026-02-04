//! Icon loading and caching for the dock.

use freedesktop_icons::lookup;
use image::imageops::FilterType;
use log::warn;
use lru::LruCache;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thiserror::Error;

/// Errors that can occur during icon loading.
#[derive(Debug, Error)]
pub enum IconError {
    #[error("Icon not found: {0}")]
    NotFound(String),

    #[error("Failed to load image: {0}")]
    Image(#[from] image::ImageError),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Icon cache with LRU eviction strategy.
pub struct IconCache {
    cache: LruCache<String, Arc<Vec<u8>>>,
    failed_icons: std::collections::HashSet<String>, // Track failed lookups to avoid spam
    icon_size: u32,
    theme: String,
}

impl IconCache {
    /// Create a new icon cache.
    ///
    /// # Arguments
    /// * `icon_size` - Target size for icons in pixels (icons are square)
    /// * `theme` - Icon theme name (e.g., "hicolor", "Adwaita")
    /// * `capacity` - Maximum number of icons to cache
    #[must_use]
    pub fn new(icon_size: u32, theme: &str, capacity: usize) -> Self {
        let capacity = NonZeroUsize::new(capacity).unwrap_or(NonZeroUsize::new(50).unwrap());
        Self {
            cache: LruCache::new(capacity),
            failed_icons: std::collections::HashSet::new(),
            icon_size,
            theme: theme.to_string(),
        }
    }

    /// Load an icon by name, returning RGBA pixel data.
    ///
    /// Returns `None` if the icon cannot be found or loaded.
    /// The returned data is an Arc<Vec<u8>> with length `icon_size` * `icon_size` * 4 (RGBA).
    pub fn load_icon(&mut self, name: &str) -> Option<Arc<Vec<u8>>> {
        // Check cache first
        if let Some(cached) = self.cache.get(name) {
            return Some(Arc::clone(cached));
        }

        // Check if we've already failed to load this icon
        if self.failed_icons.contains(name) {
            return None;
        }

        // Try to find and load the icon
        match self.find_and_load_icon(name) {
            Ok(data) => {
                // Cache the result wrapped in Arc
                let arc_data = Arc::new(data);
                self.cache.put(name.to_string(), Arc::clone(&arc_data));
                Some(arc_data)
            }
            Err(e) => {
                // Log error only once per icon
                warn!("Failed to load icon '{name}': {e}");
                // Mark as failed to avoid repeated error messages
                self.failed_icons.insert(name.to_string());
                None
            }
        }
    }

    /// Find and load an icon, trying multiple strategies.
    fn find_and_load_icon(&self, name: &str) -> Result<Vec<u8>, IconError> {
        // If it's an absolute path, try loading directly
        if name.starts_with('/') {
            let path = Path::new(name);
            if path.exists() {
                return self.decode_and_scale(path);
            }
        }

        // Try exact name first
        if let Some(path) = self.find_icon_path(name) {
            return self.decode_and_scale(&path);
        }

        // Try with lowercase
        let name_lower = name.to_lowercase();
        if name_lower != name {
            if let Some(path) = self.find_icon_path(&name_lower) {
                return self.decode_and_scale(&path);
            }
        }

        // Try extracting just the base name (remove domain for app IDs)
        // e.g., "org.gnome.Nautilus" → "nautilus"
        if name.contains('.') {
            if let Some(base_name) = name.split('.').next_back() {
                let base_lower = base_name.to_lowercase();
                if let Some(path) = self.find_icon_path(&base_lower) {
                    return self.decode_and_scale(&path);
                }
            }
        }

        Err(IconError::NotFound(name.to_string()))
    }

    /// Find the path to an icon using freedesktop icon theme spec.
    #[allow(clippy::cast_possible_truncation)] // Icon sizes are always small (< 512)
    fn find_icon_path(&self, name: &str) -> Option<PathBuf> {
        // Try multiple sizes around our target size
        let sizes = [self.icon_size, 48, 64, 32, 128, 256, 16];

        for size in &sizes {
            if let Some(path) = lookup(name)
                .with_size(*size as u16)
                .with_theme(&self.theme)
                .find()
            {
                return Some(path);
            }
        }

        // Try multiple common themes as fallback
        let fallback_themes = [
            "hicolor", "Adwaita", "gnome", "Humanity", "Cosmic", "breeze",
        ];
        for theme in &fallback_themes {
            if theme == &self.theme.as_str() {
                continue; // Already tried this theme
            }
            for size in &sizes {
                if let Some(path) = lookup(name)
                    .with_size(*size as u16)
                    .with_theme(theme)
                    .find()
                {
                    return Some(path);
                }
            }
        }

        // Try flatpak icon directories
        if let Some(home) = std::env::var_os("HOME") {
            let flatpak_dirs = [
                PathBuf::from(&home).join(".local/share/flatpak/exports/share/icons"),
                PathBuf::from("/var/lib/flatpak/exports/share/icons"),
            ];

            for flatpak_dir in &flatpak_dirs {
                // Try hicolor theme in flatpak
                for size in &sizes {
                    for ext in &["png", "svg"] {
                        let paths = [
                            flatpak_dir.join(format!("hicolor/{size}x{size}/apps/{name}.{ext}")),
                            flatpak_dir.join(format!("hicolor/scalable/apps/{name}.{ext}")),
                        ];
                        for path in &paths {
                            if path.exists() {
                                return Some(path.clone());
                            }
                        }
                    }
                }
            }
        }

        // Try /usr/share/pixmaps as last resort
        let pixmaps_dir = Path::new("/usr/share/pixmaps");
        for ext in &["png", "xpm", "svg"] {
            let filename = format!("{name}.{ext}");
            let path = pixmaps_dir.join(&filename);
            if path.exists() {
                return Some(path);
            }
        }

        None
    }

    /// Decode an image file and scale it to the target icon size.
    fn decode_and_scale(&self, path: &Path) -> Result<Vec<u8>, IconError> {
        // Check if it's an SVG file
        if path.extension().and_then(|e| e.to_str()) == Some("svg") {
            return self.decode_svg(path);
        }

        // Load raster image (PNG, JPEG, etc.)
        let img = image::open(path)?;

        // Scale to target size
        let scaled = img.resize_exact(
            self.icon_size,
            self.icon_size,
            FilterType::Lanczos3, // High-quality scaling
        );

        // Convert to RGBA8
        let rgba = scaled.to_rgba8();

        // Return raw pixel data
        Ok(rgba.into_raw())
    }

    /// Decode and render an SVG file.
    #[allow(clippy::cast_precision_loss)] // Icon sizes are small, precision loss is negligible
    fn decode_svg(&self, path: &Path) -> Result<Vec<u8>, IconError> {
        use resvg::usvg;

        // Read SVG file
        let svg_data = std::fs::read(path)?;

        // Parse SVG with empty font database (icons don't need text rendering)
        // This prevents loading system fonts and saves ~4-5MB of memory
        let fontdb = resvg::usvg::fontdb::Database::new();
        let opts = usvg::Options {
            fontdb: std::sync::Arc::new(fontdb),
            ..Default::default()
        };

        let tree = usvg::Tree::from_data(&svg_data, &opts).map_err(|e| {
            IconError::Image(image::ImageError::Decoding(
                image::error::DecodingError::new(
                    image::error::ImageFormatHint::Unknown,
                    format!("SVG parse error: {e}"),
                ),
            ))
        })?;

        // Create pixmap for rendering at target size
        let size = self.icon_size;
        let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size).ok_or_else(|| {
            IconError::Image(image::ImageError::Limits(
                image::error::LimitError::from_kind(image::error::LimitErrorKind::DimensionError),
            ))
        })?;

        // Calculate transform to fit SVG to target size
        let tree_size = tree.size();
        let scale_x = size as f32 / tree_size.width();
        let scale_y = size as f32 / tree_size.height();
        let scale = scale_x.min(scale_y);

        let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);

        // Render SVG to pixmap
        resvg::render(&tree, transform, &mut pixmap.as_mut());

        // Convert from RGBA (resvg format) to our expected format
        Ok(pixmap.take())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_icon_cache_creation() {
        let cache = IconCache::new(48, "hicolor", 10);
        assert_eq!(cache.icon_size, 48);
        assert_eq!(cache.theme, "hicolor");
    }

    #[test]
    fn test_icon_not_found() {
        let mut cache = IconCache::new(48, "hicolor", 10);
        let result = cache.load_icon("nonexistent_icon_12345_xyz");
        assert!(result.is_none());
    }
}
