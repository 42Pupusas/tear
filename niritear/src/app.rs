//! Main dock application logic.

use calloop::{timer::Timer, EventLoop, LoopHandle, RegistrationToken};
use log::{debug, error, info};
use niritear::icons::IconCache;
use niritear::layout::{
    calculate_hybrid_layout, find_icon_at_point, IconPosition, IconType, Window,
};
use niritear::DockError;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_compositor, delegate_layer, delegate_output, delegate_pointer, delegate_registry,
    delegate_seat, delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
        Capability, SeatHandler, SeatState,
    },
    shell::{
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
        WaylandSurface,
    },
    shm::{slot::SlotPool, Shm, ShmHandler},
};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tear_config::Config;
use tear_wayland::parse_hex_color;
use wayland_client::{
    globals::registry_queue_init,
    protocol::{wl_buffer, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
    Connection, QueueHandle,
};

/// Dock visibility state machine
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DockState {
    /// Dock is hidden, only trigger zone visible
    Hidden,
    /// Dock is animating to visible
    Showing,
    /// Dock is fully visible, pointer is on a surface
    Visible,
    /// Dock is visible, pointer left but hide timer is running
    WaitingToHide,
    /// Dock is animating to hidden
    Hiding,
}

/// Main dock application state.
#[allow(clippy::struct_excessive_bools)] // State flags are clearer than enum variants
pub struct DockApp {
    config: Config,
    registry_state: RegistryState,
    output_state: OutputState,
    compositor_state: CompositorState,
    shm_state: Shm,
    layer_shell: LayerShell,
    seat_state: SeatState,
    loop_handle: LoopHandle<'static, Self>,

    // Main dock surface (shown/hidden)
    layer_surface: Option<LayerSurface>,
    pool: Option<SlotPool>,

    // Trigger zone surface (always visible at edge)
    trigger_surface: Option<LayerSurface>,
    trigger_pool: Option<SlotPool>,
    trigger_configured: bool,

    width: u32,
    height: u32,
    configured: bool,
    icon_positions: Vec<IconPosition>,
    hovered_icon: Option<usize>,
    pointer_x: f64,
    pointer_y: f64,
    dock_state: DockState,
    pointer_on_trigger: bool,
    pointer_on_dock: bool,
    hide_timer: Option<RegistrationToken>,
    animation_timer: Option<RegistrationToken>,
    current_anim_height: u32,
    active_windows: Arc<Mutex<Vec<Window>>>,
    last_window_ids: Vec<String>,
    #[allow(dead_code)] // Reserved for future use
    refresh_timer: Option<RegistrationToken>,
    icon_cache: IconCache,
}

impl DockApp {
    /// Run Niri IPC listener in background thread.
    fn run_niri_ipc(windows: &Arc<Mutex<Vec<Window>>>) -> Result<(), DockError> {
        use niri_ipc::socket::Socket;
        use niri_ipc::{Event, Request, Response};

        // Connect to Niri IPC
        let mut socket = Socket::connect()
            .map_err(|e| DockError::Other(format!("Failed to connect to Niri IPC: {e}")))?;

        // Fetch initial window list
        match socket.send(Request::Windows) {
            Ok(reply) => match reply {
                Ok(Response::Windows(initial_windows)) => {
                    let mut windows_lock = windows.lock().unwrap();
                    *windows_lock = initial_windows.iter().map(Window::from_niri).collect();
                    let count = windows_lock.len();
                    drop(windows_lock);
                    info!("✓ Loaded {count} initial windows");
                }
                Ok(_) => {
                    error!("Unexpected response type from Niri when requesting windows");
                }
                Err(msg) => {
                    error!("Niri returned error getting windows: {msg}");
                }
            },
            Err(e) => {
                error!("Failed to get initial windows: {e}");
            }
        }

        // Start listening for events
        if let Err(e) = socket.send(Request::EventStream) {
            return Err(DockError::Other(format!(
                "Failed to request event stream: {e}"
            )));
        }

        let mut event_reader = socket.read_events();
        info!("✓ Connected to Niri event stream");

        loop {
            let event = match event_reader() {
                Ok(event) => event,
                Err(e) => {
                    // Log deserialization errors (e.g., unknown event types from newer Niri versions)
                    // but don't stop the event stream
                    debug!("Skipping unrecognized event: {e}");
                    continue;
                }
            };

            let mut windows_lock = windows.lock().unwrap();

            match event {
                Event::WindowsChanged {
                    windows: new_windows,
                } => {
                    *windows_lock = new_windows.iter().map(Window::from_niri).collect();
                    debug!("  Windows changed: {} total", windows_lock.len());
                }
                Event::WindowOpenedOrChanged { window } => {
                    // Update or add window
                    if let Some(existing) = windows_lock
                        .iter_mut()
                        .find(|w| w.address == window.id.to_string())
                    {
                        *existing = Window::from_niri(&window);
                        debug!(
                            "  Window updated: {}",
                            window.title.as_deref().unwrap_or("(no title)")
                        );
                    } else {
                        windows_lock.push(Window::from_niri(&window));
                        debug!(
                            "  Window opened: {}",
                            window.title.as_deref().unwrap_or("(no title)")
                        );
                    }
                }
                Event::WindowClosed { id } => {
                    let before_count = windows_lock.len();
                    windows_lock.retain(|w| w.address != id.to_string());
                    if windows_lock.len() < before_count {
                        debug!("  Window closed: {id}");
                    }
                }
                _ => {}
            }
        }
    }

    /// Create a new dock application and run it.
    #[allow(clippy::too_many_lines)] // Main initialization function
    pub fn run(config: Config) -> Result<(), DockError> {
        // Create calloop event loop
        let mut event_loop: EventLoop<Self> = EventLoop::try_new()?;
        let loop_handle = event_loop.handle();

        let conn = Connection::connect_to_env()?;
        let (globals, event_queue) = registry_queue_init(&conn)?;
        let qh = event_queue.handle();

        let registry_state = RegistryState::new(&globals);
        let output_state = OutputState::new(&globals, &qh);
        let compositor_state = CompositorState::bind(&globals, &qh)?;
        let shm_state = Shm::bind(&globals, &qh)?;
        let layer_shell = LayerShell::bind(&globals, &qh)?;
        let seat_state = SeatState::new(&globals, &qh);

        let height = config.dock.height;
        let auto_hide = config.dock.auto_hide;

        // Create icon cache
        let icon_size = config.dock.style.icon_size;
        let icon_cache = IconCache::new(icon_size, "hicolor", 20);

        // Create shared window list
        let active_windows = Arc::new(Mutex::new(Vec::new()));

        // Start Niri IPC listener
        let windows = Arc::clone(&active_windows);
        std::thread::spawn(move || {
            if let Err(e) = Self::run_niri_ipc(&windows) {
                error!("Niri IPC error: {e}");
            }
        });
        info!("✓ Niri IPC listener started");

        let mut app = Self {
            config,
            registry_state,
            output_state,
            compositor_state,
            shm_state,
            layer_shell,
            seat_state,
            loop_handle: loop_handle.clone(),
            layer_surface: None,
            pool: None,
            trigger_surface: None,
            trigger_pool: None,
            trigger_configured: false,
            width: 0,
            height,
            configured: false,
            icon_positions: Vec::new(),
            hovered_icon: None,
            pointer_x: 0.0,
            pointer_y: 0.0,
            dock_state: if auto_hide {
                DockState::Hidden
            } else {
                DockState::Visible
            },
            pointer_on_trigger: false,
            pointer_on_dock: false,
            hide_timer: None,
            animation_timer: None,
            current_anim_height: if auto_hide { 1 } else { height },
            active_windows,
            last_window_ids: Vec::new(),
            refresh_timer: None,
            icon_cache,
        };

        // Create trigger surface (thin strip at bottom edge)
        if auto_hide {
            let trigger_surf = app.compositor_state.create_surface(&qh);
            let trigger_layer = app.layer_shell.create_layer_surface(
                &qh,
                trigger_surf,
                Layer::Top, // Higher layer so it's always accessible
                Some("niritear-trigger"),
                None,
            );

            trigger_layer.set_anchor(Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
            trigger_layer.set_exclusive_zone(0); // Don't reserve space
            trigger_layer.set_keyboard_interactivity(KeyboardInteractivity::None);
            trigger_layer.set_size(0, 2); // 2px tall trigger zone
            trigger_layer.commit();

            app.trigger_surface = Some(trigger_layer);
            info!("✓ Trigger zone created (2px at bottom edge)");
        }

        // Create main dock surface
        let surface = app.compositor_state.create_surface(&qh);
        let layer_surface =
            app.layer_shell
                .create_layer_surface(&qh, surface, Layer::Top, Some("niritear"), None);

        // Configure the layer surface
        layer_surface.set_anchor(Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer_surface.set_keyboard_interactivity(KeyboardInteractivity::None);

        if auto_hide {
            // Start hidden (1px to avoid protocol error)
            layer_surface.set_exclusive_zone(0);
            layer_surface.set_size(0, 1);
            info!("✓ Dock starting hidden (auto-hide enabled)");
        } else {
            // Start visible
            layer_surface.set_exclusive_zone(i32::try_from(height).unwrap_or(64));
            layer_surface.set_size(0, height);
            info!("✓ Dock starting visible (auto-hide disabled)");
        }

        layer_surface.commit();
        app.layer_surface = Some(layer_surface);

        info!("Dock initialized, entering event loop...");

        // Hybrid event loop: dispatch Wayland events then calloop
        let mut event_queue = event_queue;
        loop {
            // Dispatch pending Wayland events (non-blocking)
            event_queue.dispatch_pending(&mut app)?;

            // Draw trigger surface if configured and not yet drawn
            if app.trigger_configured && app.trigger_pool.is_none() {
                if let Err(e) = app.draw_trigger() {
                    error!("Error drawing trigger: {e}");
                }
            }

            // Draw main dock if configured
            if app.configured {
                app.draw()?;
                app.configured = false;
            }

            // Check if window list changed and trigger redraw
            if app.is_visible() {
                let active_windows = app.active_windows.lock().unwrap();
                let current_ids: Vec<String> =
                    active_windows.iter().map(|w| w.address.clone()).collect();

                // Check if window IDs changed (not just count)
                if current_ids != app.last_window_ids {
                    debug!("  [REDRAW] Window list changed!");
                    debug!("    Old IDs: {:?}", app.last_window_ids);
                    debug!("    New IDs: {current_ids:?}");
                    app.last_window_ids = current_ids;

                    // Recalculate layout with updated windows
                    let active_windows_clone = active_windows.clone();
                    drop(active_windows); // Release lock before drawing

                    app.icon_positions = calculate_hybrid_layout(
                        &app.config,
                        app.width,
                        app.height,
                        &active_windows_clone,
                    );

                    // Trigger redraw
                    if let Err(e) = app.draw() {
                        error!("Error drawing after window change: {e}");
                    }
                }
            }

            // Flush Wayland requests to compositor
            event_queue.flush()?;

            // Dispatch calloop events with minimal timeout for responsiveness
            event_loop.dispatch(Some(Duration::from_millis(1)), &mut app)?;

            // Read new Wayland events from socket
            if let Some(guard) = event_queue.prepare_read() {
                guard.read().ok();
            }
        }
    }

    /// Get the icon name for a given icon position.
    ///
    /// For pinned apps, uses the icon field from config.
    /// For active windows, normalizes the `app_id/class` to a likely icon name.
    fn get_icon_name(&self, icon: &IconPosition) -> Option<String> {
        match icon.icon_type {
            IconType::Pinned => {
                // Get icon name from config
                self.config
                    .dock
                    .pinned
                    .apps
                    .get(icon.index)
                    .and_then(|app| app.icon.clone())
            }
            IconType::Active => {
                // For active windows, normalize the app_id to an icon name
                // e.g., "org.gnome.Nautilus" → "nautilus"
                let app_id = &icon.label;
                if app_id.is_empty() {
                    return None;
                }

                // Try extracting base name from reverse domain notation
                let icon_name = if app_id.contains('.') {
                    app_id.split('.').next_back().unwrap_or(app_id)
                } else {
                    app_id
                };

                Some(icon_name.to_lowercase())
            }
        }
    }

    /// Draw the dock.
    fn draw(&mut self) -> Result<(), DockError> {
        if self.width == 0 || self.height == 0 {
            return Ok(());
        }

        let layer_surface = self
            .layer_surface
            .as_ref()
            .ok_or_else(|| DockError::Other("No layer surface".to_string()))?;
        let surface = layer_surface.wl_surface();

        // Pre-load all icon names before borrowing pool mutably
        let icon_names: Vec<Option<String>> = self
            .icon_positions
            .iter()
            .map(|icon| self.get_icon_name(icon))
            .collect();

        // Create pool if needed
        if self.pool.is_none() {
            let pool = SlotPool::new((self.width * self.height * 4) as usize, &self.shm_state)
                .map_err(|e| DockError::ShmPoolCreate(e.to_string()))?;
            self.pool = Some(pool);
        }

        let pool = self.pool.as_mut().unwrap();

        // Convert dimensions to i32 safely
        let width_i32 = i32::try_from(self.width)?;
        let height_i32 = i32::try_from(self.height)?;
        let stride_i32 = i32::try_from(self.width * 4)?;

        // Get a buffer
        let (buffer, canvas) = pool
            .create_buffer(width_i32, height_i32, stride_i32, wl_shm::Format::Argb8888)
            .map_err(|e| DockError::ShmBufferCreate(e.to_string()))?;

        // Parse background color
        let bg_color = parse_hex_color(&self.config.dock.style.background).unwrap_or(0xFF1E_1E2E);

        // Fill with background color
        for pixel in canvas.chunks_exact_mut(4) {
            let bytes = bg_color.to_ne_bytes();
            pixel.copy_from_slice(&bytes);
        }

        // Draw placeholder icons
        let icon_positions = self.icon_positions.clone();
        let hovered = self.hovered_icon;
        let hover_brightness = self.config.dock.style.hover_brightness;

        for (idx, icon) in icon_positions.iter().enumerate() {
            let mut color = match icon.icon_type {
                IconType::Pinned => generate_icon_color(icon.index),
                IconType::Active => generate_active_window_color(icon.index),
            };

            // Determine brightness based on hover state
            let brightness = if hovered == Some(idx) {
                hover_brightness
            } else {
                1.0
            };

            // Apply hover effect to fallback color
            if hovered == Some(idx) {
                color = apply_brightness(color, hover_brightness);
            }

            // Try to load and draw icon, fall back to colored square
            let icon_drawn = if let Some(name) = &icon_names[idx] {
                if let Some(rgba_data) = self.icon_cache.load_icon(name) {
                    // Draw icon with transparent background and brightness effect
                    draw_icon(
                        canvas,
                        self.width,
                        icon.x,
                        icon.y,
                        icon.width,
                        &rgba_data,
                        0x0000_0000,
                        brightness,
                    );
                    true
                } else {
                    false
                }
            } else {
                false
            };

            // Draw colored square fallback if no icon was loaded
            if !icon_drawn {
                draw_rect(
                    canvas,
                    self.width,
                    icon.x,
                    icon.y,
                    icon.width,
                    icon.height,
                    color,
                );
            }

            // Add indicator for active windows (both active type and pinned with windows)
            if icon.has_active_window {
                debug!(
                    "Drawing active indicator for: {} (type={:?}, address={:?})",
                    icon.label, icon.icon_type, icon.window_address
                );
                // Draw a small circular dot at the bottom to indicate it's active
                let dot_radius = 3;
                let dot_center_x = icon.x + icon.width / 2;
                let dot_center_y = icon.y + icon.height - dot_radius; // At bottom edge
                draw_circle(
                    canvas,
                    self.width,
                    dot_center_x,
                    dot_center_y,
                    dot_radius,
                    0xCC_FF_FF_FF, // Semi-transparent white (80% opacity)
                );
            }
        }

        // Attach buffer to surface
        buffer
            .attach_to(surface)
            .map_err(|e| DockError::BufferActivate(e.to_string()))?;
        surface.damage_buffer(0, 0, width_i32, height_i32);
        surface.commit();

        info!("✓ Dock drawn: {}x{}", self.width, self.height);

        Ok(())
    }

    /// Draw the trigger surface (invisible 2px strip).
    fn draw_trigger(&mut self) -> Result<(), DockError> {
        let Some(trigger_surface) = &self.trigger_surface else {
            return Ok(());
        };

        let surface = trigger_surface.wl_surface();

        // Create pool if needed (very small for 2px height)
        if self.trigger_pool.is_none() {
            let pool = SlotPool::new((self.width * 2 * 4) as usize, &self.shm_state)
                .map_err(|e| DockError::ShmPoolCreate(e.to_string()))?;
            self.trigger_pool = Some(pool);
        }

        let pool = self.trigger_pool.as_mut().unwrap();

        let width_i32 = i32::try_from(self.width)?;

        // Get a buffer (2px height)
        let (buffer, canvas) = pool
            .create_buffer(
                width_i32,
                2,
                i32::try_from(self.width * 4)?,
                wl_shm::Format::Argb8888,
            )
            .map_err(|e| DockError::ShmBufferCreate(e.to_string()))?;

        // Fill with fully transparent (invisible)
        for pixel in canvas.chunks_exact_mut(4) {
            pixel.copy_from_slice(&[0, 0, 0, 0]);
        }

        // Attach buffer to surface
        buffer
            .attach_to(surface)
            .map_err(|e| DockError::BufferActivate(e.to_string()))?;
        surface.damage_buffer(0, 0, width_i32, 2);
        surface.commit();

        info!("✓ Trigger surface drawn (invisible 2px strip)");

        Ok(())
    }

    /// Handle a click on an icon.
    fn handle_icon_click(&self, icon_index: usize) {
        if let Some(icon) = self.icon_positions.get(icon_index) {
            match icon.icon_type {
                IconType::Pinned => {
                    // If this pinned app has an active window, focus it instead of launching
                    if let Some(address) = &icon.window_address {
                        debug!("Focusing window for pinned app: {}", icon.label);

                        if let Err(e) = std::process::Command::new("niri")
                            .args(["msg", "action", "focus-window", "--id", address])
                            .spawn()
                        {
                            error!("Failed to focus window: {e}");
                        }
                    } else if let Some(app) = self.config.dock.pinned.apps.get(icon.index) {
                        // No active window, launch the application
                        info!("Launching: {} ({})", app.name, app.command);

                        // Use setsid to create a new session and detach from dock
                        if let Err(e) = std::process::Command::new("sh")
                            .arg("-c")
                            .arg(format!("setsid -f {}", app.command))
                            .spawn()
                        {
                            error!("Failed to launch {}: {e}", app.command);
                        }
                    }
                }
                IconType::Active => {
                    // Focus active window via Niri
                    if let Some(address) = &icon.window_address {
                        debug!("Focusing window: {}", icon.label);

                        if let Err(e) = std::process::Command::new("niri")
                            .args(["msg", "action", "focus-window", "--id", address])
                            .spawn()
                        {
                            error!("Failed to focus window: {e}");
                        }
                    }
                }
            }
        }
    }

    /// Start the slide animation.
    fn start_animation(&mut self) {
        // Cancel existing animation timer if any
        if let Some(token) = self.animation_timer.take() {
            self.loop_handle.remove(token);
        }

        // Animation: ~200ms total, 60fps = ~16ms per frame
        let timer = Timer::from_duration(Duration::from_millis(16));
        if let Ok(token) = self.loop_handle.insert_source(timer, |_, (), app| {
            app.animate_frame();
            calloop::timer::TimeoutAction::ToDuration(Duration::from_millis(16))
        }) {
            self.animation_timer = Some(token);
        }
    }

    /// Advance one frame of the animation.
    fn animate_frame(&mut self) {
        let is_showing = matches!(self.dock_state, DockState::Showing);
        let target_height = if is_showing {
            self.config.dock.height
        } else {
            1 // Hidden state
        };

        let step = self.config.dock.height / 12; // 12 frames (~200ms at 60fps)
        let step = step.max(1);

        // Move current height towards target
        if self.current_anim_height < target_height {
            self.current_anim_height = (self.current_anim_height + step).min(target_height);
        } else if self.current_anim_height > target_height {
            self.current_anim_height = self
                .current_anim_height
                .saturating_sub(step)
                .max(target_height);
        }

        // Update the surface (always overlay, never reserve space)
        if let Some(layer_surface) = &self.layer_surface {
            layer_surface.set_exclusive_zone(0);
            layer_surface.set_size(0, self.current_anim_height);
            layer_surface.commit();
        }

        // Check if animation is complete
        if self.current_anim_height == target_height {
            // Stop animation
            if let Some(token) = self.animation_timer.take() {
                self.loop_handle.remove(token);
            }

            if is_showing {
                // Recalculate layout with active windows
                let active_windows: Vec<_> = self.active_windows.lock().unwrap().clone();
                self.icon_positions =
                    calculate_hybrid_layout(&self.config, self.width, self.height, &active_windows);

                self.configured = true; // Trigger a draw
                self.on_animation_complete_showing();
            } else {
                self.hovered_icon = None;
                self.on_animation_complete_hiding();
            }
        }
    }

    /// Start the hide timer.
    fn start_hide_timer(&mut self) {
        // Cancel existing timer if any
        if let Some(token) = self.hide_timer.take() {
            self.loop_handle.remove(token);
        }

        let delay = Duration::from_millis(self.config.dock.hide_delay_ms);

        let timer = Timer::from_duration(delay);
        if let Ok(token) = self.loop_handle.insert_source(timer, |_, (), app| {
            info!("✓ Hide timer fired");
            app.on_hide_timer_expired();
            calloop::timer::TimeoutAction::Drop
        }) {
            self.hide_timer = Some(token);
            debug!(
                "  Hide timer started ({} ms)",
                self.config.dock.hide_delay_ms
            );
        }
    }

    fn cancel_hide_timer(&mut self) {
        if let Some(token) = self.hide_timer.take() {
            self.loop_handle.remove(token);
        }
    }

    const fn is_visible(&self) -> bool {
        !matches!(self.dock_state, DockState::Hidden)
    }

    fn on_pointer_enter(&mut self, is_trigger: bool) {
        if is_trigger {
            self.pointer_on_trigger = true;
        } else {
            self.pointer_on_dock = true;
        }

        self.cancel_hide_timer();

        match self.dock_state {
            DockState::Hidden => {
                debug!("  STATE: Hidden → Showing");
                self.dock_state = DockState::Showing;
                self.start_animation();
            }
            DockState::WaitingToHide => {
                debug!("  STATE: WaitingToHide → Visible");
                self.dock_state = DockState::Visible;
            }
            DockState::Hiding => {
                debug!("  STATE: Hiding → Showing");
                self.dock_state = DockState::Showing;
            }
            _ => {}
        }
    }

    fn on_pointer_leave(&mut self, is_trigger: bool) {
        if is_trigger {
            self.pointer_on_trigger = false;
        } else {
            self.pointer_on_dock = false;
        }

        if !self.pointer_on_trigger && !self.pointer_on_dock {
            match self.dock_state {
                DockState::Visible if self.config.dock.auto_hide => {
                    debug!("  STATE: Visible → WaitingToHide");
                    self.dock_state = DockState::WaitingToHide;
                    self.start_hide_timer();
                }
                _ => {}
            }
        }
    }

    fn on_hide_timer_expired(&mut self) {
        if matches!(self.dock_state, DockState::WaitingToHide) {
            debug!("  STATE: WaitingToHide → Hiding");
            self.dock_state = DockState::Hiding;
            self.start_animation();
        }
    }

    fn on_animation_complete_showing(&mut self) {
        debug!("  STATE: Showing → Visible");
        self.dock_state = DockState::Visible;

        if !self.pointer_on_trigger && !self.pointer_on_dock && self.config.dock.auto_hide {
            debug!("  STATE: Visible → WaitingToHide");
            self.dock_state = DockState::WaitingToHide;
            self.start_hide_timer();
        }
    }

    fn on_animation_complete_hiding(&mut self) {
        debug!("  STATE: Hiding → Hidden");
        self.dock_state = DockState::Hidden;
    }
}

/// Draw a filled rectangle in the canvas.
fn draw_rect(
    canvas: &mut [u8],
    canvas_width: u32,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    color: u32,
) {
    let stride = canvas_width * 4;
    let canvas_height = u32::try_from(canvas.len()).unwrap_or(0) / stride;
    let color_bytes = color.to_ne_bytes();

    for row in y..y + height {
        if row >= canvas_height {
            break;
        }
        for col in x..x + width {
            if col >= canvas_width {
                break;
            }
            let offset = (row * stride + col * 4) as usize;
            if offset + 4 <= canvas.len() {
                canvas[offset..offset + 4].copy_from_slice(&color_bytes);
            }
        }
    }
}

/// Draw a filled circle in the canvas.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn draw_circle(
    canvas: &mut [u8],
    canvas_width: u32,
    center_x: u32,
    center_y: u32,
    radius: u32,
    color: u32,
) {
    let stride = canvas_width * 4;
    let canvas_height = u32::try_from(canvas.len()).unwrap_or(0) / stride;
    let color_bytes = color.to_ne_bytes();
    let radius_f = radius as f32;
    let radius_sq = radius_f * radius_f;

    // Bounding box for the circle
    let min_x = center_x.saturating_sub(radius);
    let max_x = (center_x + radius).min(canvas_width);
    let min_y = center_y.saturating_sub(radius);
    let max_y = (center_y + radius).min(canvas_height);

    for row in min_y..max_y {
        for col in min_x..max_x {
            // Check if point is inside circle using distance formula
            let dx = (col as i32 - center_x as i32) as f32;
            let dy = (row as i32 - center_y as i32) as f32;
            let dist_sq = dx * dx + dy * dy;

            if dist_sq <= radius_sq {
                let offset = (row * stride + col * 4) as usize;
                if offset + 4 <= canvas.len() {
                    canvas[offset..offset + 4].copy_from_slice(&color_bytes);
                }
            }
        }
    }
}

/// Draw an icon from RGBA pixel data onto the canvas with alpha blending.
///
/// # Arguments
/// * `canvas` - The ARGB8888 canvas buffer
/// * `canvas_width` - Width of the canvas in pixels
/// * `x`, `y` - Top-left position to draw the icon
/// * `size` - Size of the icon in pixels (icons are square)
/// * `rgba_data` - RGBA pixel data (4 bytes per pixel: R, G, B, A)
/// * `background_color` - Background color for alpha blending (ARGB format)
/// * `brightness` - Brightness multiplier (1.0 = normal, >1.0 = brighter)
#[allow(clippy::cast_possible_truncation)]
#[allow(clippy::cast_precision_loss)] // Color values are small, precision loss acceptable
#[allow(clippy::cast_sign_loss)] // Color calculations are always positive
#[allow(clippy::many_single_char_names)] // r,g,b,a,x,y are conventional names
#[allow(clippy::too_many_arguments)] // All parameters needed for drawing
fn draw_icon(
    canvas: &mut [u8],
    canvas_width: u32,
    x: u32,
    y: u32,
    size: u32,
    rgba_data: &[u8],
    background_color: u32,
    brightness: f32,
) {
    // Extract background color components
    let bg_a = ((background_color >> 24) & 0xFF) as f32 / 255.0;
    let bg_r = ((background_color >> 16) & 0xFF) as f32;
    let bg_g = ((background_color >> 8) & 0xFF) as f32;
    let bg_b = (background_color & 0xFF) as f32;

    for row in 0..size {
        for col in 0..size {
            // Calculate source position in RGBA data
            let src_offset = ((row * size + col) * 4) as usize;
            if src_offset + 3 >= rgba_data.len() {
                continue;
            }

            // Read RGBA components and apply brightness
            let r = (f32::from(rgba_data[src_offset]) * brightness).min(255.0);
            let g = (f32::from(rgba_data[src_offset + 1]) * brightness).min(255.0);
            let b = (f32::from(rgba_data[src_offset + 2]) * brightness).min(255.0);
            let a = f32::from(rgba_data[src_offset + 3]) / 255.0;

            // Alpha blend with background
            let out_r = r.mul_add(a, bg_r * (1.0 - a)) as u8;
            let out_g = g.mul_add(a, bg_g * (1.0 - a)) as u8;
            let out_b = b.mul_add(a, bg_b * (1.0 - a)) as u8;
            let out_a = (bg_a.mul_add(1.0 - a, a) * 255.0) as u8;

            // Calculate destination position in ARGB canvas
            let canvas_x = x + col;
            let canvas_y = y + row;
            let offset = ((canvas_y * canvas_width + canvas_x) * 4) as usize;

            // Write ARGB bytes (note: byte order is B, G, R, A in memory)
            if offset + 4 <= canvas.len() {
                canvas[offset] = out_b;
                canvas[offset + 1] = out_g;
                canvas[offset + 2] = out_r;
                canvas[offset + 3] = out_a;
            }
        }
    }
}

/// Generate a distinct color for each pinned icon based on its index.
#[must_use]
const fn generate_icon_color(index: usize) -> u32 {
    // Predefined colors for pinned apps (ARGB format)
    const COLORS: &[u32] = &[
        0xFF_5E_81_AC, // Blue
        0xFF_A3_BE_8C, // Green
        0xFF_EB_CB_8B, // Yellow
        0xFF_D0_87_70, // Orange
        0xFF_B4_8E_AD, // Purple
        0xFF_88_C0_D0, // Cyan
    ];

    // Use predefined colors, cycling if needed
    COLORS[index % COLORS.len()]
}

/// Generate a distinct color for each active window based on its index.
#[must_use]
const fn generate_active_window_color(index: usize) -> u32 {
    // Softer colors for active windows (ARGB format)
    const COLORS: &[u32] = &[
        0xFF_7F_A1_C3, // Soft Blue
        0xFF_B3_CE_AC, // Soft Green
        0xFF_F5_DB_AB, // Soft Yellow
        0xFF_E0_A7_90, // Soft Orange
        0xFF_C4_AE_BD, // Soft Purple
        0xFF_A8_D0_E0, // Soft Cyan
    ];

    COLORS[index % COLORS.len()]
}

/// Apply brightness multiplier to a color.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn apply_brightness(color: u32, brightness: f32) -> u32 {
    let a = (color >> 24) & 0xFF;
    let r = ((color >> 16) & 0xFF) as f32;
    let g = ((color >> 8) & 0xFF) as f32;
    let b = (color & 0xFF) as f32;

    let r = (r * brightness).min(255.0) as u32;
    let g = (g * brightness).min(255.0) as u32;
    let b = (b * brightness).min(255.0) as u32;

    (a << 24) | (r << 16) | (g << 8) | b
}

// Implement required handlers
impl CompositorHandler for DockApp {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_factor: i32,
    ) {
    }

    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_transform: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
    }

    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for DockApp {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
    }

    fn update_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
    }

    fn output_destroyed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
    }
}

