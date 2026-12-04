//! Reactive CPU rasterization with retained bitmap presentation (Win32 GDI on Windows).
#[cfg(windows)]
use crate::window_placement::{Bounds, DEFAULT_CLIENT, MIN_CLIENT, Placement};
use crate::{launch_record::LaunchRecord, splash::Capture as SplashCapture, ui::App};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use serde::Serialize;
use std::{
    num::NonZeroU32,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};
use website_blocker::store::{Store, atomic_write};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle},
    window::{Window, WindowId},
};

#[derive(Debug)]
pub enum Wake {
    Repaint { at: Instant, pass: u64 },
    Worker,
}

#[derive(Default, Clone, Serialize)]
struct Counters {
    layouts: u64,
    rasters: u64,
    presents: u64,
    cached_blits: u64,
    hidden_redraws_skipped: u64,
    unchanged_scenes_skipped: u64,
    diagnostic_input_ignored: u64,
    splash_frames: u64,
    splash_first_ms: Option<f64>,
    splash_cleared_ms: Option<f64>,
    layout_max_ms: f64,
    raster_max_ms: f64,
    present_max_ms: f64,
}

#[derive(Serialize)]
struct Sample {
    state: &'static str,
    elapsed_seconds: f64,
    cpu_seconds: f64,
    counters: Counters,
    window_visible: Option<bool>,
    window_minimized: Option<bool>,
}

#[derive(Serialize)]
struct Report {
    backend: &'static str,
    pid: u32,
    executable: PathBuf,
    logical_cores: usize,
    loaded_graphics_modules: Vec<String>,
    #[cfg(windows)]
    restored_bounds: Option<Bounds>,
    #[cfg(windows)]
    saved_bounds: Option<Bounds>,
    samples: Vec<Sample>,
    counters: Counters,
}

struct View {
    surface: softbuffer::Surface<OwnedDisplayHandle, Rc<Window>>,
    window: Rc<Window>,
    input: egui_winit::State,
    viewport: egui::ViewportInfo,
    renderer: EguiSoftwareRender,
    bitmap: Vec<[u8; 4]>,
    clear_color: [u8; 4],
    size: [u32; 2],
    hidden: bool,
    waiting_for_settings: bool,
    needs_present: bool,
    last_shapes: Vec<egui::epaint::ClippedShape>,
    last_pixels_per_point: f32,
    rendered_size: [u32; 2],
    /// Hidden from the screen by DWM until its first frame is presented.
    cloaked: bool,
}

struct Capture {
    path: PathBuf,
    splash: Option<SplashCapture>,
}

struct Host {
    app: App,
    ctx: egui::Context,
    view: Option<View>,
    dirty: bool,
    repaint: Option<Instant>,
    splash_wake: Option<Instant>,
    launch_record: Option<LaunchRecord>,
    start: Instant,
    error: Option<String>,
    capture: Option<Capture>,
    capture_frames: u8,
    #[cfg(windows)]
    placement: Option<Placement>,
    #[cfg(windows)]
    workspace_presented: bool,
    diagnostic: Option<PathBuf>,
    phase: usize,
    report: Report,
}

const PHASES: &[(u64, &str)] = &[
    (2500, "settled_start"),
    (7500, "visible_idle_end"),
    (9500, "minimized_end"),
    (11500, "restored_settled"),
    (14500, "restored_idle_end"),
    (16500, "hidden_end"),
];

