use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use winit::event_loop::EventLoopProxy;
use winit::window::Window;
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::{
    NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows,
};

use crate::UserEvent;
use crate::adblock;
use crate::config::{self, Config};
use crate::downloads::{self, DownloadState, Downloads};
use crate::engines::{EngineId, Target, clean_title, host_title, resolve_target};
use crate::history::{History, is_web_url, now_unix};
use crate::i18n::Language;
use crate::pages::{self, InternalPage};
use crate::start_page::start_page_html;

/// Base height of the Rust-drawn browser chrome (tab strip + navigation bar).
pub const BASE_CHROME_HEIGHT: f32 = 98.0;
/// Height of the inline engine picker when it is open.
pub const ENGINE_ROW_HEIGHT: f32 = 66.0;

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";

const INIT_SCRIPT: &str = r#"
(function () {
  try {
    if (window.top !== window) return;
    window.addEventListener('keydown', function (event) {
      if (!event.ctrlKey || event.altKey || event.metaKey) return;
      var key = (event.key || '').toLowerCase();
      if (key === 't' || key === 'l' || key === 'w' || key === 'r' || key === 'h' || key === 'j') {
        event.preventDefault();
        try { window.ipc.postMessage('shortcut:' + key); } catch (_) {}
      }
    }, true);
    window.addEventListener('pointerdown', function () {
      try { window.ipc.postMessage('blur'); } catch (_) {}
    }, true);
  } catch (_) {}
})();
"#;

/// What a tab shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabKind {
    Start,
    History,
    Downloads,
    Settings,
    Web,
}

impl TabKind {
    pub fn internal(self) -> Option<InternalPage> {
        match self {
            TabKind::History => Some(InternalPage::History),
            TabKind::Downloads => Some(InternalPage::Downloads),
            TabKind::Settings => Some(InternalPage::Settings),
            TabKind::Start | TabKind::Web => None,
        }
    }

    pub fn is_start(self) -> bool {
        matches!(self, TabKind::Start)
    }

    pub fn is_internal(self) -> bool {
        !matches!(self, TabKind::Web)
    }

    pub fn display_url(self) -> Option<&'static str> {
        self.internal().map(InternalPage::url)
    }
}

/// Content for a new tab.
pub enum NewTabContent {
    Start,
    Url(String),
    Internal(InternalPage),
}

/// Events sent from WebView2 callbacks back to the winit event loop.
#[derive(Clone, Debug)]
pub enum BrowserEvent {
    Navigation { tab: u64, url: String },
    LoadFinished { tab: u64, url: String },
    /// A local page (start, history, downloads or settings) finished loading.
    LocalLoaded { tab: u64 },
    Title { tab: u64, title: String },
    NewWindow { url: String },
    Shortcut { tab: u64, key: String },
    BlurChrome { tab: u64 },
    SelectEngine { engine: EngineId },
    SetLanguage { language: Language },
    SetHardwareAcceleration { enabled: bool },
    OpenUrl { url: String },
    HistoryDelete { url: String },
    HistoryClear,
    DownloadOpen { id: u64 },
    DownloadShow { id: u64 },
    DownloadRemove { id: u64 },
    DownloadsClear,
    DownloadStarted { url: String, path: PathBuf },
    DownloadFinished { url: String, path: Option<PathBuf>, success: bool },
}

pub struct Tab {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub kind: TabKind,
    pub loading: bool,
    pub can_back: bool,
    pub can_forward: bool,
    pub webview: WebView,
    /// True after the hidden tab was parked (low memory target + suspend).
    suspended: bool,
    /// A local page changed while the tab was parked; reload it on wake.
    needs_reload: bool,
}

impl Tab {
    pub fn is_start(&self) -> bool {
        self.kind.is_start()
    }

