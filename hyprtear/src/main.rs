//! Hyprtear - A Wayland dock for Hyprland
//!
//! Main entry point for the dock application.

use std::process;
use tear_config::Config;

mod app;

use app::DockApp;

fn main() {
    // Load configuration
    let config = load_config();

    println!("Starting hyprtear dock...");
    println!("Position: {:?}", config.dock.position);
    println!("Height: {}px", config.dock.height);
    println!("Background: {}", config.dock.style.background);

    // Run the dock application
    if let Err(e) = run_dock(config) {
        eprintln!("Error running dock: {e}");
        process::exit(1);
    }
}

/// Run the dock application.
fn run_dock(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    DockApp::run(config)
}

/// Load configuration from default location or use defaults.
fn load_config() -> Config {
    // Try to load from ~/.config/hyprtear/config.toml
    let config_path = dirs::config_dir().map(|mut p| {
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