pub fn run(store: Store) -> Result<(), String> {
    let capture = std::env::var("WEBSITEBLOCKER_CAPTURE")
        .ok()
        .map(|value| {
            let (screen, path) = value
                .split_once('|')
                .ok_or("Capture expects screen|absolute.png.")?;
            let splash = SplashCapture::from_screen(screen);
            if (splash.is_none() && !["focus", "rules", "settings", "browser"].contains(&screen))
                || !PathBuf::from(path).is_absolute()
                || !path.ends_with(".png")
            {
                return Err(
                    "Choose focus, rules, settings, browser or a splash phase and an absolute PNG output path.".to_string(),
                );
            }
            Ok(Capture { path: PathBuf::from(path), splash })
        })
        .transpose()?;
    let diagnostic = std::env::var_os("WEBSITEBLOCKER_DIAGNOSTICS").map(PathBuf::from);
    let record_path = std::env::var_os("WEBSITEBLOCKER_RECORD_LAUNCH").map(PathBuf::from);
    if capture.is_some() && record_path.is_some() {
        return Err("Choose still capture or launch recording.".into());
    }
    if (capture.is_some() || diagnostic.is_some() || record_path.is_some())
        && std::env::var_os("WEBSITEBLOCKER_DATA_DIR").is_none()
    {
        return Err(
            "Diagnostic launches require an explicit isolated WEBSITEBLOCKER_DATA_DIR.".into(),
        );
    }
    let launch_record = record_path.as_deref().map(LaunchRecord::open).transpose()?;
    let event_loop = EventLoop::<Wake>::with_user_event()
        .build()
        .map_err(|e| e.to_string())?;
    let ctx = egui::Context::default();
    let proxy = event_loop.create_proxy();
    let worker_proxy = proxy.clone();
    ctx.set_request_repaint_callback(move |info| {
        if let Some(at) = Instant::now().checked_add(info.delay) {
            let _ = proxy.send_event(Wake::Repaint {
                at,
                pass: info.current_cumulative_pass_nr,
            });
        }
    });
    #[cfg(windows)]
    let placement = (record_path.is_some() || (capture.is_none() && diagnostic.is_none()))
        .then(|| Placement::load(&store.dir));
    let app = App::with_context(&ctx, store, move || {
        let _ = worker_proxy.send_event(Wake::Worker);
    });
    let mut host = Host {
        app,
        ctx,
        view: None,
        dirty: true,
        repaint: None,
        splash_wake: None,
        launch_record,
        start: Instant::now(),
        error: None,
        capture,
        capture_frames: 0,
        #[cfg(windows)]
        placement,
        #[cfg(windows)]
        workspace_presented: false,
        diagnostic,
        phase: 0,
        report: Report {
            backend: "egui CPU software rasterizer -> softbuffer Win32 GDI",
            pid: std::process::id(),
            executable: std::env::current_exe().map_err(|e| e.to_string())?,
            logical_cores: std::thread::available_parallelism().map_or(1, |n| n.get()),
            loaded_graphics_modules: vec![],
            #[cfg(windows)]
            restored_bounds: None,
            #[cfg(windows)]
            saved_bounds: None,
            samples: vec![],
            counters: Counters::default(),
        },
    };
    trace(&host.diagnostic, "enter event loop");
    event_loop.run_app(&mut host).map_err(|e| e.to_string())?;
    host.report.loaded_graphics_modules = loaded_graphics_modules();
    if let Some(path) = &host.diagnostic {
        atomic_write(
            path,
            &serde_json::to_vec_pretty(&host.report).map_err(|e| e.to_string())?,
        )?;
    }
    host.error.map_or(Ok(()), Err)
}