    /// Hide a tab that is no longer active and release its memory: lower the
    /// WebView2 memory target and ask WebView2 to suspend the renderer.
    fn park(&mut self) {
        let _ = self.webview.set_visible(false);
        if self.suspended {
            return;
        }
        set_memory_target(&self.webview, true);
        suspend_webview(&self.webview);
        self.suspended = true;
    }

    /// Bring a parked tab back before it is shown again.
    fn wake(&mut self) {
        if self.suspended {
            resume_webview(&self.webview);
            self.suspended = false;
        }
        set_memory_target(&self.webview, false);
    }
}

/// Extra Chromium switches for WebView2: less background work, one renderer
/// process per site and software rendering when hardware acceleration is off.
fn browser_arguments(hardware_acceleration: bool) -> String {
    let mut args = String::from(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
         --disable-background-networking --disable-component-update --disable-sync \
         --no-first-run --no-default-browser-check --process-per-site",
    );
    if !hardware_acceleration {
        args.push_str(" --disable-gpu");
    }
    args
}

/// Lower the memory target of a hidden tab (WebView2 116 and newer).
fn set_memory_target(webview: &WebView, low: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        ICoreWebView2_19,
    };
    use windows::core::Interface;
    use wry::WebViewExtWindows;

    let raw = webview.webview();
    if let Ok(webview19) = raw.cast::<ICoreWebView2_19>() {
        let level = if low {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        };
        let _ = unsafe { webview19.SetMemoryUsageTargetLevel(level) };
    }
}

/// Ask WebView2 to suspend a hidden tab, which releases renderer memory.
fn suspend_webview(webview: &WebView) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
    use webview2_com::TrySuspendCompletedHandler;
    use windows::core::Interface;
    use wry::WebViewExtWindows;

    let raw = webview.webview();
    if let Ok(webview3) = raw.cast::<ICoreWebView2_3>() {
        let handler = TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
        let _ = unsafe { webview3.TrySuspend(&handler) };
    }
}

/// Resume a suspended tab before it is shown again.
fn resume_webview(webview: &WebView) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
    use windows::core::Interface;
    use wry::WebViewExtWindows;

    let raw = webview.webview();
    if let Ok(webview3) = raw.cast::<ICoreWebView2_3>() {
        let mut suspended = windows::core::BOOL(0);
        if unsafe { webview3.IsSuspended(&mut suspended) }.is_ok() && suspended.as_bool() {
            let _ = unsafe { webview3.Resume() };
        }
    }
}

pub struct Browser {
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub engine: EngineId,
    pub language: Language,
    hardware_acceleration: bool,
    history: History,
    downloads: Downloads,
    blocked: Arc<AtomicU64>,
    ipc_token: String,
    next_id: u64,
    chrome_height: f32,
    right_inset: f32,
    last_rect: Option<Rect>,
    /// Kept alive for as long as the tabs exist; owns WebView2's user data folder.
    web_context: WebContext,
}