impl LayerShellHandler for DockApp {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _layer: &LayerSurface) {
        debug!("Layer surface closed");
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        // Check if this is the trigger surface
        let is_trigger = self.trigger_surface.as_ref() == Some(layer);

        if is_trigger {
            // Trigger surface configured
            self.trigger_configured = true;
            info!(
                "✓ Trigger surface configured: {}x{}",
                configure.new_size.0, configure.new_size.1
            );
        } else {
            // Main dock surface configured
            self.width = configure.new_size.0;
            self.height = configure.new_size.1.max(self.config.dock.height);

            // Only trigger redraw if dock is visible
            if self.is_visible() {
                self.configured = true;

                // Recalculate icon layout with active windows
                let active_windows: Vec<_> = self.active_windows.lock().unwrap().clone();
                self.icon_positions =
                    calculate_hybrid_layout(&self.config, self.width, self.height, &active_windows);

                info!("✓ Configured: {}x{}", self.width, self.height);
                debug!(
                    "  {} icons positioned ({} pinned, {} active)",
                    self.icon_positions.len(),
                    self.config.dock.pinned.apps.len(),
                    active_windows.len()
                );
            }
        }
    }
}

impl ShmHandler for DockApp {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm_state
    }
}

impl SeatHandler for DockApp {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer {
            info!("✓ Pointer capability available");
            let _ = self.seat_state.get_pointer(qh, &seat);
        }
    }

    fn remove_capability(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer {
            debug!("Pointer capability removed");
        }
    }

    fn remove_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: wl_seat::WlSeat) {
    }
}