impl Host {
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: impl ToString) {
        self.error = Some(error.to_string());
        event_loop.exit();
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now()));
    }
    fn visible(&self) -> bool {
        self.view.as_ref().is_some_and(|v| {
            !v.waiting_for_settings
                && !v.hidden
                && v.size[0] > 0
                && v.size[1] > 0
                && !v.window.is_minimized().unwrap_or(false)
        })
    }
    fn invalidate(&mut self) {
        self.dirty = true;
        if self.visible()
            && let Some(view) = &self.view
        {
            view.window.request_redraw();
        }
    }
    fn present(&mut self) -> Result<(), String> {
        let view = self.view.as_mut().ok_or("No window")?;
        let started = Instant::now();
        let mut buffer = view.surface.buffer_mut().map_err(|e| e.to_string())?;
        for (destination, pixel) in buffer.iter_mut().zip(&view.bitmap) {
            *destination = u32::from_le_bytes(*pixel) & 0x00ff_ffff;
        }
        buffer.present().map_err(|e| e.to_string())?;
        view.needs_present = false;
        if std::mem::take(&mut view.cloaked) {
            cloak(&view.window, false);
        }
        self.report.counters.presents += 1;
        self.report.counters.present_max_ms = self
            .report
            .counters
            .present_max_ms
            .max(started.elapsed().as_secs_f64() * 1000.0);
        Ok(())
    }
    fn draw(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        if !self.visible() {
            self.report.counters.hidden_redraws_skipped += 1;
            return Ok(());
        }
        if !self.dirty && self.capture.is_none() {
            self.report.counters.cached_blits += 1;
            return self.present();
        }
        if self.report.counters.layouts < 2 {
            trace(&self.diagnostic, "draw: begin layout");
        }
        self.dirty = false;
        self.repaint = None;
        let view = self.view.as_mut().ok_or("No window")?;
        egui_winit::update_viewport_info(&mut view.viewport, &self.ctx, &view.window, false);
        let mut input = view.input.take_egui_input(&view.window);
        self.app.filter_splash_input(&mut input);
        input
            .viewports
            .insert(egui::ViewportId::ROOT, view.viewport.clone());
        let started = Instant::now();
        let mut splash_elapsed = None;
        let output = self
            .ctx
            .run(input, |ctx| splash_elapsed = self.app.render(ctx));
        if self.report.counters.layouts < 2 {
            trace(&self.diagnostic, "draw: layout complete");
        }
        if self.report.counters.layouts < 8 {
            trace(
                &self.diagnostic,
                &format!(
                    "frame {}: passes={}, discard={:?}, repaint={:?}",
                    self.report.counters.layouts,
                    output.platform_output.num_completed_passes,
                    output.platform_output.request_discard_reasons,
                    output
                        .viewport_output
                        .get(&egui::ViewportId::ROOT)
                        .map(|v| v.repaint_delay)
                ),
            );
        }
        self.report.counters.layouts += 1;
        self.report.counters.layout_max_ms = self
            .report
            .counters
            .layout_max_ms
            .max(started.elapsed().as_secs_f64() * 1000.0);
        view.input
            .handle_platform_output(&view.window, output.platform_output);
        let mut actions = vec![];
        for (_, viewport) in output.viewport_output {
            egui_winit::process_viewport_commands(
                &self.ctx,
                &mut view.viewport,
                viewport.commands,
                &view.window,
                &mut actions,
            );
        }
        if self.app.close_requested {
            event_loop.exit();
            return Ok(());
        }
        let [width, height] = view.size;
        let [red, green, blue, alpha] = self.ctx.style().visuals.panel_fill.to_array();
        let clear_color = [blue, green, red, alpha];
        let pixel_count = width as usize * height as usize;
        if view.bitmap.len() != pixel_count || view.clear_color != clear_color {
            view.bitmap.resize(pixel_count, clear_color);
            view.bitmap.fill(clear_color);
            view.clear_color = clear_color;
        }
        let changed = view.last_shapes != output.shapes
            || view.last_pixels_per_point != output.pixels_per_point
            || view.rendered_size != view.size
            || !output.textures_delta.is_empty();
        if changed {
            view.last_shapes = output.shapes.clone();
            view.last_pixels_per_point = output.pixels_per_point;
            view.rendered_size = view.size;
            let primitives = self.ctx.tessellate(output.shapes, output.pixels_per_point);
            let raster_start = Instant::now();
            // The splash steps the workspace back from the window edges; start its frames clean.
            if splash_elapsed.is_some() {
                view.bitmap.fill(clear_color);
            }
            view.renderer.render(
                &mut BufferMutRef::new(&mut view.bitmap, width as usize, height as usize),
                &primitives,
                &output.textures_delta,
                output.pixels_per_point,
            );
            self.report.counters.rasters += 1;
            self.report.counters.raster_max_ms = self
                .report
                .counters
                .raster_max_ms
                .max(raster_start.elapsed().as_secs_f64() * 1000.0);
            self.present()?;
            let now = Instant::now();
            let elapsed = now - self.start;
            let presented_at = elapsed.as_secs_f64() * 1000.0;
            let is_splash = splash_elapsed.is_some();
            #[cfg(windows)]
            if !is_splash {
                self.workspace_presented = true;
                if let Some(placement) = &mut self.placement
                    && let Some(view) = &self.view
                {
                    placement.observe(&view.window);
                }
            }
            let counters = &mut self.report.counters;
            if is_splash {
                counters.splash_frames += 1;
                counters.splash_first_ms.get_or_insert(presented_at);
                self.app.splash_presented(now);
            } else {
                self.splash_wake = None;
                if counters.splash_first_ms.is_some() {
                    counters.splash_cleared_ms.get_or_insert(presented_at);
                }
            }
            if let Some(record) = &mut self.launch_record {
                let view = self.view.as_ref().ok_or("No window to record")?;
                record.frame(elapsed, is_splash, view.size, &view.bitmap)?;
                if !is_splash {
                    if let Some(record) = self.launch_record.take() {
                        record.finish()?;
                    }
                    event_loop.exit();
                    return Ok(());
                }
            }
        } else if view.needs_present {
            self.report.counters.cached_blits += 1;
            self.present()?;
        } else {
            self.report.counters.unchanged_scenes_skipped += 1;
        }
        if self.diagnostic.is_some() && self.report.counters.layouts >= 180 {
            if let Some(path) = &self.diagnostic {
                let view = self.view.as_ref().unwrap();
                let rgba: Vec<_> = view
                    .bitmap
                    .iter()
                    .flat_map(|p| [p[2], p[1], p[0], p[3]])
                    .collect();
                let _ = image::save_buffer(
                    path.with_extension("spin.png"),
                    &rgba,
                    width,
                    height,
                    image::ColorType::Rgba8,
                );
            }
            return Err(
                "Diagnostic stopped: continuous scene construction exceeded the frame bound."
                    .into(),
            );
        }

        if splash_elapsed.is_some() && self.splash_wake.is_none() {
            self.splash_wake = self.app.next_splash_frame(Instant::now());
        }
        if self.report.counters.presents < 3 {
            trace(&self.diagnostic, "draw: present complete");
        }
        if let Some(capture) = &self.capture
            && (capture.splash.is_some() || self.app.capture_ready())
        {
            if let Some(phase) = capture.splash {
                let elapsed = splash_elapsed.ok_or("The requested splash phase did not render.")?;
                if elapsed < phase.time() {
                    return Ok(());
                }
            }
            self.capture_frames += 1;
            if capture.splash.is_some() || self.capture_frames >= 3 {
                let view = self.view.as_ref().unwrap();
                let rgba: Vec<_> = view
                    .bitmap
                    .iter()
                    .flat_map(|p| [p[2], p[1], p[0], p[3]])
                    .collect();
                let pixels = image::RgbaImage::from_raw(width, height, rgba)
                    .ok_or("Invalid capture dimensions.")?;
                let mut encoded = std::io::Cursor::new(Vec::new());
                pixels
                    .write_to(&mut encoded, image::ImageFormat::Png)
                    .map_err(|e| e.to_string())?;
                atomic_write(&capture.path, encoded.get_ref())?;
                event_loop.exit();
            } else {
                self.repaint = Some(Instant::now());
            }
        }
        Ok(())
    }
    fn diagnostic_tick(&mut self, event_loop: &ActiveEventLoop) {
        if self.diagnostic.is_none() || self.phase >= PHASES.len() {
            return;
        }
        let (at, state) = PHASES[self.phase];
        if self.start.elapsed() < Duration::from_millis(at) {
            return;
        }
        self.report.samples.push(Sample {
            state,
            elapsed_seconds: self.start.elapsed().as_secs_f64(),
            cpu_seconds: cpu_seconds(),
            counters: self.report.counters.clone(),
            window_visible: self.view.as_ref().and_then(|v| v.window.is_visible()),
            window_minimized: self.view.as_ref().and_then(|v| v.window.is_minimized()),
        });
        if let Some(path) = &self.diagnostic {
            let _ = atomic_write(
                path,
                &serde_json::to_vec_pretty(&self.report).unwrap_or_default(),
            );
            trace(&self.diagnostic, state);
        }
        if let Some(view) = &mut self.view {
            match self.phase {
                1 => {
                    view.window.set_minimized(true);
                    view.hidden = true;
                    self.repaint = None;
                }
                2 => {
                    self.app.diagnostic_connection_scene();
                    view.window.set_minimized(false);
                    view.needs_present = true;
                    view.hidden = false;
                    self.dirty = true;
                    view.window.request_redraw();
                }
                4 => {
                    view.window.set_visible(false);
                    view.hidden = true;
                    self.repaint = None;
                }
                5 => event_loop.exit(),
                _ => {}
            }
        }
        self.phase += 1;
    }
}

