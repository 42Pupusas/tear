//! Niritear - A Wayland dock for Niri
//!
//! Main entry point for the dock application.

use log::{debug, error, info};
use std::process;
use tear_config::Config;

mod app;

use app::DockApp;

fn main() {
    // Initialize logger
    // In production (release builds): only errors
    // In debug: everything
    #[cfg(debug_assertions)]
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("debug")).init();

    #[cfg(not(debug_assertions))]
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("error")).init();

    // Load configuration
    let config = load_config();

    info!("Starting niritear dock...");
    debug!("Position: {:?}", config.dock.position);
    debug!("Height: {}px", config.dock.height);
    debug!("Background: {}", config.dock.style.background);

    // Run the dock application
    if let Err(e) = run_dock(config) {
        error!("Error running dock: {e}");
        process::exit(1);
    }
}

/// Run the dock application.
fn run_dock(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    DockApp::run(config)
}

/// Load configuration from default location or use defaults.
fn load_config() -> Config {
    // Try to load from ~/.config/niritear/config.toml
    let config_path = dirs::config_dir().map(|mut p| {
        p.push("niritear");
        p.push("config.toml");
        p
    });

    if let Some(path) = config_path {
        if path.exists() {
            match Config::from_file(&path) {
                Ok(config) => {
                    info!("Loaded config from: {}", path.display());
                    return config;
                }
                Err(e) => {
                    error!("Failed to load config from {}: {}", path.display(), e);
                    info!("Using default configuration.");
                }
            }
        }
    }

    // Use default config
    info!("Using default configuration.");
    Config::default()
}
