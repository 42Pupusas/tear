//! Main dock application logic.

use hyprtear::layout::{calculate_layout, IconPosition};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
        WaylandSurface,
    },
    shm::{slot::SlotPool, Shm, ShmHandler},
};
use tear_config::Config;
use tear_wayland::parse_hex_color;
use wayland_client::{
    globals::registry_queue_init,
    protocol::{wl_buffer, wl_output, wl_shm, wl_surface},
    Connection, QueueHandle,
};

/// Main dock application state.
pub struct DockApp {
    config: Config,
    registry_state: RegistryState,
    output_state: OutputState,
    compositor_state: CompositorState,
    shm_state: Shm,
    layer_shell: LayerShell,

    layer_surface: Option<LayerSurface>,
    pool: Option<SlotPool>,
    width: u32,
    height: u32,
    configured: bool,
    icon_positions: Vec<IconPosition>,
}

impl DockApp {
    /// Create a new dock application and run it.
    pub fn run(config: Config) -> Result<(), Box<dyn std::error::Error>> {
        let conn = Connection::connect_to_env()?;
        let (globals, mut event_queue) = registry_queue_init(&conn)?;
        let qh = event_queue.handle();

        let registry_state = RegistryState::new(&globals);
        let output_state = OutputState::new(&globals, &qh);
        let compositor_state = CompositorState::bind(&globals, &qh)?;
        let shm_state = Shm::bind(&globals, &qh)?;
        let layer_shell = LayerShell::bind(&globals, &qh)?;

        let height = config.dock.height;

        let mut app = Self {
            config,
            registry_state,
            output_state,
            compositor_state,
            shm_state,
            layer_shell,
            layer_surface: None,
            pool: None,
            width: 0,
            height,
            configured: false,
            icon_positions: Vec::new(),
        };

        // Create the surface
        let surface = app.compositor_state.create_surface(&qh);

        // Create layer surface
        let layer_surface = app.layer_shell.create_layer_surface(
            &qh,
            surface,
            Layer::Bottom,
            Some("hyprtear"),
            None,
        );

        // Configure the layer surface
        layer_surface.set_anchor(Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer_surface.set_exclusive_zone(i32::try_from(height).unwrap_or(64));
        layer_surface.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer_surface.set_size(0, height);
        layer_surface.commit();

        app.layer_surface = Some(layer_surface);

        println!("Dock surface created, waiting for configure...");

        // Event loop
        loop {
            event_queue.blocking_dispatch(&mut app)?;

            if app.configured {
                app.draw()?;
                app.configured = false;
            }
        }
    }

    /// Draw the dock.
    fn draw(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.width == 0 || self.height == 0 {
            return Ok(());
        }

        let layer_surface = self.layer_surface.as_ref().ok_or("No layer surface")?;
        let surface = layer_surface.wl_surface();

        // Create pool if needed
        if self.pool.is_none() {
            let pool = SlotPool::new((self.width * self.height * 4) as usize, &self.shm_state)?;
            self.pool = Some(pool);
        }

        let pool = self.pool.as_mut().unwrap();

        // Convert dimensions to i32 safely
        let width_i32 = i32::try_from(self.width)?;
        let height_i32 = i32::try_from(self.height)?;
        let stride_i32 = i32::try_from(self.width * 4)?;

        // Get a buffer
        let (buffer, canvas) = pool.create_buffer(
            width_i32,
            height_i32,
            stride_i32,
            wl_shm::Format::Argb8888,
        )?;

        // Parse background color
        let bg_color =
            parse_hex_color(&self.config.dock.style.background).unwrap_or(0xFF1E_1E2E);

        // Fill with background color
        for pixel in canvas.chunks_exact_mut(4) {
            let bytes = bg_color.to_ne_bytes();
            pixel.copy_from_slice(&bytes);
        }

        // Draw placeholder icons
        let icon_positions = self.icon_positions.clone();
        for icon in &icon_positions {
            let color = generate_icon_color(icon.index);
            draw_rect(canvas, self.width, icon.x, icon.y, icon.width, icon.height, color);
        }

        // Attach buffer to surface
        buffer.attach_to(surface)?;
        surface.damage_buffer(0, 0, width_i32, height_i32);
        surface.commit();

        println!("✓ Dock drawn: {}x{}", self.width, self.height);

        Ok(())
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

/// Generate a distinct color for each icon based on its index.
#[must_use]
const fn generate_icon_color(index: usize) -> u32 {
    // Predefined colors for first few icons (ARGB format)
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
        println!("Layer surface closed");
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        self.width = configure.new_size.0;
        self.height = configure.new_size.1.max(self.config.dock.height);
        self.configured = true;

        // Recalculate icon layout
        self.icon_positions = calculate_layout(&self.config, self.width, self.height);

        println!("✓ Configured: {}x{}", self.width, self.height);
        println!("  {} icons positioned", self.icon_positions.len());
    }
}

impl ShmHandler for DockApp {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm_state
    }
}

impl ProvidesRegistryState for DockApp {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }

    registry_handlers![OutputState];
}

delegate_compositor!(DockApp);
delegate_output!(DockApp);
delegate_shm!(DockApp);
delegate_layer!(DockApp);
delegate_registry!(DockApp);

wayland_client::delegate_noop!(DockApp: ignore wl_buffer::WlBuffer);