impl ApplicationHandler<Wake> for Host {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        self.app.receive(&self.ctx);
        let waiting_for_settings = self.app.startup_pending();
        trace(&self.diagnostic, "resumed: create window");
        #[cfg(windows)]
        let restoring = self.placement.is_some();
        #[cfg(not(windows))]
        let restoring = false;
        let result = (|| -> Result<View, String> {
            let mut attributes = Window::default_attributes()
                .with_title(if self.app.diagnostic {
                    "WebsiteBlocker — isolated visual test"
                } else {
                    "WebsiteBlocker"
                })
                .with_active(!self.app.diagnostic)
                .with_visible(!waiting_for_settings && !restoring);
            #[cfg(windows)]
            {
                attributes = attributes
                    .with_inner_size(DEFAULT_CLIENT)
                    .with_min_inner_size(MIN_CLIENT);
            }
            #[cfg(not(windows))]
            {
                attributes = attributes
                    .with_inner_size(winit::dpi::LogicalSize::new(740.0, 520.0))
                    .with_min_inner_size(winit::dpi::LogicalSize::new(680.0, 460.0));
            }
            #[cfg(windows)]
            if self.app.diagnostic {
                use winit::platform::windows::WindowAttributesExtWindows;
                attributes = attributes.with_skip_taskbar(true);
            }
            if self.app.diagnostic {
                attributes = attributes.with_position(winit::dpi::LogicalPosition::new(24.0, 24.0));
            }
            let window = Rc::new(
                event_loop
                    .create_window(attributes)
                    .map_err(|e| e.to_string())?,
            );
            configure_window_icons(&window)?;
            // Keep the window off the screen until its first frame is presented, so it never
            // shows an unpainted (white) client area before the splash or the workspace.
            let cloaked = cloak(&window, true);
            #[cfg(windows)]
            if self.app.diagnostic {
                use winit::platform::windows::WindowExtWindows;
                window.set_enable(false);
            }
            #[cfg(windows)]
            if let Some(placement) = &self.placement {
                self.report.restored_bounds = placement.restored_bounds(&window);
            }
            trace(&self.diagnostic, "window created: create GDI surface");
            let context = softbuffer::Context::new(event_loop.owned_display_handle())
                .map_err(|e| e.to_string())?;
            let mut surface =
                softbuffer::Surface::new(&context, window.clone()).map_err(|e| e.to_string())?;
            let size = window.inner_size();
            surface
                .resize(
                    NonZeroU32::new(size.width.max(1)).unwrap(),
                    NonZeroU32::new(size.height.max(1)).unwrap(),
                )
                .map_err(|e| e.to_string())?;
            trace(&self.diagnostic, "surface created: initialize input");
            let input = egui_winit::State::new(
                self.ctx.clone(),
                egui::ViewportId::ROOT,
                window.as_ref(),
                Some(window.scale_factor() as f32),
                None,
                None,
            );
            // Show a restored window only once it can paint, so its first frame is the splash
            // or the workspace rather than an unpainted client area.
            if restoring && !waiting_for_settings {
                window.set_visible(true);
            }
            Ok(View {
                window,
                surface,
                input,
                viewport: egui::ViewportInfo::default(),
                renderer: EguiSoftwareRender::new(ColorFieldOrder::Bgra),
                bitmap: vec![],
                clear_color: [0; 4],
                size: [size.width, size.height],
                hidden: false,
                waiting_for_settings,
                needs_present: true,
                last_shapes: vec![],
                last_pixels_per_point: 0.0,
                rendered_size: [0, 0],
                cloaked,
            })
        })();
        match result {
            Ok(view) => {
                self.view = Some(view);
                self.invalidate();
            }
            Err(error) => self.fail(event_loop, error),
        }
    }
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Wake) {
        self.app.receive(&self.ctx);
        if self.app.close_requested {
            event_loop.exit();
            return;
        }
        if !self.app.startup_pending()
            && let Some(view) = &mut self.view
            && std::mem::take(&mut view.waiting_for_settings)
        {
            view.hidden = false;
            view.window.set_visible(true);
            self.invalidate();
        }
        let trace_idle = matches!(self.phase, 1 | 4);
        let Wake::Repaint { at, pass } = event else {
            if trace_idle {
                trace(&self.diagnostic, "idle invalidation: worker notification");
            }
            self.invalidate();
            return;
        };
        if self.report.counters.layouts < 8 || trace_idle {
            trace(
                &self.diagnostic,
                &format!(
                    "wake: pass={pass}, current={}, in={:?}",
                    self.ctx.cumulative_pass_nr(),
                    at.saturating_duration_since(Instant::now())
                ),
            );
        }
        if self.ctx.cumulative_pass_nr() <= pass + 1 {
            if self.visible() {
                self.repaint = Some(self.repaint.map_or(at, |old| old.min(at)));
            } else {
                self.dirty = true;
            }
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(view) = self.view.as_mut() else {
            return;
        };
        if id != view.window.id() {
            return;
        }
        if self.app.diagnostic
            && matches!(
                event,
                WindowEvent::CursorEntered { .. }
                    | WindowEvent::CursorLeft { .. }
                    | WindowEvent::CursorMoved { .. }
                    | WindowEvent::MouseInput { .. }
                    | WindowEvent::MouseWheel { .. }
                    | WindowEvent::KeyboardInput { .. }
                    | WindowEvent::Ime(_)
                    | WindowEvent::Touch(_)
            )
        {
            self.report.counters.diagnostic_input_ignored += 1;
            return;
        }
        if matches!(event, WindowEvent::CloseRequested) {
            event_loop.exit();
            return;
        }
        if matches!(event, WindowEvent::RedrawRequested) {
            if let Err(error) = self.draw(event_loop) {
                self.fail(event_loop, error);
            }
            return;
        }
        #[cfg(windows)]
        if matches!(event, WindowEvent::Moved(_) | WindowEvent::Resized(_))
            && self.workspace_presented
            && let Some(placement) = &mut self.placement
        {
            placement.observe(&view.window);
        }
        match &event {
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Err(error) = configure_window_icons(&view.window) {
                    self.fail(event_loop, error);
                    return;
                }
            }
            WindowEvent::Occluded(value) => {
                view.hidden = *value;
                if !*value {
                    view.needs_present = true;
                }
                if *value {
                    self.repaint = None;
                }
            }
            WindowEvent::Resized(size) => {
                view.size = [size.width, size.height];
                view.needs_present = true;
                view.hidden = size.width == 0
                    || size.height == 0
                    || view.window.is_minimized().unwrap_or(false);
                if !view.hidden
                    && let Err(error) = view.surface.resize(
                        NonZeroU32::new(size.width).unwrap(),
                        NonZeroU32::new(size.height).unwrap(),
                    )
                {
                    self.fail(event_loop, error);
                    return;
                }
            }
            _ => {}
        }
        if view.input.on_window_event(&view.window, &event).repaint {
            if self.report.counters.layouts < 8 || matches!(self.phase, 1 | 4) {
                trace(&self.diagnostic, &format!("window invalidation: {event:?}"));
            }
            self.invalidate();
        }
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.diagnostic_tick(event_loop);
        // winit 0.30's Win32 loop waits immediately after AboutToWait, even when
        // exit was requested in that callback. Expire this one wait so it can quit.
        if event_loop.exiting() {
            event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now()));
            return;
        }
        if let Some(capture) = &self.capture
            && (self.start.elapsed() > Duration::from_secs(10)
                || self.report.counters.layouts > if capture.splash.is_some() { 120 } else { 24 })
        {
            self.fail(
                event_loop,
                "Capture did not become ready within its frame/time limit.",
            );
            return;
        }
        if self.launch_record.is_some() && self.start.elapsed() > Duration::from_secs(8) {
            self.fail(event_loop, "Launch recording did not reach the workspace.");
            return;
        }
        let now = Instant::now();
        if self.visible() {
            self.app.maintenance_tick();
            let repaint = self.repaint.is_some_and(|at| at <= now);
            let animate = self.splash_wake.is_some_and(|at| at <= now);
            if repaint {
                self.repaint = None;
            }
            if animate {
                self.splash_wake = None;
            }
            if repaint || animate {
                self.invalidate();
            }
        } else {
            self.repaint = None;
            self.splash_wake = None;
        }
        let diagnostic = self
            .diagnostic
            .as_ref()
            .and_then(|_| PHASES.get(self.phase))
            .map(|(ms, _)| self.start + Duration::from_millis(*ms));
        let capture_limit = self
            .capture
            .as_ref()
            .map(|_| self.start + Duration::from_secs(10))
            .or_else(|| {
                self.launch_record
                    .as_ref()
                    .map(|_| self.start + Duration::from_secs(8))
            });
        let maintenance = self
            .visible()
            .then(|| self.app.maintenance_deadline())
            .flatten();
        let next = [
            self.repaint,
            self.splash_wake,
            maintenance,
            diagnostic,
            capture_limit,
        ]
        .into_iter()
        .flatten()
        .min();
        event_loop.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        trace(&self.diagnostic, "release window and GDI surface");
        self.ctx.set_request_repaint_callback(|_| {});
        #[cfg(windows)]
        if self.workspace_presented
            && let Some(placement) = &mut self.placement
        {
            if let Some(view) = &self.view {
                placement.observe(&view.window);
            }
            match placement.save() {
                Ok(bounds) => self.report.saved_bounds = bounds,
                Err(error) => trace(&self.diagnostic, &error),
            }
        }
        self.view = None;
        trace(&self.diagnostic, "window resources released");
    }
}