impl Browser {
    pub fn new(
        window: &Window,
        config: Config,
        proxy: EventLoopProxy<UserEvent>,
    ) -> Result<Self, String> {
        let data_dir = config::webview_data_dir();
        let _ = std::fs::create_dir_all(&data_dir);
        let mut browser = Self {
            tabs: Vec::new(),
            active: 0,
            engine: config.engine,
            language: config.language,
            hardware_acceleration: config.hardware_acceleration,
            history: History::load(),
            downloads: Downloads::load(),
            blocked: Arc::new(AtomicU64::new(0)),
            ipc_token: session_token(),
            next_id: 1,
            chrome_height: BASE_CHROME_HEIGHT,
            right_inset: 0.0,
            last_rect: None,
            web_context: WebContext::new(Some(data_dir)),
        };
        browser.create_tab(window, NewTabContent::Start, &proxy, false)?;
        Ok(browser)
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    pub fn active_id(&self) -> Option<u64> {
        self.active_tab().map(|tab| tab.id)
    }

    /// Text that belongs in the address bar for the active tab.
    pub fn active_display_url(&self) -> String {
        match self.active_tab() {
            None => String::new(),
            Some(tab) => match tab.kind {
                TabKind::Start => String::new(),
                TabKind::Web => tab.url.clone(),
                kind => kind.display_url().unwrap_or_default().to_string(),
            },
        }
    }

    pub fn hardware_acceleration(&self) -> bool {
        self.hardware_acceleration
    }

    /// Current settings, ready to save with [`config::save`].
    pub fn config(&self) -> Config {
        Config {
            engine: self.engine,
            language: self.language,
            hardware_acceleration: self.hardware_acceleration,
        }
    }

    /// Number of requests blocked by the native ad blocker in this session.
    pub fn blocked_count(&self) -> u64 {
        self.blocked.load(Ordering::Relaxed)
    }

    fn rect_for(window: &Window, chrome_height: f32, right_inset: f32) -> Rect {
        let scale = window.scale_factor() as f64;
        let size = window.inner_size();
        let width = (size.width as f64 / scale).max(1.0);
        let height = (size.height as f64 / scale).max(1.0);
        let top = chrome_height as f64;
        let visible_width = (width - right_inset as f64).max(1.0);
        Rect {
            position: LogicalPosition::new(0.0, top).into(),
            size: LogicalSize::new(visible_width, (height - top).max(1.0)).into(),
        }
    }

    /// Keep every WebView under the Rust chrome, left of the menu panel (when
    /// it is open, the panel occupies a strip on the right) and above the
    /// bottom edge.
    pub fn sync_layout(&mut self, window: &Window, chrome_height: f32, right_inset: f32) {
        self.chrome_height = chrome_height;
        self.right_inset = right_inset;
        let rect = Self::rect_for(window, chrome_height, right_inset);
        if self.last_rect == Some(rect) {
            return;
        }
        self.last_rect = Some(rect);
        for tab in &self.tabs {
            let _ = tab.webview.set_bounds(rect);
        }
    }

    fn html_for_kind(&self, kind: TabKind) -> String {
        let html = match kind {
            TabKind::Start => start_page_html(self.engine, self.language),
            TabKind::History => pages::history_html(self.language, &self.history),
            TabKind::Downloads => pages::downloads_html(self.language, &self.downloads),
            TabKind::Settings => {
                pages::settings_html(self.language, self.hardware_acceleration)
            }
            TabKind::Web => String::new(),
        };
        html.replace("%%IPC_TOKEN%%", &self.ipc_token)
    }

    /// Reload the local pages of the given kinds with fresh HTML.
    fn reload_internal(&mut self, kinds: &[TabKind]) {
        let engine = self.engine;
        let language = self.language;
        let hardware_acceleration = self.hardware_acceleration;
        let token = self.ipc_token.clone();
        for tab in &mut self.tabs {
            if !kinds.contains(&tab.kind) || !tab.kind.is_internal() {
                continue;
            }
            let html = match tab.kind {
                TabKind::Start => start_page_html(engine, language),
                TabKind::History => pages::history_html(language, &self.history),
                TabKind::Downloads => pages::downloads_html(language, &self.downloads),
                TabKind::Settings => pages::settings_html(language, hardware_acceleration),
                TabKind::Web => continue,
            };
            let html = html.replace("%%IPC_TOKEN%%", &token);
            tab.title = match tab.kind {
                TabKind::Start => language.new_tab().to_string(),
                other => other
                    .internal()
                    .map(|page| page.title(language).to_string())
                    .unwrap_or_default(),
            };
            tab.url.clear();
            tab.loading = false;
            if tab.suspended {
                // Loading HTML would resume the parked WebView and undo the
                // RAM saving. Remember the change and load it on wake instead.
                tab.needs_reload = true;
            } else {
                tab.needs_reload = false;
                let _ = tab.webview.load_html(&html);
            }
        }
    }

    /// Resume a parked tab and load any local page that changed while it was
    /// hidden.
    fn wake_tab(&mut self, index: usize) {
        let Some(tab) = self.tabs.get_mut(index) else {
            return;
        };
        tab.wake();
        if !tab.needs_reload {
            return;
        }
        tab.needs_reload = false;
        let kind = tab.kind;
        if !kind.is_internal() {
            return;
        }
        let html = self.html_for_kind(kind);
        if let Some(tab) = self.tabs.get_mut(index) {
            let _ = tab.webview.load_html(&html);
        }
    }

    fn build_webview(
        window: &Window,
        web_context: &mut WebContext,
        id: u64,
        initial_url: Option<&str>,
        initial_html: Option<&str>,
        bounds: Rect,
        proxy: &EventLoopProxy<UserEvent>,
        blocked: Arc<AtomicU64>,
        ipc_token: &str,
        hardware_acceleration: bool,
    ) -> wry::Result<WebView> {
        let p_nav = proxy.clone();
        let p_load = proxy.clone();
        let p_title = proxy.clone();
        let p_new = proxy.clone();
        let p_ipc = proxy.clone();
        let p_dl_start = proxy.clone();
        let p_dl_done = proxy.clone();

        let download_dir = std::env::var_os("NUCLEO_DOWNLOAD_DIR")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);

        let init_script = format!(
            "{INIT_SCRIPT}\n{}\n{}",
            adblock::cosmetic_script(),
            adblock::youtube_script()
        );
        let token_prefix = format!("{ipc_token}|");

        let builder = WebViewBuilder::new_with_web_context(web_context)
            .with_bounds(bounds)
            .with_user_agent(USER_AGENT)
            .with_additional_browser_args(browser_arguments(hardware_acceleration))
            .with_focused(false)
            .with_initialization_script_for_main_only(init_script, true)
            .with_navigation_handler(move |url| {
                let _ = p_nav.send_event(UserEvent::Browser(BrowserEvent::Navigation {
                    tab: id,
                    url,
                }));
                true
            })
            .with_on_page_load_handler(move |event, url| {
                let browser_event = match event {
                    PageLoadEvent::Started => return,
                    PageLoadEvent::Finished => {
                        if is_start_url(&url) {
                            BrowserEvent::LocalLoaded { tab: id }
                        } else {
                            BrowserEvent::LoadFinished { tab: id, url }
                        }
                    }
                };
                let _ = p_load.send_event(UserEvent::Browser(browser_event));
            })
            .with_document_title_changed_handler(move |title| {
                let _ = p_title.send_event(UserEvent::Browser(BrowserEvent::Title {
                    tab: id,
                    title,
                }));
            })
            .with_new_window_req_handler(move |url, _features| {
                let _ = p_new.send_event(UserEvent::Browser(BrowserEvent::NewWindow { url }));
                NewWindowResponse::Deny
            })
            .with_download_started_handler(move |url, path| {
                // Save into the configured folder (only used by tests) and
                // never overwrite an existing file: append " (1)", " (2)"...
                let target = downloads::default_download_path(path, download_dir.as_deref());
                *path = target.clone();
                let _ = p_dl_start.send_event(UserEvent::Browser(BrowserEvent::DownloadStarted {
                    url,
                    path: target,
                }));
                true
            })
            .with_download_completed_handler(move |url, path, success| {
                let _ = p_dl_done.send_event(UserEvent::Browser(BrowserEvent::DownloadFinished {
                    url,
                    path,
                    success,
                }));
            })
            .with_ipc_handler(move |request| {
                let message = request.body().trim();
                let event = if message == "blur" {
                    Some(BrowserEvent::BlurChrome { tab: id })
                } else if let Some(key) = message.strip_prefix("shortcut:") {
                    Some(BrowserEvent::Shortcut {
                        tab: id,
                        key: key.to_string(),
                    })
                } else if let Some(message) = message.strip_prefix(token_prefix.as_str()) {
                    // Privileged actions: only the local pages generated by
                    // Núcleo know the per-session token, so web pages cannot
                    // clear history, open downloads or change settings.
                    if let Some(value) = message.strip_prefix("engine:") {
                        EngineId::from_id(value).map(|engine| BrowserEvent::SelectEngine { engine })
                    } else if let Some(value) = message.strip_prefix("lang:") {
                        Language::from_id(value).map(|language| BrowserEvent::SetLanguage { language })
                    } else if let Some(value) = message.strip_prefix("hwaccel:") {
                        match value {
                            "on" | "1" | "true" => {
                                Some(BrowserEvent::SetHardwareAcceleration { enabled: true })
                            }
                            "off" | "0" | "false" => {
                                Some(BrowserEvent::SetHardwareAcceleration { enabled: false })
                            }
                            _ => None,
                        }
                    } else if message == "history-clear" {
                        Some(BrowserEvent::HistoryClear)
                    } else if let Some(url) = message.strip_prefix("history-delete:") {
                        Some(BrowserEvent::HistoryDelete {
                            url: url.to_string(),
                        })
                    } else if message == "downloads-clear" {
                        Some(BrowserEvent::DownloadsClear)
                    } else if let Some(value) = message.strip_prefix("download-open:") {
                        value
                            .parse::<u64>()
                            .ok()
                            .map(|id| BrowserEvent::DownloadOpen { id })
                    } else if let Some(value) = message.strip_prefix("download-show:") {
                        value
                            .parse::<u64>()
                            .ok()
                            .map(|id| BrowserEvent::DownloadShow { id })
                    } else if let Some(value) = message.strip_prefix("download-remove:") {
                        value
                            .parse::<u64>()
                            .ok()
                            .map(|id| BrowserEvent::DownloadRemove { id })
                    } else if let Some(url) = message.strip_prefix("open:") {
                        Some(BrowserEvent::OpenUrl {
                            url: url.to_string(),
                        })
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(event) = event {
                    let _ = p_ipc.send_event(UserEvent::Browser(event));
                }
            });

        let webview = builder
            .with_html(initial_html.unwrap_or(""))
            .build_as_child(window)?;
        if let Err(error) = adblock::attach(&webview, blocked) {
            eprintln!("adblock: {error}");
        }
        // Navigate only after the blocker is attached, so the first page load
        // is filtered too.
        if let Some(url) = initial_url {
            if let Err(error) = webview.load_url(url) {
                eprintln!("Could not open {url}: {error}");
            }
        }
        Ok(webview)
    }

    /// Create a tab. `NewTabContent::Start` opens the local start page.
    pub fn create_tab(
        &mut self,
        window: &Window,
        content: NewTabContent,
        proxy: &EventLoopProxy<UserEvent>,
        focus_webview: bool,
    ) -> Result<u64, String> {
        let content = match content {
            NewTabContent::Url(url) if url.trim().is_empty() => NewTabContent::Start,
            other => other,
        };
        let id = self.next_id;
        self.next_id += 1;
        let bounds = Self::rect_for(window, self.chrome_height, self.right_inset);
        self.last_rect = Some(bounds);

        let language = self.language;
        let (kind, title, stored_url, loading, initial_url, initial_html) = match content {
            NewTabContent::Start => (
                TabKind::Start,
                language.new_tab().to_string(),
                String::new(),
                false,
                None,
                Some(self.html_for_kind(TabKind::Start)),
            ),
            NewTabContent::Internal(page) => {
                let kind = match page {
                    InternalPage::History => TabKind::History,
                    InternalPage::Downloads => TabKind::Downloads,
                    InternalPage::Settings => TabKind::Settings,
                };
                (
                    kind,
                    page.title(language).to_string(),
                    String::new(),
                    false,
                    None,
                    Some(self.html_for_kind(kind)),
                )
            }
            NewTabContent::Url(url) => {
                let url = url.trim().to_string();
                (
                    TabKind::Web,
                    host_title(&url, language),
                    url.clone(),
                    true,
                    Some(url),
                    None,
                )
            }
        };

        let ipc_token = self.ipc_token.clone();
        let webview = Self::build_webview(
            window,
            &mut self.web_context,
            id,
            initial_url.as_deref(),
            initial_html.as_deref(),
            bounds,
            proxy,
            self.blocked.clone(),
            &ipc_token,
            self.hardware_acceleration,
        )
        .map_err(|error| format!("Could not create the web view: {error}"))?;

        for tab in &mut self.tabs {
            tab.park();
        }

        let _ = webview.set_bounds(bounds);
        let _ = webview.set_visible(true);
        if focus_webview {
            let _ = webview.focus();
        } else {
            let _ = webview.focus_parent();
        }

        self.tabs.push(Tab {
            id,
            title,
            url: stored_url,
            kind,
            loading,
            can_back: false,
            can_forward: false,
            webview,
            suspended: false,
            needs_reload: false,
        });
        self.active = self.tabs.len() - 1;
        Ok(id)
    }

    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == id)
    }

