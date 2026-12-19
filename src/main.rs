#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod account;
mod adblock;
mod ai;
mod base64;
mod bookmarks;
mod browser;
mod config;
mod crypt;
mod dialogs;
mod downloads;
mod engines;
mod extensions;
mod history;
mod http;
mod i18n;
mod json;
mod overlay;
mod pages;
mod searches;
mod sqlite;
mod start_page;
mod sync;
mod theme;
mod ui;
mod vault;

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui_glow::winit::EguiGlow;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::raw_window_handle::HasWindowHandle;
use winit::window::{Icon, Theme, Window, WindowId};

use browser::{BASE_CHROME_HEIGHT, Browser, BrowserEvent, NewTabContent, TabKind};
use history::is_web_url;
use pages::{InternalPage, SettingsTab};
use ui::{UiAction, UiState};

/// Events delivered to the winit loop from egui and from WebView2 callbacks.
#[derive(Debug)]
pub enum UserEvent {
    /// egui wants a repaint, either now (zero) or after a delay.
    Repaint(Duration),
    /// Something happened inside a WebView.
    Browser(BrowserEvent),
    /// Google autocomplete results for the address bar.
    Suggestions { query: String, items: Vec<String> },
    /// A new text fragment arrived from the Assistant's streaming response.
    AssistantDelta { id: u64, delta: String },
    /// The Assistant's AI request finished (or failed).
    AssistantFinished { id: u64, result: Result<String, String> },
    /// The Assistant's page extraction or AI request timed out.
    AssistantTimeout { id: u64 },
}

struct PendingAssistant {
    id: u64,
    task: ai::Task,
    question: String,
    /// Last time a stream fragment arrived; the watchdog uses it to allow
    /// long answers while still catching a stalled request.
    activity: Arc<Mutex<Instant>>,
    done: Arc<AtomicBool>,
}

/// One Assistant request handled by the persistent AI worker thread. Keeping
/// all requests on the same thread lets WinHTTP reuse its pooled TCP/TLS
/// connection between calls.
struct AiJob {
    id: u64,
    settings: ai::AiSettings,
    system: String,
    messages: Vec<(String, String)>,
    language: crate::i18n::Language,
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
                configs.next().expect("No OpenGL configuration available")
            })
            .map_err(|error| format!("Could not start OpenGL: {error}"))?;
        let gl_display = gl_config.display();

        let raw_handle = window
            .as_ref()
            .map(|w| w.window_handle().map(|h| h.as_raw()))
            .transpose()
            .map_err(|error| format!("Could not get the window: {error}"))?;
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
        .map_err(|error| format!("Could not create the OpenGL context: {error}"))?;

        let window = match window.take() {
            Some(window) => window,
            None => glutin_winit::finalize_window(event_loop, attributes, &gl_config)
                .map_err(|error| format!("Could not create the window: {error}"))?,
        };

        let (width, height): (u32, u32) = window.inner_size().into();
        let surface_attributes =
            glutin::surface::SurfaceAttributesBuilder::<glutin::surface::WindowSurface>::new()
                .build(
                    window
                        .window_handle()
                        .map_err(|error| format!("Could not get the window: {error}"))?
                        .as_raw(),
                    NonZeroU32::new(width).unwrap_or(NonZeroU32::MIN),
                    NonZeroU32::new(height).unwrap_or(NonZeroU32::MIN),
                );
        let gl_surface = unsafe { gl_display.create_window_surface(&gl_config, &surface_attributes) }
            .map_err(|error| format!("Could not create the OpenGL surface: {error}"))?;
        let gl_context = not_current
            .make_current(&gl_surface)
            .map_err(|error| format!("Could not enable OpenGL: {error}"))?;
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
    exit_requested: bool,
    pending_assistant: Option<PendingAssistant>,
    next_assistant_id: u64,
    ai_tx: std::sync::mpsc::Sender<AiJob>,
}

impl App {
    fn new(proxy: EventLoopProxy<UserEvent>) -> Self {
        let (ai_tx, ai_rx) = std::sync::mpsc::channel::<AiJob>();
        let worker_proxy = proxy.clone();
        std::thread::spawn(move || {
            while let Ok(job) = ai_rx.recv() {
                let id = job.id;
                let result = ai::chat_stream(
                    &job.settings,
                    &job.system,
                    &job.messages,
                    job.language,
                    |delta| {
                        let _ = worker_proxy.send_event(UserEvent::AssistantDelta {
                            id,
                            delta: delta.to_string(),
                        });
                    },
                );
                let _ = worker_proxy.send_event(UserEvent::AssistantFinished { id, result });
            }
        });
        Self {
            proxy,
            gl_window: None,
            gl: None,
            egui: None,
            browser: None,
            ui: UiState::new(),
            repaint_deadline: None,
            exit_requested: false,
            pending_assistant: None,
            next_assistant_id: 1,
            ai_tx,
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
            browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());

            let mut actions = Vec::new();
            egui.run(window, |root_ui| {
                actions = ui.draw(root_ui, browser);
            });

            // Paint the Rust chrome with OpenGL. WebView2 is a native child
            // window layered below the chrome area.
            unsafe {
                use glow::HasContext as _;
                gl.clear_color(32.0 / 255.0, 33.0 / 255.0, 36.0 / 255.0, 1.0);
                gl.clear(glow::COLOR_BUFFER_BIT);
            }
            egui.paint(window);
            gl_window.swap_buffers();
            actions
        };