impl PointerHandler for DockApp {
    fn pointer_frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _pointer: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        use PointerEventKind::{Axis, Enter, Leave, Motion, Press, Release};

        let mut needs_redraw = false;

        for event in events {
            // Check if this is the trigger surface
            let is_trigger = self
                .trigger_surface
                .as_ref()
                .is_some_and(|t| &event.surface == t.wl_surface());

            let surface_name = if is_trigger { "TRIGGER" } else { "DOCK" };

            match event.kind {
                Enter { .. } => {
                    debug!(
                        "[ENTER] {} | state={:?} ptr_trigger={} ptr_dock={}",
                        surface_name,
                        self.dock_state,
                        self.pointer_on_trigger,
                        self.pointer_on_dock
                    );
                    self.on_pointer_enter(is_trigger);
                }
                Leave { .. } => {
                    debug!(
                        "[LEAVE] {} | state={:?} ptr_trigger={} ptr_dock={}",
                        surface_name,
                        self.dock_state,
                        self.pointer_on_trigger,
                        self.pointer_on_dock
                    );
                    self.on_pointer_leave(is_trigger);

                    if !is_trigger && self.hovered_icon.is_some() {
                        self.hovered_icon = None;
                        needs_redraw = true;
                    }
                }
                Motion { .. } => {
                    if !is_trigger {
                        self.pointer_x = event.position.0;
                        self.pointer_y = event.position.1;

                        let new_hover = find_icon_at_point(
                            &self.icon_positions,
                            self.pointer_x,
                            self.pointer_y,
                        );
                        if new_hover != self.hovered_icon {
                            self.hovered_icon = new_hover;
                            needs_redraw = true;
                        }
                    }
                }
                Press { button, .. } => {
                    if !is_trigger && button == 272 {
                        // Left mouse button (BTN_LEFT)
                        if let Some(index) = self.hovered_icon {
                            self.handle_icon_click(index);
                        }
                    }
                }
                Release { .. } | Axis { .. } => {}
            }
        }

        if needs_redraw && self.is_visible() {
            if let Err(e) = self.draw() {
                error!("Error drawing: {e}");
            }
        }
    }
}

impl ProvidesRegistryState for DockApp {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }

    registry_handlers![OutputState, SeatState];
}

delegate_compositor!(DockApp);
delegate_output!(DockApp);
delegate_shm!(DockApp);
delegate_layer!(DockApp);
delegate_seat!(DockApp);
delegate_pointer!(DockApp);
delegate_registry!(DockApp);

wayland_client::delegate_noop!(DockApp: ignore wl_buffer::WlBuffer);