#[cfg(windows)]
fn configure_window_icons(window: &Window) -> Result<(), String> {
    use windows_sys::Win32::UI::{
        HiDpi::GetSystemMetricsForDpi,
        WindowsAndMessaging::{SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON},
    };
    use winit::{
        dpi::PhysicalSize,
        platform::windows::{IconExtWindows, WindowExtWindows},
        window::Icon,
    };
    let dpi = (window.scale_factor() * 96.0).round() as u32;
    let load = |x, y| {
        // SAFETY: This reads icon dimensions for this window's DPI; no pointers are passed.
        let size = unsafe {
            PhysicalSize::new(
                GetSystemMetricsForDpi(x, dpi).max(1) as u32,
                GetSystemMetricsForDpi(y, dpi).max(1) as u32,
            )
        };
        Icon::from_resource(1, Some(size))
            .map_err(|e| format!("Cannot load the application icon: {e}"))
    };
    window.set_window_icon(Some(load(SM_CXSMICON, SM_CYSMICON)?));
    window.set_taskbar_icon(Some(load(SM_CXICON, SM_CYICON)?));
    Ok(())
}

#[cfg(not(windows))]
fn configure_window_icons(_window: &Window) -> Result<(), String> {
    Ok(())
}

/// Hides or shows a window through DWM without changing its visibility; answers whether the
/// window is now cloaked.
#[cfg(windows)]
fn cloak(window: &Window, cloaked: bool) -> bool {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return false;
    };
    let value = i32::from(cloaked);
    // SAFETY: The handle belongs to this live window and the attribute is a 4-byte BOOL.
    let result = unsafe {
        DwmSetWindowAttribute(
            handle.hwnd.get() as _,
            DWMWA_CLOAK as u32,
            (&value as *const i32).cast(),
            4,
        )
    };
    cloaked && result >= 0
}