        // Address-bar suggestions: ask Google once the typing pause elapsed.
        if let Some(query) = self.ui.take_google_request() {
            let proxy = self.proxy.clone();
            std::thread::spawn(move || {
                let items = fetch_google_suggestions(&query);
                let _ = proxy.send_event(UserEvent::Suggestions { query, items });
            });
        }

        self.apply_actions(actions);

        let ui_height = match self.browser.as_ref() {
            Some(browser) => self.ui.chrome_height(browser),
            None => BASE_CHROME_HEIGHT,
        };
        let side_panel = self.ui.side_panel_width();
        // Floating menus (suggestions, extensions popup) and the extension
        // action panel live in their own WebView layer above the page.
        let overlay_spec = match self.browser.as_ref() {
            Some(browser) => self.ui.overlay_spec(browser),
            None => None,
        };
        if self.ui.extension_popup.is_some() {
            if let Some(browser) = self.browser.as_mut() {
                if browser.extension_popup_closed() {
                    self.ui.extension_popup = None;
                }
            }
        }
        let mut popup_desired = match (self.ui.extension_popup.as_deref(), self.browser.as_ref()) {
            (Some(id), Some(browser)) => browser
                .extension_popup_url(id)
                .map(|url| (id.to_string(), url)),
            _ => None,
        };
        if self.ui.extension_popup.is_some() && popup_desired.is_none() {
            // The extension no longer exists (or has no action popup).
            self.ui.extension_popup = None;
            popup_desired = None;
        }
        if let (Some(gl_window), Some(browser)) =
            (self.gl_window.as_ref(), self.browser.as_mut())
        {
            let window = gl_window.window();
            browser.sync_layout(window, ui_height, side_panel);
            browser.sync_menu_overlay(window, overlay_spec);
            browser.sync_extension_popup(window, popup_desired);
        }
    }

    fn apply_actions(&mut self, actions: Vec<UiAction>) {
        let Self {
            gl_window,
            browser: browser_opt,
            ui,
            proxy,
            exit_requested,
            pending_assistant,
            next_assistant_id,
            ..
        } = self;
        let Some(gl_window) = gl_window.as_ref() else {
            return;
        };
        let Some(browser) = browser_opt.as_mut() else {
            return;
        };
        let window = gl_window.window();
        // The chrome may have opened or closed the menu or the engine picker
        // during this frame; update the WebView bounds before creating tabs.
        browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());

        for action in actions {
            match action {
                UiAction::Navigate(input) => {
                    ui.close_overlays();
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
                UiAction::NewTab => {
                    ui.close_overlays();
                    browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());
                    match browser.create_tab(window, NewTabContent::Start, proxy, false) {
                        Ok(_) => {
                            ui.begin_new_tab(browser);
                            browser.focus_parent_active();
                        }
                        Err(error) => eprintln!("{error}"),
                    }
                }
                UiAction::OpenInternal(page) => {
                    ui.close_overlays();
                    browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());
                    match browser.create_tab(window, NewTabContent::Internal(page), proxy, true) {
                        Ok(_) => {
                            ui.sync_to_active(browser);
                            browser.update_history_flags();
                            browser.focus_active();
                            browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());
                        }
                        Err(error) => eprintln!("{error}"),
                    }
                }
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
                    ui.close_overlays();
                    browser.back_active();
                    ui.sync_to_active(browser);
                    browser.update_history_flags();
                    browser.focus_active();
                }
                UiAction::Forward => {
                    ui.close_overlays();
                    browser.forward_active();
                    ui.sync_to_active(browser);
                    browser.update_history_flags();
                    browser.focus_active();
                }
                UiAction::Reload => {
                    ui.close_overlays();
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
                    ui.close_overlays();
                    browser.go_home();
                    ui.sync_to_active(browser);
                    browser.update_history_flags();
                    browser.focus_active();
                }
                UiAction::SelectEngine(engine) => {
                    let was_editing = ui.editing;
                    browser.set_engine(engine);
                    config::save(&browser.config());
                    ui.on_engine_changed(browser, false);
                    if was_editing {
                        browser.focus_parent_active();
                    } else {
                        browser.focus_active();
                    }
                }
                UiAction::ToggleAdblock => {
                    let enabled = !browser.adblock_enabled();
                    browser.set_adblock(enabled);
                    config::save(&browser.config());
                }
                UiAction::RefreshExtensions => browser.refresh_extensions(),
                UiAction::AssistantTask { task, question } => {
                    let id = *next_assistant_id;
                    *next_assistant_id += 1;
                    let activity = Arc::new(Mutex::new(Instant::now()));
                    let done = Arc::new(AtomicBool::new(false));
                    *pending_assistant = Some(PendingAssistant {
                        id,
                        task,
                        question,
                        activity: activity.clone(),
                        done: done.clone(),
                    });
                    browser.request_page_context(id);
                    let timeout_proxy = proxy.clone();
                    std::thread::spawn(move || loop {
                        std::thread::sleep(Duration::from_secs(5));
                        if done.load(Ordering::Relaxed) {
                            break;
                        }
                        let idle = activity
                            .lock()
                            .map(|last| last.elapsed())
                            .unwrap_or(Duration::ZERO);
                        if idle >= Duration::from_secs(75) {
                            let _ = timeout_proxy.send_event(UserEvent::AssistantTimeout { id });
                            break;
                        }
                    });
                }
                UiAction::SaveAiKey(key) => {
                    browser.set_ai_key(&key);
                    config::save(&browser.config());
                    ui.on_ai_key_saved();
                }
                UiAction::ClearAiKey => {
                    browser.set_ai_key("");
                    config::save(&browser.config());
                    ui.on_ai_key_removed();
                }
                UiAction::OpenNewTabUrl(url) => {
                    browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());
                    match browser.create_tab(window, NewTabContent::Url(url), proxy, true) {
                        Ok(_) => {
                            ui.sync_to_active(browser);
                            browser.update_history_flags();
                            browser.focus_active();
                            browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());
                        }
                        Err(error) => eprintln!("{error}"),
                    }
                }
                UiAction::RefreshAccount => browser.refresh_google_account(),
                UiAction::GoogleSignIn => {
                    ui.close_overlays();
                    browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());
                    match browser.create_tab(
                        window,
                        NewTabContent::Url(crate::account::GOOGLE_SIGN_IN_URL.to_string()),
                        proxy,
                        true,
                    ) {
                        Ok(_) => {
                            ui.sync_to_active(browser);
                            browser.update_history_flags();
                            browser.focus_active();
                            browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());
                        }
                        Err(error) => eprintln!("{error}"),
                    }
                }
                UiAction::OpenAccountPage => {
                    ui.close_overlays();
                    browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());
                    match browser.create_tab(
                        window,
                        NewTabContent::Url(crate::account::GOOGLE_ACCOUNT_URL.to_string()),
                        proxy,
                        true,
                    ) {
                        Ok(_) => {
                            ui.sync_to_active(browser);
                            browser.update_history_flags();
                            browser.focus_active();
                            browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());
                        }
                        Err(error) => eprintln!("{error}"),
                    }
                }
                UiAction::GoogleLogout => {
                    browser.google_logout();
                    browser.refresh_google_account();
                }
                UiAction::OpenExtension { id, popup_only } => {
                    let popup_url = if popup_only {
                        browser.extension_popup_url(&id)
                    } else {
                        None
                    };
                    if let Some(_url) = popup_url {
                        // Show the extension's own action popup in the small
                        // anchored panel, like Chrome and Brave do.
                        ui.close_overlays();
                        ui.extension_popup = Some(id.clone());
                    } else if let Some(url) = browser.extension_url(&id, popup_only) {
                        ui.close_overlays();
                        browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());
                        match browser.create_tab(window, NewTabContent::Url(url), proxy, true) {
                            Ok(_) => {
                                ui.sync_to_active(browser);
                                browser.update_history_flags();
                                browser.focus_active();
                                browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());
                            }
                            Err(error) => eprintln!("{error}"),
                        }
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
        if let BrowserEvent::PageContext {
            id,
            title,
            url,
            selection,
            text,
        } = event
        {
            self.on_page_context(id, title, url, selection, text);
            return;
        }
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

        let on_internal = |browser: &Browser, kind: TabKind| {
            browser
                .active_tab()
                .map(|tab| tab.kind == kind)
                .unwrap_or(false)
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
            BrowserEvent::LocalLoaded { tab } => {
                browser.mark_local_loaded(tab);
                if browser.active_id() == Some(tab) {
                    browser.update_history_flags();
                    if !ui.editing {
                        ui.omnibox = browser.active_display_url();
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
                    browser.set_title(tab, &title);
                }
            }
            BrowserEvent::NewWindow { url } => {
                // Only open regular web pages in a new tab; never local files
                // or custom protocols requested by a page.
                if is_web_url(&url) {
                    if let Some(gl_window) = gl_window.as_ref() {
                        let window = gl_window.window();
                        ui.extension_popup = None;
                        match browser.create_tab(window, NewTabContent::Url(url), proxy, true) {
                            Ok(_) => {
                                ui.sync_to_active(browser);
                                browser.update_history_flags();
                                browser.sync_layout(
                                    window,
                                    ui.chrome_height(browser),
                                    ui.side_panel_width(),
                                );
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
                    "t" | "h" | "j" => {
                        if let Some(gl_window) = gl_window.as_ref() {
                            let window = gl_window.window();
                            let content = match key.as_str() {
                                "h" => NewTabContent::Internal(InternalPage::History),
                                "j" => NewTabContent::Internal(InternalPage::Downloads),
                                _ => NewTabContent::Start,
                            };
                            ui.close_overlays();
                            browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());
                            if browser.create_tab(window, content, proxy, true).is_ok() {
                                if key == "t" {
                                    ui.begin_new_tab(browser);
                                    browser.focus_parent_active();
                                } else {
                                    ui.sync_to_active(browser);
                                    browser.focus_active();
                                }
                                browser.update_history_flags();
                                browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());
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
                    config::save(&browser.config());
                    ui.on_engine_changed(browser, true);
                    browser.focus_active();
                }
            }
            BrowserEvent::SetLanguage { language } => {
                if browser.language != language {
                    browser.set_language(language);
                    config::save(&browser.config());
                    ui.editing = false;
                    ui.close_overlays();
                    ui.sync_to_active(browser);
                    browser.update_history_flags();
                    browser.focus_active();
                }
            }
            BrowserEvent::SetHardwareAcceleration { enabled } => {
                if browser.hardware_acceleration() != enabled {
                    browser.set_hardware_acceleration(enabled);
                    config::save(&browser.config());
                    if !ui.editing && on_internal(browser, TabKind::Settings) {
                        browser.focus_active();
                    }
                }
            }
            BrowserEvent::SetAdblock { enabled } => {
                if browser.adblock_enabled() != enabled {
                    browser.set_adblock(enabled);
                    config::save(&browser.config());
                }
                if !ui.editing
                    && (on_internal(browser, TabKind::Settings) || on_internal(browser, TabKind::Start))
                {
                    browser.focus_active();
                }
            }
            BrowserEvent::SetPageTheme { theme } => {
                if browser.page_theme() != theme {
                    browser.set_page_theme(theme);
                    config::save(&browser.config());
                }
                if !ui.editing && on_internal(browser, TabKind::Settings) {
                    browser.focus_active();
                }
            }
            BrowserEvent::VaultDeleteLogin { id } => {
                browser.delete_vault_login(id);
                if !ui.editing && on_internal(browser, TabKind::Settings) {
                    browser.focus_active();
                }
            }
            BrowserEvent::VaultDeletePersonal { id } => {
                browser.delete_vault_personal(id);
                if !ui.editing && on_internal(browser, TabKind::Settings) {
                    browser.focus_active();
                }
            }
            BrowserEvent::VaultClear => {
                browser.clear_vault();
                if !ui.editing && on_internal(browser, TabKind::Settings) {
                    browser.focus_active();
                }
            }
            BrowserEvent::SettingsTab { tab } => {
                browser.set_settings_tab(tab);
                if tab == pages::SettingsTab::Extensions || tab == pages::SettingsTab::Vault {
                    browser.refresh_extensions();
                    if !ui.editing && on_internal(browser, TabKind::Settings) {
                        browser.reload_internal(&[TabKind::Settings]);
                        browser.focus_active();
                    }
                }
            }
            BrowserEvent::BackgroundColor { color } => {
                if browser.set_background_color(&color) {
                    config::save(&browser.config());
                    if on_internal(browser, TabKind::Start) && !ui.editing {
                        browser.focus_active();
                    }
                }
            }
            BrowserEvent::BackgroundPhoto => {
                let parent = gl_window.as_ref().and_then(|window| hwnd_of(window.window()));
                if browser.choose_background_image(parent) {
                    config::save(&browser.config());
                }
                if on_internal(browser, TabKind::Start) && !ui.editing {
                    browser.focus_active();
                }
            }
            BrowserEvent::BackgroundReset => {
                browser.reset_background();
                config::save(&browser.config());
                if on_internal(browser, TabKind::Start) && !ui.editing {
                    browser.focus_active();
                }
            }
            BrowserEvent::QuickNote { text } => {
                browser.set_quick_note(&text);
            }
            BrowserEvent::WidgetPrefs { value } => {
                browser.set_widget_prefs(&value);
            }
            BrowserEvent::OpenSettings => {
                if let Some(gl_window) = gl_window.as_ref() {
                    let window = gl_window.window();
                    ui.close_overlays();
                    browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());
                    if browser
                        .create_tab(window, NewTabContent::Internal(InternalPage::Settings), proxy, true)
                        .is_ok()
                    {
                        ui.sync_to_active(browser);
                        browser.update_history_flags();
                        browser.focus_active();
                        browser.sync_layout(window, ui.chrome_height(browser), ui.side_panel_width());
                    }
                }
            }
            BrowserEvent::Sync { target } => {
                browser.sync(&target);
                if on_internal(browser, TabKind::Settings) && !ui.editing {
                    browser.focus_active();
                }
            }
            BrowserEvent::ImportPasswordsCsv => {
                let parent = gl_window.as_ref().and_then(|window| hwnd_of(window.window()));
                browser.import_passwords_csv(parent);
                if on_internal(browser, TabKind::Settings) && !ui.editing {
                    browser.focus_active();
                }
            }
            BrowserEvent::ImportSessionsJson => {
                let parent = gl_window.as_ref().and_then(|window| hwnd_of(window.window()));
                browser.import_sessions_json(parent);
                if on_internal(browser, TabKind::Settings) && !ui.editing {
                    browser.focus_active();
                }
            }
            BrowserEvent::StoreInstall { id } => {
                browser.store_install_from_page(&id);
            }
            BrowserEvent::StoreRemove { id } => {
                // "Remove from Chrome/Edge" on a store page opens Núcleo's own
                // uninstall confirmation in the extensions popup.
                if let Some(candidate) = browser.store_candidate() {
                    if candidate.id.eq_ignore_ascii_case(id.trim())
                        && browser
                            .extensions_snapshot()
                            .iter()
                            .any(|ext| ext.id == candidate.id)
                    {
                        ui.editing = false;
                        ui.omnibox = browser.active_display_url();
                        ui.focus_request = false;
                        ui.select_all = false;
                        ui.menu_open = false;
                        ui.assistant_open = false;
                        ui.extension_popup = None;
                        ui.extensions_open = true;
                        ui.ext_confirm = Some(candidate.id);
                        browser.refresh_extensions();
                        browser.focus_parent_active();
                    }
                }
            }
            BrowserEvent::StoreInstallReady { id, result } => {
                browser.finish_store_install(&id, result);
            }
            BrowserEvent::Overlay(_) | BrowserEvent::ExtPopup { .. } | BrowserEvent::PageContext { .. } => {}
            BrowserEvent::ExtensionAddFolder => {
                let parent = gl_window.as_ref().and_then(|window| hwnd_of(window.window()));
                browser.add_extension_folder(parent);
                if on_internal(browser, TabKind::Settings) && !ui.editing {
                    browser.focus_active();
                }
            }
            BrowserEvent::ExtensionAddCrx => {
                let parent = gl_window.as_ref().and_then(|window| hwnd_of(window.window()));
                browser.add_extension_crx(parent);
                if on_internal(browser, TabKind::Settings) && !ui.editing {
                    browser.focus_active();
                }
            }
            BrowserEvent::ExtensionToggle { id, enabled } => {
                browser.toggle_extension(&id, enabled);
                if on_internal(browser, TabKind::Settings) && !ui.editing {
                    browser.focus_active();
                }
            }
            BrowserEvent::ExtensionRemove { id } => {
                browser.remove_extension(&id);
                config::save(&browser.config());
                ui.sync_to_active(browser);
                browser.update_history_flags();
                if on_internal(browser, TabKind::Settings) && !ui.editing {
                    browser.focus_active();
                }
            }
            BrowserEvent::OpenUrl { url } => {
                if is_web_url(&url) {
                    ui.close_overlays();
                    ui.editing = false;
                    browser.navigate_active(&url);
                    browser.update_history_flags();
                    browser.focus_active();
                    ui.omnibox = browser.active_display_url();
                }
            }
            BrowserEvent::HistoryDelete { url } => {
                browser.delete_history(&url);
                if !ui.editing && on_internal(browser, TabKind::History) {
                    browser.focus_active();
                }
            }
            BrowserEvent::HistoryClear => {
                browser.clear_history();
                if !ui.editing && on_internal(browser, TabKind::History) {
                    browser.focus_active();
                }
            }
            BrowserEvent::DownloadOpen { id } => {
                if let Err(error) = browser.open_download(id) {
                    eprintln!("download: {error}");
                }
            }
            BrowserEvent::DownloadShow { id } => {
                if let Err(error) = browser.show_download(id) {
                    eprintln!("download: {error}");
                }
            }
            BrowserEvent::DownloadRemove { id } => {
                browser.remove_download(id);
                if !ui.editing && on_internal(browser, TabKind::Downloads) {
                    browser.focus_active();
                }
            }
            BrowserEvent::DownloadsClear => {
                browser.clear_downloads();
                if !ui.editing && on_internal(browser, TabKind::Downloads) {
                    browser.focus_active();
                }
            }
            BrowserEvent::DownloadStarted { url, path } => {
                browser.download_started(&url, &path);
                if !ui.editing && on_internal(browser, TabKind::Downloads) {
                    browser.focus_active();
                }
            }
            BrowserEvent::DownloadFinished { url, path, success } => {
                browser.download_finished(&url, path.as_deref(), success);
                if !ui.editing && on_internal(browser, TabKind::Downloads) {
                    browser.focus_active();
                }
            }
        }
    }

    // ── Floating overlay layer events (suggestions and extensions popup) ──────

    fn handle_overlay_event(&mut self, message: String) {
        let Some(body) = message.strip_prefix("overlay:") else {
            return;
        };
        if body == "ready" {
            if let Some(browser) = self.browser.as_mut() {
                browser.mark_overlay_ready();
            }
            return;
        }
        if let Some(height) = body.strip_prefix("height:") {
            if let (Some(browser), Ok(height)) = (self.browser.as_mut(), height.parse::<f32>()) {
                browser.set_overlay_height(height);
            }
            return;
        }
        if let Some(index) = body.strip_prefix("hover:").and_then(|value| value.parse::<usize>().ok()) {
            if let Some(browser) = self.browser.as_ref() {
                self.ui.set_suggest_hover(browser, index);
            }
            return;
        }
        if let Some(index) = body.strip_prefix("pick:").and_then(|value| value.parse::<usize>().ok()) {
            let target = match self.browser.as_ref() {
                Some(browser) => self.ui.pick_suggestion(browser, index),
                None => None,
            };
            if let Some(target) = target {
                self.apply_actions(vec![UiAction::Navigate(target)]);
            }
            return;
        }
        if body == "escape" {
            if self.ui.extensions_open {
                if self.ui.ext_confirm.is_some() {
                    self.ui.ext_confirm = None;
                } else {
                    self.ui.extensions_open = false;
                    self.ui.ext_confirm = None;
                    if let Some(browser) = self.browser.as_ref() {
                        browser.focus_active();
                    }
                }
            } else {
                self.ui.close_overlays();
            }
            if let Some(browser) = self.browser.as_ref() {
                browser.focus_active();
            }
            return;
        }
        if body == "ext-close" {
            self.ui.extensions_open = false;
            self.ui.ext_confirm = None;
            if let Some(browser) = self.browser.as_ref() {
                browser.focus_active();
            }
            return;
        }
        if body == "ext-manage" {
            self.open_extensions_settings();
            return;
        }
        if body == "ext-remove-cancel" {
            self.ui.ext_confirm = None;
            return;
        }
        if let Some(id) = body.strip_prefix("ext-remove-confirm:") {
            self.confirm_remove_extension(id);
            return;
        }
        if let Some(id) = body.strip_prefix("ext-remove:") {
            self.ui.ext_confirm = Some(id.to_string());
            return;
        }
        if let Some(id) = body.strip_prefix("ext-open:") {
            self.open_extension_action(id);
            return;
        }
        if let Some(id) = body.strip_prefix("ext-config:") {
            self.apply_actions(vec![UiAction::OpenExtension {
                id: id.to_string(),
                popup_only: false,
            }]);
            return;
        }
        if let Some(value) = body.strip_prefix("ext-pin:") {
            if let Some((id, flag)) = value.rsplit_once(':') {
                if let Some(browser) = self.browser.as_mut() {
                    if browser.pin_extension(id, flag == "1") {
                        config::save(&browser.config());
                    }
                }
            }
            return;
        }
        if let Some(id) = body.strip_prefix("ext-install:") {
            let Some(candidate) = self.browser.as_ref().and_then(|browser| browser.store_candidate())
            else {
                return;
            };
            if candidate.id.eq_ignore_ascii_case(id.trim()) {
                if let Some(browser) = self.browser.as_mut() {
                    browser.start_store_install(candidate.store, &candidate.id);
                }
            }
        }
    }

    /// The extension action panel reported its size, Escape or focus loss.
    fn handle_ext_popup_message(&mut self, message: String) {
        let Some(browser) = self.browser.as_mut() else {
            return;
        };
        if let Some(size) = message.strip_prefix("extpopup:size:") {
            if let Some((width, height)) = size.split_once(':') {
                if let (Ok(width), Ok(height)) = (width.parse::<f32>(), height.parse::<f32>()) {
                    browser.set_ext_popup_size(width, height);
                }
            }
        } else if message == "extpopup:close" {
            self.ui.extension_popup = None;
            browser.hide_extension_popup();
            browser.focus_active();
        } else if message == "extpopup:blur" && self.ui.extension_popup.is_some() {
            self.ui.extension_popup = None;
            browser.hide_extension_popup();
        }
    }

    /// Open the extension's action popup in the anchored panel, or fall back
    /// to opening its options page in a tab.
    fn open_extension_action(&mut self, id: &str) {
        let has_popup = self
            .browser
            .as_ref()
            .and_then(|browser| browser.extension_popup_url(id))
            .is_some();
        if has_popup {
            self.ui.extensions_open = false;
            self.ui.ext_confirm = None;
            self.ui.menu_open = false;
            self.ui.assistant_open = false;
            self.ui.editing = false;
            self.ui.omnibox = self
                .browser
                .as_ref()
                .map(|browser| browser.active_display_url())
                .unwrap_or_default();
            self.ui.focus_request = false;
            self.ui.select_all = false;
            self.ui.extension_popup = Some(id.to_string());
        } else {
            self.apply_actions(vec![UiAction::OpenExtension {
                id: id.to_string(),
                popup_only: false,
            }]);
        }
    }

    fn open_extensions_settings(&mut self) {
        let proxy = self.proxy.clone();
        let Some(gl_window) = self.gl_window.as_ref() else {
            return;
        };
        let window = gl_window.window();
        let Some(browser) = self.browser.as_mut() else {
            return;
        };
        self.ui.close_overlays();
        browser.set_settings_tab(SettingsTab::Extensions);
        browser.refresh_extensions();
        if let Some(index) = browser
            .tabs
            .iter()
            .position(|tab| tab.kind == TabKind::Settings)
        {
            browser.select_tab(index);
            browser.sync_layout(window, self.ui.chrome_height(browser), self.ui.side_panel_width());
            browser.reload_internal(&[TabKind::Settings]);
            self.ui.sync_to_active(browser);
            browser.update_history_flags();
            browser.focus_active();
        } else {
            browser.sync_layout(window, self.ui.chrome_height(browser), self.ui.side_panel_width());
            match browser.create_tab(
                window,
                NewTabContent::Internal(InternalPage::Settings),
                &proxy,
                true,
            ) {
                Ok(_) => {
                    self.ui.sync_to_active(browser);
                    browser.update_history_flags();
                    browser.focus_active();
                    browser.sync_layout(
                        window,
                        self.ui.chrome_height(browser),
                        self.ui.side_panel_width(),
                    );
                }
                Err(error) => eprintln!("{error}"),
            }
        }
    }

    /// Uninstall an extension after the user confirmed it. The extensions
    /// popup stays open so the updated list and notice are visible.
    fn confirm_remove_extension(&mut self, id: &str) {
        let Some(gl_window) = self.gl_window.as_ref() else {
            return;
        };
        let window = gl_window.window();
        let Some(browser) = self.browser.as_mut() else {
            return;
        };
        let keep_open = self.ui.extensions_open;
        self.ui.ext_confirm = None;
        browser.remove_extension(id);
        config::save(&browser.config());
        self.ui.sync_to_active(browser);
        self.ui.extensions_open = keep_open;
        browser.update_history_flags();
        if browser
            .store_candidate()
            .map(|candidate| candidate.id == id)
            .unwrap_or(false)
        {
            browser.reload_active();
        }
        browser.sync_layout(window, self.ui.chrome_height(browser), self.ui.side_panel_width());
    }

    /// The active page text is ready for the pending Assistant request.
    fn on_page_context(
        &mut self,
        id: u64,
        title: String,
        url: String,
        selection: String,
        text: String,
    ) {
        let Some(pending) = self.pending_assistant.as_ref().filter(|item| item.id == id) else {
            return;
        };
        let task = pending.task;
        let question = pending.question.clone();
        let Some(browser) = self.browser.as_ref() else {
            return;
        };
        let language = browser.language;
        let settings = browser.ai_settings();
        let configured = settings.configured();
        let needs_page = matches!(task, ai::Task::Summarize | ai::Task::KeyPoints | ai::Task::Translate);
        if needs_page && text.trim().is_empty() {
            self.pending_assistant = None;
            self.ui.assistant_pending = false;
            self.ui.assistant_push(
                ui::AssistantRole::Error,
                language.assistant_no_page().to_string(),
                None,
            );
            return;
        }
        if !configured {
            if needs_page && matches!(task, ai::Task::Summarize | ai::Task::KeyPoints) {
                let digest = ai::local_digest(
                    language,
                    &title,
                    &text,
                    task == ai::Task::KeyPoints,
                    &selection,
                );
                self.pending_assistant = None;
                self.ui.assistant_pending = false;
                match digest {
                    Some(summary) => self.ui.assistant_push(
                        ui::AssistantRole::Assistant,
                        summary,
                        Some(language.assistant_local_note().to_string()),
                    ),
                    None => self.ui.assistant_push(
                        ui::AssistantRole::Error,
                        language.assistant_too_short().to_string(),
                        None,
                    ),
                }
            } else {
                self.pending_assistant = None;
                self.ui.assistant_pending = false;
                self.ui.assistant_show_key = true;
                self.ui.focus_assistant_input();
            }
            if let Some(gl_window) = self.gl_window.as_ref() {
                gl_window.window().request_redraw();
            }
            return;
        }
        let history = self.ui.assistant_history();
        let (system, messages) = ai::build_messages(
            language,
            task,
            &title,
            &url,
            &text,
            &selection,
            &question,
            &history,
        );
        let job = AiJob {
            id,
            settings,
            system,
            messages,
            language,
        };
        if self.ai_tx.send(job).is_err() {
            self.pending_assistant = None;
            self.ui.assistant_pending = false;
            self.ui.assistant_stream_error(
                match language {
                    crate::i18n::Language::En => "The AI worker stopped. Restart Núcleo and try again.".to_string(),
                    crate::i18n::Language::Es => "El proceso de IA se detuvo. Reinicia Núcleo e inténtalo de nuevo.".to_string(),
                },
            );
            self.ui.focus_assistant_input();
        }
    }

    fn handle_assistant_delta(&mut self, id: u64, delta: String) {
        let Some(pending) = self.pending_assistant.as_ref().filter(|item| item.id == id) else {
            return;
        };
        if let Ok(mut activity) = pending.activity.lock() {
            *activity = Instant::now();
        }
        let task = pending.task;
        let Some(browser) = self.browser.as_ref() else {
            return;
        };
        let language = browser.language;
        let provider = browser.ai_settings().provider_label();
        let meta = match task {
            ai::Task::Translate => format!("{} · {}", provider, language.assistant_translate()),
            _ => provider,
        };
        self.ui.assistant_stream_delta(&delta, &meta);
    }

    fn handle_assistant_finished(&mut self, id: u64, result: Result<String, String>) {
        let Some(pending) = self.pending_assistant.as_ref().filter(|item| item.id == id) else {
            return;
        };
        let task = pending.task;
        pending.done.store(true, Ordering::Relaxed);
        let Some(browser) = self.browser.as_ref() else {
            return;
        };
        let language = browser.language;
        let provider = browser.ai_settings().provider_label();
        self.pending_assistant = None;
        self.ui.assistant_pending = false;
        match result {
            Ok(answer) => {
                let meta = match task {
                    ai::Task::Translate => {
                        format!("{} · {}", provider, language.assistant_translate())
                    }
                    _ => provider,
                };
                self.ui.assistant_stream_finish(answer, Some(meta));
            }
            Err(error) => {
                self.ui.assistant_stream_error(error);
            }
        }
        self.ui.focus_assistant_input();
    }

    fn handle_assistant_timeout(&mut self, id: u64) {
        if self.pending_assistant.as_ref().map(|item| item.id) != Some(id) {
            return;
        }
        if let Some(pending) = self.pending_assistant.as_ref() {
            pending.done.store(true, Ordering::Relaxed);
        }
        self.pending_assistant = None;
        self.ui.assistant_pending = false;
        let Some(browser) = self.browser.as_ref() else {
            return;
        };
        let language = browser.language;
        self.ui
            .assistant_stream_error(language.assistant_timeout().to_string());
        self.ui.focus_assistant_input();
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

        let config = config::load();
        let browser = match Browser::new(gl_window.window(), config, self.proxy.clone()) {
            Ok(browser) => browser,
            Err(error) => fatal(&format!(
                "Could not start the web engine (WebView2): {error}"
            )),
        };
        self.ui.begin_new_tab(&browser);

        self.gl_window = Some(gl_window);
        self.gl = Some(gl);
        self.egui = Some(egui);
        self.browser = Some(browser);

        if let Some(gl_window) = self.gl_window.as_ref() {
            let window = gl_window.window();
            window.set_visible(true);
            window.request_redraw();
        }
        // Make sure the first WebView sits below the full chrome.
        if let (Some(gl_window), Some(browser)) = (self.gl_window.as_ref(), self.browser.as_mut()) {
            browser.sync_layout(
                gl_window.window(),
                self.ui.chrome_height(browser),
                self.ui.side_panel_width(),
            );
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
            WindowEvent::Focused(focused) => {
                if !*focused {
                    // Moving focus to one of our own WebViews (a page, a floating
                    // menu or an extension panel) is not leaving the window.
                    let inside = self
                        .gl_window
                        .as_ref()
                        .map(|gl_window| crate::browser::focus_inside_window(gl_window.window()))
                        .unwrap_or(false);
                    if !inside {
                        if let Some(browser) = self.browser.as_ref() {
                            self.ui.on_blur_from_page(browser);
                        }
                        if let Some(gl_window) = self.gl_window.as_ref() {
                            gl_window.window().request_redraw();
                        }
                    }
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
                match event {
                    BrowserEvent::Overlay(message) => self.handle_overlay_event(message),
                    BrowserEvent::ExtPopup { message } => self.handle_ext_popup_message(message),
                    other => self.handle_browser_event(other),
                }
                if let Some(gl_window) = self.gl_window.as_ref() {
                    gl_window.window().request_redraw();
                }
                if self.exit_requested {
                    event_loop.exit();
                }
            }
            UserEvent::Suggestions { query, items } => {
                self.ui.on_suggestions(query, items);
                if let Some(gl_window) = self.gl_window.as_ref() {
                    gl_window.window().request_redraw();
                }
            }
            UserEvent::AssistantDelta { id, delta } => {
                self.handle_assistant_delta(id, delta);
                if let Some(gl_window) = self.gl_window.as_ref() {
                    gl_window.window().request_redraw();
                }
            }
            UserEvent::AssistantFinished { id, result } => {
                self.handle_assistant_finished(id, result);
                if let Some(gl_window) = self.gl_window.as_ref() {
                    gl_window.window().request_redraw();
                }
            }
            UserEvent::AssistantTimeout { id } => {
                self.handle_assistant_timeout(id);
                if let Some(gl_window) = self.gl_window.as_ref() {
                    gl_window.window().request_redraw();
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

// ── Window helpers ───────────────────────────────────────────────────────────

/// Fetch search suggestions from Google's Firefox-compatible endpoint:
/// `[["query", "suggestion 1", ...], ...]`.
fn fetch_google_suggestions(query: &str) -> Vec<String> {
    let mut url = String::from("https://suggestqueries.google.com/complete/search?client=firefox&q=");
    for byte in query.trim().as_bytes() {
        let ch = *byte;
        if ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'_' | b'.' | b'~') {
            url.push(ch as char);
        } else {
            url.push_str(&format!("%{ch:02X}"));
        }
    }
    let Ok(bytes) = crate::http::get(&url, 512 * 1024) else {
        return Vec::new();
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return Vec::new();
    };
    let Some(root) = crate::json::parse(&text) else {
        return Vec::new();
    };
    let Some(items) = root
        .as_array()
        .and_then(|array| array.get(1))
        .and_then(crate::json::Json::as_array)
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        if let Some(text) = item.as_str() {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_string());
            }
        }
        if out.len() >= 5 {
            break;
        }
    }
    out
}

fn hwnd_of(window: &Window) -> Option<isize> {
    use winit::raw_window_handle::RawWindowHandle;
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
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
        .expect("could not create the event loop");
    let proxy = event_loop.create_proxy();
    let mut app = App::new(proxy);
    if let Err(error) = event_loop.run_app(&mut app) {
        fatal(&format!("Event loop error: {error}"));
    }
}
