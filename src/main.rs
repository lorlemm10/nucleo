#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;
mod config;
mod engines;
mod start_page;
mod ui;

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui_glow::winit::EguiGlow;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::raw_window_handle::HasWindowHandle;
use winit::window::{Icon, Theme, Window, WindowId};

use browser::{Browser, BrowserEvent};
use engines::clean_title;
use ui::{UiAction, UiState};

/// Events delivered to the winit loop from egui and from WebView2 callbacks.
#[derive(Debug)]
pub enum UserEvent {
    /// egui wants a repaint, either now (zero) or after a delay.
    Repaint(Duration),
    /// Something happened inside a WebView.
    Browser(BrowserEvent),
}

// ── OpenGL window (winit + glutin) ───────────────────────────────────────────

struct GlWindow {
    window: Window,
    gl_context: glutin::context::PossiblyCurrentContext,
    gl_display: glutin::display::Display,
    gl_surface: glutin::surface::Surface<glutin::surface::WindowSurface>,
}

impl GlWindow {
    unsafe fn new(event_loop: &ActiveEventLoop) -> Result<Self, String> {
        use glutin::context::NotCurrentGlContext as _;
        use glutin::display::GetGlDisplay as _;
        use glutin::display::GlDisplay as _;
        use glutin::prelude::GlSurface as _;

        let mut attributes = Window::default_attributes()
            .with_title("Núcleo")
            .with_inner_size(LogicalSize::new(1280.0, 820.0))
            .with_min_inner_size(LogicalSize::new(900.0, 600.0))
            .with_theme(Some(Theme::Dark))
            .with_visible(false);
        if let Some(icon) = make_app_icon() {
            attributes = attributes.with_window_icon(Some(icon));
        }

        let template = glutin::config::ConfigTemplateBuilder::new()
            .prefer_hardware_accelerated(None)
            .with_depth_size(0)
            .with_stencil_size(0)
            .with_transparency(false);

        let (mut window, gl_config) = glutin_winit::DisplayBuilder::new()
            .with_preference(glutin_winit::ApiPreference::FallbackEgl)
            .with_window_attributes(Some(attributes.clone()))
            .build(event_loop, template, |mut configs| {
                configs.next().expect("No hay configuración OpenGL")
            })
            .map_err(|error| format!("No se pudo iniciar OpenGL: {error}"))?;
        let gl_display = gl_config.display();

        let raw_handle = window
            .as_ref()
            .map(|w| w.window_handle().map(|h| h.as_raw()))
            .transpose()
            .map_err(|error| format!("No se pudo obtener la ventana: {error}"))?;
        let context_attributes =
            glutin::context::ContextAttributesBuilder::new().build(raw_handle);
        let fallback_attributes = glutin::context::ContextAttributesBuilder::new()
            .with_context_api(glutin::context::ContextApi::Gles(None))
            .build(raw_handle);
        let not_current = unsafe {
            gl_display
                .create_context(&gl_config, &context_attributes)
                .or_else(|_| gl_display.create_context(&gl_config, &fallback_attributes))
        }
        .map_err(|error| format!("No se pudo crear el contexto OpenGL: {error}"))?;

        let window = match window.take() {
            Some(window) => window,
            None => glutin_winit::finalize_window(event_loop, attributes, &gl_config)
                .map_err(|error| format!("No se pudo crear la ventana: {error}"))?,
        };

        let (width, height): (u32, u32) = window.inner_size().into();
        let surface_attributes =
            glutin::surface::SurfaceAttributesBuilder::<glutin::surface::WindowSurface>::new()
                .build(
                    window
                        .window_handle()
                        .map_err(|error| format!("No se pudo obtener la ventana: {error}"))?
                        .as_raw(),
                    NonZeroU32::new(width).unwrap_or(NonZeroU32::MIN),
                    NonZeroU32::new(height).unwrap_or(NonZeroU32::MIN),
                );
        let gl_surface = unsafe { gl_display.create_window_surface(&gl_config, &surface_attributes) }
            .map_err(|error| format!("No se pudo crear la superficie OpenGL: {error}"))?;
        let gl_context = not_current
            .make_current(&gl_surface)
            .map_err(|error| format!("No se pudo activar OpenGL: {error}"))?;
        let _ = gl_surface.set_swap_interval(
            &gl_context,
            glutin::surface::SwapInterval::Wait(NonZeroU32::MIN),
        );

        Ok(Self {
            window,
            gl_context,
            gl_display,
            gl_surface,
        })
    }