#[cfg(not(windows))]
fn cloak(_window: &Window, _cloaked: bool) -> bool {
    false
}

#[cfg(windows)]
fn cpu_seconds() -> f64 {
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::Threading::{GetCurrentProcess, GetProcessTimes},
    };
    let mut times = [FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    }; 4];
    // SAFETY: The pseudo-handle refers to this process and output pointers are valid.
    let measured = unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut times[0],
            &mut times[1],
            &mut times[2],
            &mut times[3],
        )
    };
    if measured == 0 {
        return -1.0;
    }
    times[2..]
        .iter()
        .map(|v| {
            ((u64::from(v.dwHighDateTime) << 32) | u64::from(v.dwLowDateTime)) as f64 / 10_000_000.0
        })
        .sum()
}
#[cfg(not(windows))]
fn cpu_seconds() -> f64 {
    0.0
}

#[cfg(windows)]
fn loaded_graphics_modules() -> Vec<String> {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    [
        "gdi32.dll",
        "opengl32.dll",
        "d3d11.dll",
        "d3d12.dll",
        "dxgi.dll",
        "vulkan-1.dll",
    ]
    .into_iter()
    .filter_map(|name| {
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        // SAFETY: This only checks whether an existing module is loaded; it never loads one.
        (!unsafe { GetModuleHandleW(wide.as_ptr()) }.is_null()).then(|| name.to_string())
    })
    .collect()
}
#[cfg(not(windows))]
fn loaded_graphics_modules() -> Vec<String> {
    vec![]
}

fn trace(path: &Option<PathBuf>, label: &str) {
    if let Some(path) = path {
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path.with_extension("progress.txt"))
        {
            let _ = writeln!(file, "{label}");
        }
    }
}
