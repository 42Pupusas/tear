//! Hyprtear - A Wayland dock for Hyprland
//!
//! Main entry point for the dock application.

use tear_config::Config;

fn main() {
    // Load configuration
    let config = load_config();

    // Print startup message
    println!("Starting hyprtear dock...");
    println!("Position: {:?}", config.dock.position);
    println!("Height: {}px", config.dock.height);
    println!("Auto-hide: {}", config.dock.auto_hide);

    // TODO: Initialize Wayland connection
    // TODO: Create layer shell surface
    // TODO: Set up event loop
    // TODO: Connect to Hyprland IPC

    println!("Dock initialized successfully!");
}

/// Load configuration from default location or use defaults.
fn load_config() -> Config {
    // Try to load from ~/.config/hyprtear/config.toml
    let config_path = dirs::config_dir()
        .map(|mut p| {
            p.push("hyprtear");
            p.push("config.toml");
            p
        });

    if let Some(path) = config_path {
        if path.exists() {
            match Config::from_file(&path) {
                Ok(config) => {
                    println!("Loaded config from: {}", path.display());
                    return config;
                }
                Err(e) => {
                    eprintln!("Failed to load config from {}: {}", path.display(), e);
                    eprintln!("Using default configuration.");
                }
            }
        }
    }

    // Use default config
    println!("Using default configuration.");
    Config::default()
}
