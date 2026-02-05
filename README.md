# Niritear

A minimal, fast Wayland dock for the [Niri](https://github.com/YaLTeR/niri) compositor.

Niritear provides a sleek, auto-hiding dock with smooth animations, active window tracking, and support for pinned applications. Built with Rust and native Wayland protocols for maximum performance.

## Features

- **Auto-hide**: Dock automatically hides when not in use, with configurable delay
- **Active window tracking**: Real-time updates via Niri's event stream
- **Pinned applications**: Configure favorite apps to always show in the dock
- **Smooth animations**: Click effects and hover brightness changes
- **Wayland-native**: Built on `smithay-client-toolkit` for proper layer-shell integration
- **Icon support**: Freedesktop icon theme integration with PNG and SVG rendering
- **Highly configurable**: TOML-based configuration for colors, sizes, positions, and behavior
- **Low resource usage**: Efficient Rust implementation with minimal dependencies

## Requirements

- **Niri compositor** (version 25.11 or later)
- Rust toolchain (for building from source)
- Wayland compositor with layer-shell protocol support

## Installation

### Building from source

```bash
# Clone the repository
git clone https://github.com/yourusername/niritear.git
cd niritear

# Build in release mode
cargo build --release

# The binary will be at target/release/niritear
```

### Install with Ansible

An Ansible playbook is provided for automated installation:

```bash
# Install and configure as a systemd user service
ansible-playbook ansible/install.yml
```

This will:
- Build the project in release mode
- Install the binary to `~/.local/bin/niritear`
- Create a default config at `~/.config/niritear/config.toml`
- Set up and start a systemd user service

### Manual installation

```bash
# Build the project
cargo build --release

# Copy binary to your PATH
cp target/release/niritear ~/.local/bin/

# Create config directory
mkdir -p ~/.config/niritear

# Copy example config
cp niritear/examples/config.toml ~/.config/niritear/config.toml
```

## Configuration

Niritear looks for configuration at `~/.config/niritear/config.toml`. If no config file is found, it uses sensible defaults.

### Example configuration

```toml
[dock]
position = "bottom"        # top, bottom, left, right
layer = "bottom"          # background, bottom, top, overlay
height = 64               # pixels
auto_hide = true
hide_delay_ms = 2000      # milliseconds

[dock.style]
background = "#1e1e2eff"  # RGBA hex color
icon_size = 48
padding = 8
spacing = 4
hover_brightness = 1.2
click_flash_duration_ms = 100

[dock.pinned]
apps = [
    { name = "Firefox", command = "firefox", icon = "firefox" },
    { name = "Terminal", command = "kitty", icon = "kitty" },
    { name = "VS Code", command = "code", icon = "code" },
]
```

### Configuration options

#### `[dock]`
- `position`: Where the dock appears (`"top"`, `"bottom"`, `"left"`, `"right"`)
- `layer`: Wayland layer-shell layer (`"background"`, `"bottom"`, `"top"`, `"overlay"`)
- `height`: Dock height in pixels
- `auto_hide`: Enable auto-hide behavior
- `hide_delay_ms`: Delay before hiding in milliseconds

#### `[dock.style]`
- `background`: Background color in RGBA hex format (`#rrggbbaa`)
- `icon_size`: Icon size in pixels
- `padding`: Internal padding in pixels
- `spacing`: Space between icons in pixels
- `hover_brightness`: Brightness multiplier on hover (e.g., `1.2` = 20% brighter)
- `click_flash_duration_ms`: Duration of click animation in milliseconds

#### `[dock.pinned.apps]`
Array of pinned applications:
- `name`: Display name
- `command`: Command to execute when clicked
- `icon`: Icon name (optional, uses freedesktop icon theme)

## Usage

### Running the dock

```bash
# Run directly
niritear

# Run with custom config path (not yet supported, uses ~/.config/niritear/config.toml)
niritear

# Enable debug logging (in debug builds)
RUST_LOG=debug niritear
```

### As a systemd service

If installed via Ansible, the dock runs as a systemd user service:

```bash
# Check status
systemctl --user status niritear

# Start/stop
systemctl --user start niritear
systemctl --user stop niritear

# Enable/disable auto-start
systemctl --user enable niritear
systemctl --user disable niritear

# View logs
journalctl --user -u niritear -f
```

### Interacting with the dock

- **Show dock**: Move cursor to the dock's edge (if auto-hide is enabled)
- **Launch app**: Click on an icon
- **Active indicators**: Currently focused window is highlighted

## Development

### Project structure

```
niritear/
├── niritear/          # Main dock binary (Niri-specific)
│   ├── src/
│   │   ├── main.rs    # Entry point
│   │   ├── app.rs     # Main application logic
│   │   └── layout.rs  # Icon layout and rendering
│   └── examples/
│       └── config.toml
├── tear-config/       # Configuration parsing
│   └── src/
│       ├── lib.rs
│       └── schema.rs  # TOML schema definitions
├── tear-wayland/      # Wayland layer shell abstractions
│   └── src/
│       └── lib.rs
└── ansible/           # Installation automation
    ├── install.yml
    └── README.md
```

### Building

```bash
# Build all workspace crates
cargo build --workspace

# Build in release mode for performance
cargo build --release

# Run tests
cargo test --workspace

# Check for issues
cargo clippy --workspace
```

### Dependencies

Key dependencies:
- `niri-ipc`: Niri compositor IPC integration
- `smithay-client-toolkit`: Wayland client library
- `wayland-client`: Wayland protocol bindings
- `calloop`: Event loop
- `resvg`: SVG rendering
- `freedesktop-icons`: Icon theme support
- `image`: Image decoding

### Linting

The project uses strict clippy lints:

```bash
cargo clippy --workspace -- -D warnings
```

See `Cargo.toml` for configured lints.

## How it works

1. **Wayland integration**: Uses the layer-shell protocol to create a dock surface anchored to the screen edge
2. **Niri IPC**: Connects to Niri's event stream (`niri msg -j event-stream`) to track active windows
3. **Icon rendering**: Loads icons from freedesktop icon themes, supports both PNG and SVG formats
4. **Event handling**: Uses `calloop` for efficient event processing (Wayland events, Niri events, user input)
5. **Auto-hide**: Timer-based hide/show with smooth transitions

## Troubleshooting

### Dock doesn't appear
- Ensure Niri is running: `niri msg version`
- Check layer-shell support: Niritear requires layer-shell protocol
- View logs: `journalctl --user -u niritear -f` (if running as service)

### Icons not showing
- Verify icon theme is installed (e.g., `papirus-icon-theme`, `breeze-icons`)
- Check icon names in config match theme names
- Icons are loaded from standard XDG directories

### Configuration not loading
- Check file exists: `~/.config/niritear/config.toml`
- Validate TOML syntax
- Check logs for parsing errors

## Contributing

Contributions are welcome! Please feel free to submit issues and pull requests.

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](http://www.apache.org/licenses/LICENSE-2.0))
- MIT license ([LICENSE-MIT](http://opensource.org/licenses/MIT))

at your option.

## Acknowledgments

- [Niri](https://github.com/YaLTeR/niri) - Modern Wayland compositor
- [Smithay](https://github.com/Smithay/smithay) - Wayland compositing library
- Inspired by macOS Dock and various Linux docks (Plank, Cairo-Dock)