    fn window(&self) -> &Window {
        &self.window
    }

    fn resize(&self, size: PhysicalSize<u32>) {
        use glutin::surface::GlSurface as _;
        let width = NonZeroU32::new(size.width).unwrap_or(NonZeroU32::MIN);
        let height = NonZeroU32::new(size.height).unwrap_or(NonZeroU32::MIN);
        let _ = self.gl_surface.resize(&self.gl_context, width, height);
    }

    fn swap_buffers(&self) {
        use glutin::surface::GlSurface as _;
        let _ = self.gl_surface.swap_buffers(&self.gl_context);
    }

    fn get_proc_address(&self, address: &std::ffi::CStr) -> *const std::ffi::c_void {
        use glutin::display::GlDisplay as _;
        self.gl_display.get_proc_address(address)
    }
}

// ── Application ──────────────────────────────────────────────────────────────

struct App {
    proxy: EventLoopProxy<UserEvent>,
    gl_window: Option<GlWindow>,
    gl: Option<Arc<glow::Context>>,
    egui: Option<EguiGlow>,
    browser: Option<Browser>,
    ui: UiState,
    repaint_deadline: Option<Instant>,
    last_title: String,
    exit_requested: bool,
}

impl App {
    fn new(proxy: EventLoopProxy<UserEvent>) -> Self {
        Self {
            proxy,
            gl_window: None,
            gl: None,
            egui: None,
            browser: None,
            ui: UiState::new(),
            repaint_deadline: None,
            last_title: String::new(),
            exit_requested: false,
        }
    }

    fn sync_window_title(&mut self) {
        let (Some(gl_window), Some(browser)) = (self.gl_window.as_ref(), self.browser.as_ref())
        else {
            return;
        };
        let title = browser.window_title();
        if title != self.last_title {
            gl_window.window().set_title(&title);
            self.last_title = title;
        }
    }

    fn redraw(&mut self) {
        self.repaint_deadline = None;

        let actions = {
            let Self {
                gl_window,
                gl,
                egui,
                browser,
                ui,
                ..
            } = self;
            let (Some(gl_window), Some(gl), Some(egui)) =
                (gl_window.as_ref(), gl.as_ref(), egui.as_mut())
            else {
                return;
            };
            let Some(browser) = browser.as_mut() else {
                return;
            };
            let window = gl_window.window();

            ui.prepare(browser);
            browser.sync_layout(window, ui.chrome_height());

            let mut actions = Vec::new();
            egui.run(window, |root_ui| {
                actions = ui.draw(root_ui, browser);
            });

            // Paint the Rust chrome with OpenGL. WebView2 is a native child
            // window layered below the chrome area.
            unsafe {
                use glow::HasContext as _;
                gl.clear_color(8.0 / 255.0, 11.0 / 255.0, 17.0 / 255.0, 1.0);
                gl.clear(glow::COLOR_BUFFER_BIT);
            }
            egui.paint(window);
            gl_window.swap_buffers();
            actions
        };

        self.apply_actions(actions);

        let ui_height = self.ui.chrome_height();
        if let (Some(gl_window), Some(browser)) =
            (self.gl_window.as_ref(), self.browser.as_mut())
        {
            browser.sync_layout(gl_window.window(), ui_height);
        }
        self.sync_window_title();
    }