    pub fn select_tab(&mut self, index: usize) {
        if index >= self.tabs.len() || index == self.active {
            return;
        }
        if let Some(old) = self.tabs.get_mut(self.active) {
            old.park();
        }
        self.active = index;
        self.wake_tab(index);
        if let Some(tab) = self.tabs.get_mut(index) {
            if let Some(rect) = self.last_rect {
                let _ = tab.webview.set_bounds(rect);
            }
            let _ = tab.webview.set_visible(true);
        }
    }

    /// Close a tab. Returns `false` when the last tab was closed.
    pub fn close_tab(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() {
            return !self.tabs.is_empty();
        }
        let was_active = index == self.active;
        let tab = self.tabs.remove(index);
        let _ = tab.webview.set_visible(false);
        drop(tab);

        if self.tabs.is_empty() {
            self.active = 0;
            return false;
        }

        if index < self.active {
            self.active -= 1;
        } else if was_active {
            self.active = self.active.min(self.tabs.len() - 1);
        }

        if was_active {
            let active = self.active;
            self.wake_tab(active);
            if let Some(tab) = self.tabs.get_mut(active) {
                if let Some(rect) = self.last_rect {
                    let _ = tab.webview.set_bounds(rect);
                }
                let _ = tab.webview.set_visible(true);
            }
        }
        true
    }

