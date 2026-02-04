# Niritear Ansible Installation

Automated installation of niritear as a systemd user service.

## Prerequisites

- Ansible installed: `sudo pacman -S ansible` (Arch) or `sudo apt install ansible` (Debian/Ubuntu)
- Rust and cargo (for building if binary doesn't exist)
- Niri compositor running

## Installation

Run the installation playbook:

```bash
ansible-playbook ansible/install.yml
```

This will:
1. Build niritear (if not already built)
2. Install binary to `~/.local/bin/niritear`
3. Create default config at `~/.config/niritear/config.toml` (if not exists)
4. Install systemd user service
5. Enable and start the service

## Service Management

Check service status:
```bash
systemctl --user status niritear
```

View logs:
```bash
journalctl --user -u niritear -f
```

Restart service:
```bash
systemctl --user restart niritear
```

Stop service:
```bash
systemctl --user stop niritear
```

Disable autostart:
```bash
systemctl --user disable niritear
```

## Uninstallation

Run the uninstall playbook:

```bash
ansible-playbook ansible/uninstall.yml
```

## Service Features

- **Auto-restart on crash**: Max 3 restarts within 10 seconds
- **Launch on login**: Starts automatically with graphical session
- **Restart delay**: 1 second between restart attempts
- **Security hardening**: Private /tmp, protected system and home directories

## Configuration

Edit your config at `~/.config/niritear/config.toml` and restart the service:

```bash
systemctl --user restart niritear
```

## Troubleshooting

If the service fails to start:

1. Check logs: `journalctl --user -u niritear -n 50`
2. Test binary directly: `~/.local/bin/niritear`
3. Verify Niri is running: `ps aux | grep niri`
4. Check WAYLAND_DISPLAY: `echo $WAYLAND_DISPLAY`