    fn apply_actions(&mut self, actions: Vec<UiAction>) {
        let Self {
            gl_window,
            browser: browser_opt,
            ui,
            proxy,
            exit_requested,
            ..
        } = self;
        let Some(gl_window) = gl_window.as_ref() else {
            return;
        };
        let Some(browser) = browser_opt.as_mut() else {
            return;
        };
        let window = gl_window.window();

        for action in actions {
            match action {
                UiAction::Navigate(input) => {
                    ui.engine_menu_open = false;
                    if input.trim().is_empty() {
                        ui.omnibox.clear();
                        ui.editing = true;
                        ui.focus_request = true;
                        browser.focus_parent_active();
                    } else {
                        ui.editing = false;
                        browser.navigate_active(&input);
                        browser.update_history_flags();
                        browser.focus_active();
                        ui.omnibox = browser.active_display_url();
                    }
                }
                UiAction::NewTab => match browser.create_tab(window, None, proxy, false) {
                    Ok(_) => {
                        ui.begin_new_tab(browser);
                        browser.focus_parent_active();
                    }
                    Err(error) => eprintln!("{error}"),
                },
                UiAction::CloseTab(index) => {
                    let remaining = browser.close_tab(index);
                    if !remaining {
                        *exit_requested = true;
                        break;
                    }
                    ui.sync_to_active(browser);
                    browser.update_history_flags();
                    browser.focus_active();
                }
                UiAction::SelectTab(index) => {
                    browser.select_tab(index);
                    ui.sync_to_active(browser);
                    browser.update_history_flags();
                    browser.focus_active();
                }
                UiAction::Back => {
                    browser.back_active();
                    ui.sync_to_active(browser);
                    browser.update_history_flags();
                    browser.focus_active();
                }
                UiAction::Forward => {
                    browser.forward_active();
                    ui.sync_to_active(browser);
                    browser.update_history_flags();
                    browser.focus_active();
                }
                UiAction::Reload => {
                    ui.sync_to_active(browser);
                    browser.reload_active();
                    browser.focus_active();
                }
                UiAction::Stop => {
                    ui.sync_to_active(browser);
                    browser.stop_active();
                    browser.focus_active();
                }
                UiAction::Home => {
                    browser.go_home();
                    ui.sync_to_active(browser);
                    browser.update_history_flags();
                    browser.focus_active();
                }
                UiAction::SelectEngine(engine) => {
                    let was_editing = ui.editing;
                    browser.set_engine(engine);
                    config::save_engine(engine);
                    ui.on_engine_changed(browser, false);
                    if was_editing {
                        browser.focus_parent_active();
                    } else {
                        browser.focus_active();
                    }
                }
                UiAction::FocusContent => {
                    ui.editing = false;
                    browser.focus_active();
                }
                UiAction::FocusOmnibox => {
                    browser.focus_parent_active();
                }
            }
        }
    }