    pub fn focus_active(&self) {
        if let Some(tab) = self.active_tab() {
            let _ = tab.webview.focus();
        }
    }

    pub fn focus_parent_active(&self) {
        if let Some(tab) = self.active_tab() {
            let _ = tab.webview.focus_parent();
        }
    }

    pub fn update_history_flags(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.can_back = tab.webview.can_go_back().unwrap_or(false);
            tab.can_forward = tab.webview.can_go_forward().unwrap_or(false);
        }
    }

    /// Load an internal page in the active tab.
    pub fn open_internal_in_active(&mut self, page: InternalPage) {
        let html = match page {
            InternalPage::History => pages::history_html(self.language, &self.history),
            InternalPage::Downloads => pages::downloads_html(self.language, &self.downloads),
            InternalPage::Settings => {
                pages::settings_html(self.language, self.hardware_acceleration)
            }
        };
        let html = html.replace("%%IPC_TOKEN%%", &self.ipc_token);
        let kind = match page {
            InternalPage::History => TabKind::History,
            InternalPage::Downloads => TabKind::Downloads,
            InternalPage::Settings => TabKind::Settings,
        };
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.kind = kind;
            tab.title = page.title(self.language).to_string();
            tab.url.clear();
            tab.loading = false;
            let _ = tab.webview.load_html(&html);
        }
    }

    /// Navigate the active tab from raw address-bar or page text.
    pub fn navigate_active(&mut self, input: &str) -> bool {
        if let Some(page) = InternalPage::from_input(input) {
            self.open_internal_in_active(page);
            return true;
        }
        match resolve_target(input, self.engine) {
            Target::Start => {
                self.go_home();
                true
            }
            Target::Url(url) => {
                let language = self.language;
                let Some(tab) = self.tabs.get_mut(self.active) else {
                    return false;
                };
                let was_internal = tab.kind.is_internal();
                tab.kind = TabKind::Web;
                tab.url = url.clone();
                if was_internal || tab.title.trim().is_empty() {
                    tab.title = host_title(&url, language);
                }
                tab.loading = true;
                if let Err(error) = tab.webview.load_url(&url) {
                    eprintln!("Could not open {url}: {error}");
                    tab.loading = false;
                    return false;
                }
                true
            }
        }
    }

    pub fn go_home(&mut self) {
        let html = start_page_html(self.engine, self.language).replace("%%IPC_TOKEN%%", &self.ipc_token);
        let title = self.language.new_tab().to_string();
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.kind = TabKind::Start;
            tab.url.clear();
            tab.title = title;
            tab.loading = false;
            let _ = tab.webview.load_html(&html);
        }
    }

    pub fn reload_active(&mut self) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let kind = tab.kind;
        if kind.is_internal() {
            let html = self.html_for_kind(kind);
            if let Some(tab) = self.tabs.get_mut(self.active) {
                tab.loading = false;
                let _ = tab.webview.load_html(&html);
            }
        } else if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.loading = true;
            let _ = tab.webview.reload();
        }
    }

    pub fn stop_active(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            let _ = tab.webview.evaluate_script("window.stop();");
            tab.loading = false;
        }
    }

    pub fn back_active(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            let _ = tab.webview.go_back();
            if !tab.kind.is_internal() {
                tab.loading = true;
            }
        }
    }

    pub fn forward_active(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            let _ = tab.webview.go_forward();
            if !tab.kind.is_internal() {
                tab.loading = true;
            }
        }
    }

    /// Switch the search engine and refresh every start-page tab.
    pub fn set_engine(&mut self, engine: EngineId) {
        if self.engine == engine {
            return;
        }
        self.engine = engine;
        self.reload_internal(&[TabKind::Start]);
    }

    /// Save the hardware acceleration choice. WebView2 reads it when the
    /// browser starts, so the change applies after a restart.
    pub fn set_hardware_acceleration(&mut self, enabled: bool) {
        if self.hardware_acceleration == enabled {
            return;
        }
        self.hardware_acceleration = enabled;
        self.reload_internal(&[TabKind::Settings]);
    }

    /// Switch the interface language and refresh every local page.
    pub fn set_language(&mut self, language: Language) {
        if self.language == language {
            return;
        }
        self.language = language;
        self.reload_internal(&[
            TabKind::Start,
            TabKind::History,
            TabKind::Downloads,
            TabKind::Settings,
        ]);
    }

    pub fn mark_local_loaded(&mut self, id: u64) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            // A web tab first loads an empty document before its real URL;
            // ignore that load so the URL and loading state are kept.
            if !tab.kind.is_internal() {
                return;
            }
            tab.url.clear();
            tab.loading = false;
        }
    }

    pub fn mark_navigation(&mut self, id: u64, url: &str) {
        if is_start_url(url) {
            return;
        }
        let language = self.language;
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            let changed_url = tab.url != url;
            let fresh = tab.kind.is_internal() || tab.title.trim().is_empty() || changed_url;
            tab.kind = TabKind::Web;
            tab.url = url.to_string();
            if fresh {
                tab.title = host_title(url, language);
            }
        }
    }

    pub fn mark_loaded(&mut self, id: u64, url: &str) {
        if is_start_url(url) {
            if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                tab.loading = false;
                if tab.kind.is_internal() {
                    tab.url.clear();
                }
            }
            return;
        }
        let language = self.language;
        let record_title = {
            let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
                return;
            };
            let changed_url = tab.url != url;
            let fresh = tab.kind.is_internal() || tab.title.trim().is_empty() || changed_url;
            tab.kind = TabKind::Web;
            tab.url = url.to_string();
            tab.loading = false;
            if fresh {
                tab.title = host_title(url, language);
            }
            tab.title.clone()
        };
        // Record web visits in history. Re-visits update the timestamp/title.
        self.history.record(url, &record_title, now_unix());
        self.reload_internal(&[TabKind::History]);
    }

    pub fn set_title(&mut self, id: u64, raw_title: &str) {
        let Some(index) = self.index_of(id) else {
            return;
        };
        if self.tabs[index].kind.is_internal() {
            return;
        }
        // Ignore empty titles: keep the host name instead of writing the
        // "New tab" fallback into the tab and history.
        if raw_title.trim().is_empty() {
            return;
        }
        let title = clean_title(raw_title, self.language);
        self.tabs[index].title = title.clone();
        let url = self.tabs[index].url.clone();
        if is_web_url(&url) {
            self.history.update_title(&url, &title);
        }
    }

    // ── History actions ──────────────────────────────────────────────────────
    pub fn delete_history(&mut self, url: &str) -> bool {
        let changed = self.history.remove(url);
        if changed {
            self.reload_internal(&[TabKind::History]);
        }
        changed
    }

    pub fn clear_history(&mut self) -> bool {
        let changed = self.history.clear();
        if changed {
            self.reload_internal(&[TabKind::History]);
        }
        changed
    }

    // ── Download actions ─────────────────────────────────────────────────────
    pub fn download_started(&mut self, url: &str, path: &Path) {
        self.downloads.start(url, path, now_unix());
        self.reload_internal(&[TabKind::Downloads]);
    }

    pub fn download_finished(&mut self, url: &str, path: Option<&Path>, success: bool) {
        self.downloads.finish(url, path, success, now_unix());
        self.reload_internal(&[TabKind::Downloads]);
    }

    pub fn open_download(&self, id: u64) -> Result<(), String> {
        let entry = self
            .downloads
            .get(id)
            .ok_or_else(|| "Download not found.".to_string())?;
        if entry.state != DownloadState::Completed {
            return Err("The download has not finished.".to_string());
        }
        downloads::open_file(&entry.path)
    }

    pub fn show_download(&self, id: u64) -> Result<(), String> {
        let entry = self
            .downloads
            .get(id)
            .ok_or_else(|| "Download not found.".to_string())?;
        if entry.state != DownloadState::Completed {
            return Err("The download has not finished.".to_string());
        }
        downloads::show_in_folder(&entry.path)
    }

    pub fn remove_download(&mut self, id: u64) -> bool {
        let changed = self.downloads.remove(id);
        if changed {
            self.reload_internal(&[TabKind::Downloads]);
        }
        changed
    }

    pub fn clear_downloads(&mut self) -> bool {
        let changed = self.downloads.clear();
        if changed {
            self.reload_internal(&[TabKind::Downloads]);
        }
        changed
    }
}

/// Random per-session token embedded in local pages. Privileged IPC actions
/// require it, so a web page cannot call them even from an about:blank frame.
fn session_token() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::AtomicU64;

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut token = String::with_capacity(32);
    for round in 0..2u8 {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
        hasher.write_u32(std::process::id());
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        hasher.write_u128(nanos);
        hasher.write_u8(round);
        token.push_str(&format!("{:016x}", hasher.finish()));
    }
    token
}

/// URLs that belong to local pages loaded with `load_html`.
///
/// `load_html` can surface as `about:blank`, as a `data:` URL, or (on some
/// platforms) as the synthetic custom-protocol origin.
pub fn is_start_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.is_empty()
        || lower == "about:blank"
        || lower.starts_with("data:text/html")
        || lower.starts_with("http://nucleo.start")
        || lower.starts_with("https://nucleo.start")
        || lower.starts_with("nucleo://")
}