    fn handle_browser_event(&mut self, event: BrowserEvent) {
        let Self {
            gl_window,
            browser: browser_opt,
            ui,
            proxy,
            exit_requested,
            ..
        } = self;
        let Some(browser) = browser_opt.as_mut() else {
            return;
        };

        match event {
            BrowserEvent::Navigation { tab, url } => {
                browser.mark_navigation(tab, &url);
                if browser.active_id() == Some(tab) {
                    browser.update_history_flags();
                    if !ui.editing {
                        ui.omnibox = browser.active_display_url();
                    }
                }
            }
            BrowserEvent::LoadFinished { tab, url } => {
                browser.mark_loaded(tab, &url);
                if browser.active_id() == Some(tab) {
                    browser.update_history_flags();
                }
            }
            BrowserEvent::StartLoaded { tab } => {
                browser.mark_start_loaded(tab);
                if browser.active_id() == Some(tab) {
                    browser.update_history_flags();
                    if !ui.editing {
                        ui.omnibox.clear();
                    }
                    // WebView2 may grab keyboard focus while loading the local
                    // page. Keep typing in the address bar while it is active.
                    if ui.editing {
                        browser.focus_parent_active();
                        ui.focus_request = true;
                    }
                }
            }
            BrowserEvent::Title { tab, title } => {
                if browser.index_of(tab).is_some() {
                    let title = clean_title(&title);
                    browser.set_title(tab, &title);
                }
            }
            BrowserEvent::NewWindow { url } => {
                // Only open regular web pages in a new tab; never local files
                // or custom protocols requested by a page.
                let lower = url.trim().to_ascii_lowercase();
                let is_web = lower.starts_with("http://") || lower.starts_with("https://");
                if is_web {
                    if let Some(gl_window) = gl_window.as_ref() {
                        let window = gl_window.window();
                        match browser.create_tab(window, Some(url), proxy, true) {
                            Ok(_) => {
                                ui.sync_to_active(browser);
                                browser.sync_layout(window, ui.chrome_height());
                            }
                            Err(error) => eprintln!("{error}"),
                        }
                    }
                }
            }
            BrowserEvent::Shortcut { tab, key } => {
                if browser.active_id() != Some(tab) {
                    return;
                }
                match key.as_str() {
                    "l" => {
                        ui.focus_omnibox(browser);
                        browser.focus_parent_active();
                    }
                    "t" => {
                        if let Some(gl_window) = gl_window.as_ref() {
                            let window = gl_window.window();
                            if browser.create_tab(window, None, proxy, false).is_ok() {
                                ui.begin_new_tab(browser);
                                browser.focus_parent_active();
                                browser.sync_layout(window, ui.chrome_height());
                            }
                        }
                    }
                    "w" => {
                        let index = browser.active;
                        if !browser.close_tab(index) {
                            *exit_requested = true;
                        } else {
                            ui.sync_to_active(browser);
                            browser.update_history_flags();
                            browser.focus_active();
                        }
                    }
                    "r" => {
                        ui.sync_to_active(browser);
                        browser.reload_active();
                        browser.focus_active();
                    }
                    _ => {}
                }
            }
            BrowserEvent::BlurChrome { tab } => {
                if browser.active_id() == Some(tab) {
                    ui.on_blur_from_page(browser);
                }
            }
            BrowserEvent::SelectEngine { engine } => {
                if browser.engine != engine {
                    browser.set_engine(engine);
                    config::save_engine(engine);
                    ui.on_engine_changed(browser, true);
                    browser.focus_active();
                }
            }
        }
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gl_window.is_some() {
            return;
        }

        let gl_window = match unsafe { GlWindow::new(event_loop) } {
            Ok(window) => window,
            Err(error) => fatal(&error),
        };
        let gl = Arc::new(unsafe {
            glow::Context::from_loader_function(|symbol| {
                let c_string = std::ffi::CString::new(symbol)
                    .expect("OpenGL symbol names never contain NUL bytes");
                gl_window.get_proc_address(&c_string)
            })
        });
        let egui = EguiGlow::new(event_loop, gl.clone(), None, None, true);
        ui::configure_context(&egui.egui_ctx);
        let proxy = self.proxy.clone();
        egui.egui_ctx
            .set_request_repaint_callback(move |info| {
                let _ = proxy.send_event(UserEvent::Repaint(info.delay));
            });

        let engine = config::load_engine();
        let browser = match Browser::new(gl_window.window(), engine, self.proxy.clone()) {
            Ok(browser) => browser,
            Err(error) => fatal(&format!(
                "No se pudo iniciar el motor web (WebView2): {error}"
            )),
        };
        self.last_title = browser.window_title();
        self.ui.begin_new_tab(&browser);

        self.gl_window = Some(gl_window);
        self.gl = Some(gl);
        self.egui = Some(egui);
        self.browser = Some(browser);

        if let Some(gl_window) = self.gl_window.as_ref() {
            let window = gl_window.window();
            gl_window.window().set_title(&self.last_title);
            window.set_visible(true);
            window.request_redraw();
        }
        // Make sure the first WebView sits below the full chrome.
        if let (Some(gl_window), Some(browser)) = (self.gl_window.as_ref(), self.browser.as_mut()) {
            browser.sync_layout(gl_window.window(), self.ui.chrome_height());
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _window_id: WindowId, event: WindowEvent) {
        match &event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                return;
            }
            WindowEvent::RedrawRequested => {
                self.redraw();
                if self.exit_requested {
                    event_loop.exit();
                }
                return;
            }
            WindowEvent::Resized(size) => {
                if let Some(gl_window) = self.gl_window.as_ref() {
                    gl_window.resize(*size);
                    gl_window.window().request_redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(gl_window) = self.gl_window.as_ref() {
                    gl_window.window().request_redraw();
                }
            }
            _ => {}
        }

        if let (Some(egui), Some(gl_window)) = (self.egui.as_mut(), self.gl_window.as_ref()) {
            let window = gl_window.window();
            let response = egui.on_window_event(window, &event);
            if response.repaint {
                window.request_redraw();
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Repaint(delay) => {
                if delay.is_zero() {
                    if let Some(gl_window) = self.gl_window.as_ref() {
                        gl_window.window().request_redraw();
                    }
                } else {
                    let deadline = Instant::now() + delay;
                    self.repaint_deadline = Some(match self.repaint_deadline {
                        Some(previous) => previous.min(deadline),
                        None => deadline,
                    });
                }
            }
            UserEvent::Browser(event) => {
                self.handle_browser_event(event);
                self.sync_window_title();
                if let Some(gl_window) = self.gl_window.as_ref() {
                    gl_window.window().request_redraw();
                }
                if self.exit_requested {
                    event_loop.exit();
                }
            }
        }
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            if let Some(deadline) = self.repaint_deadline {
                if Instant::now() >= deadline {
                    self.repaint_deadline = None;
                    if let Some(gl_window) = self.gl_window.as_ref() {
                        gl_window.window().request_redraw();
                    }
                }
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.exit_requested {
            event_loop.exit();
            return;
        }
        match self.repaint_deadline {
            Some(deadline) if Instant::now() >= deadline => {
                self.repaint_deadline = None;
                if let Some(gl_window) = self.gl_window.as_ref() {
                    gl_window.window().request_redraw();
                }
                event_loop.set_control_flow(ControlFlow::Wait);
            }
            Some(deadline) => event_loop.set_control_flow(ControlFlow::WaitUntil(deadline)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.browser = None;
        if let Some(egui) = self.egui.as_mut() {
            egui.destroy();
        }
    }
}

// ── Window icon ──────────────────────────────────────────────────────────────

fn make_app_icon() -> Option<Icon> {
    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let half = 32.0_f32;
            let radius = 14.0_f32;
            let qx = (fx - half).abs() - (half - radius);
            let qy = (fy - half).abs() - (half - radius);
            let distance =
                (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - radius;
            let coverage = (0.75 - distance).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }

            let t = ((fx + fy) / 128.0).clamp(0.0, 1.0);
            let mut r = 244.0 - 26.0 * t;
            let mut g = 137.0 - 52.0 * t;
            let mut b = 99.0 - 54.0 * t;

            let in_left = (fx - 21.0).abs() <= 3.2 && (17.0..=47.0).contains(&fy);
            let in_right = (fx - 43.0).abs() <= 3.2 && (17.0..=47.0).contains(&fy);
            let (ax, ay, bx, by) = (21.0_f32, 19.0_f32, 43.0_f32, 45.0_f32);
            let (px, py) = (fx - ax, fy - ay);
            let (dx, dy) = (bx - ax, by - ay);
            let u = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            let (cx, cy) = (ax + dx * u, ay + dy * u);
            let in_diagonal = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt() <= 3.4;
            if in_left || in_right || in_diagonal {
                r = 255.0;
                g = 255.0;
                b = 255.0;
            }

            let index = (y * size + x) * 4;
            rgba[index] = r as u8;
            rgba[index + 1] = g as u8;
            rgba[index + 2] = b as u8;
            rgba[index + 3] = (coverage * 255.0) as u8;
        }
    }
    Icon::from_rgba(rgba, size as u32, size as u32).ok()
}

fn fatal(message: &str) -> ! {
    eprintln!("nucleo: {message}");
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let directory = base.join("Nucleo");
    let _ = std::fs::create_dir_all(&directory);
    let _ = std::fs::write(directory.join("nucleo.log"), format!("{message}\n"));
    std::process::exit(1);
}

fn main() {
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .expect("no se pudo crear el bucle de eventos");
    let proxy = event_loop.create_proxy();
    let mut app = App::new(proxy);
    if let Err(error) = event_loop.run_app(&mut app) {
        fatal(&format!("Error del bucle de eventos: {error}"));
    }
}
