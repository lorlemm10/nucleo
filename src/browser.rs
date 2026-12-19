use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use winit::event_loop::EventLoopProxy;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::{
    NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
};

use url::Url;

use crate::UserEvent;
use crate::account;
use crate::adblock;
use crate::ai;
use crate::bookmarks::{BookmarkEntry, Bookmarks};
use crate::config::{self, Config, PageTheme};
use crate::dialogs;
use crate::downloads::{self, DownloadState, Downloads};
use crate::engines::{EngineId, Target, clean_title, host_title, resolve_target};
use crate::extensions::{self, ExtensionInfo, Store, StoreExtension};
use crate::history::{History, HistoryEntry, is_web_url, now_unix};
use crate::i18n::Language;
use crate::overlay::{self, MenuOverlaySpec, OverlayKind};
use crate::pages::{self, InternalPage, SettingsData, SettingsTab};
use crate::searches::{SearchEntry, SearchTerms};
use crate::start_page::start_page_html;
use crate::sync::{self, BrowserKind, SyncReport};
use crate::theme;
use crate::vault::{NewLogin, Vault};

/// Base height of the Rust-drawn browser chrome (tab strip + navigation bar).
pub const BASE_CHROME_HEIGHT: f32 = 98.0;
/// Height of the inline engine picker when it is open.
pub const ENGINE_ROW_HEIGHT: f32 = 66.0;

/// Default size of an extension action panel until the page reports its own.
const EXT_POPUP_DEFAULT_WIDTH: f32 = 360.0;
const EXT_POPUP_DEFAULT_HEIGHT: f32 = 420.0;
/// Gap between the toolbar and a floating menu or extension panel.
const FLOATING_TOP_GAP: f32 = 8.0;

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36";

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
    SetAdblock { enabled: bool },
    SetPageTheme { theme: PageTheme },
    QuickNote { text: String },
    WidgetPrefs { value: String },
    OpenSettings,
    VaultDeleteLogin { id: u64 },
    VaultDeletePersonal { id: u64 },
    VaultClear,
    SettingsTab { tab: SettingsTab },
    BackgroundColor { color: String },
    BackgroundPhoto,
    BackgroundReset,
    Sync { target: String },
    ImportPasswordsCsv,
    ImportSessionsJson,
    StoreInstall { id: String },
    StoreRemove { id: String },
    /// Completed (or failed) background download and unpack of a store extension.
    StoreInstallReady {
        id: String,
        result: Result<extensions::PreparedExtension, String>,
    },
    /// Text and selection extracted from the active page for the Assistant.
    PageContext {
        id: u64,
        title: String,
        url: String,
        selection: String,
        text: String,
    },
    /// A message from the floating menu layer (suggestions or extensions popup).
    Overlay(String),
    /// A message from the extension action panel page.
    ExtPopup { message: String },
    ExtensionAddFolder,
    ExtensionAddCrx,
    ExtensionToggle { id: String, enabled: bool },
    ExtensionRemove { id: String },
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
    /// Local page the tab was showing before it loaded a web page. Used to
    /// restore the right page and tab state when the user goes back.
    local_origin: Option<TabKind>,
    /// WebView2 script id of the ad blocker, so it can be removed when the
    /// user turns the blocker off.
    adblock_script_id: Option<String>,
    /// WebView2 script id of the forced page theme script.
    theme_script_id: Option<String>,
    /// A parked tab whose ad blocker state changed while it was suspended.
    needs_adblock_sync: bool,
    /// A parked tab whose forced theme changed while it was suspended.
    needs_theme_sync: bool,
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

// ── Floating layer above the page (menus and extension panels) ───────────────

/// A transparent WebView2 layer that shows the suggestions list or the
/// extensions popup over the page without moving the page.
struct MenuOverlay {
    webview: WebView,
    /// Native child window of this layer, used to raise it above newer tabs.
    hwnd: Option<isize>,
    ready: bool,
    pending_payload: Option<String>,
    last_payload: String,
    estimate: f32,
    reported_height: Option<f32>,
    visible: bool,
    shown_since: Option<Instant>,
    last_rect: Option<Rect>,
}

/// The action panel (`popup.html`) of an extension, shown like in Chrome or
/// Brave as a small panel anchored under the toolbar on the right.
struct ExtensionPopup {
    webview: WebView,
    hwnd: Option<isize>,
    width: f32,
    height: f32,
    visible: bool,
    last_rect: Option<Rect>,
    active_script: Option<String>,
}

fn window_hwnd(window: &Window) -> Option<isize> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

fn child_hwnds(parent: isize) -> Vec<isize> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{GW_CHILD, GW_HWNDNEXT, GetWindow};
    let mut out = Vec::new();
    unsafe {
        let mut current = GetWindow(HWND(parent as *mut std::ffi::c_void), GW_CHILD).ok();
        while let Some(hwnd) = current {
            out.push(hwnd.0 as isize);
            current = GetWindow(hwnd, GW_HWNDNEXT).ok();
        }
    }
    out
}

/// Identify the child window that a just-created WebView2 layer added to the
/// main window, so it can be raised above tab WebViews created later.
fn new_child_hwnd(before: &[isize], parent: isize) -> Option<isize> {
    child_hwnds(parent)
        .into_iter()
        .rev()
        .find(|hwnd| !before.contains(hwnd))
}

fn hwnd_alive(hwnd: isize) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::IsWindow;
    unsafe { IsWindow(Some(HWND(hwnd as *mut std::ffi::c_void))).as_bool() }
}

/// True when keyboard focus is on a child window of this window (a tab page,
/// the floating menus or an extension panel), not on another application.
pub fn focus_inside_window(window: &Window) -> bool {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
    use windows::Win32::UI::WindowsAndMessaging::IsChild;
    let parent = match window.window_handle().map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => HWND(handle.hwnd.get() as _),
        _ => return false,
    };
    unsafe {
        let focus = GetFocus();
        if focus.0.is_null() {
            return false;
        }
        focus == parent || IsChild(parent, focus).as_bool()
    }
}

fn raise_hwnd(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
    };
    unsafe {
        let _ = SetWindowPos(
            HWND(hwnd as *mut std::ffi::c_void),
            Some(HWND_TOP),
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
        );
    }
}

/// Extra Chromium switches for WebView2: less background work, one renderer
/// process per site and software rendering when hardware acceleration is off.
fn browser_arguments(hardware_acceleration: bool) -> String {
    // Keep the Widevine CDM reachable: disabling component updates or
    // background networking stops the runtime from loading its DRM module,
    // which breaks protected players such as Spotify. Also allow media to
    // start without an extra gesture inside embedded pages.
    let mut args = String::from(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
         --no-first-run --no-default-browser-check --process-per-site \
         --autoplay-policy=no-user-gesture-required",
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
        // Always call Resume: TrySuspend is asynchronous, so IsSuspended can
        // still report false while a suspend is on its way. Resume cancels or
        // reverses it, and has no effect on a tab that is already running.
        let _ = unsafe { webview3.Resume() };
    }
}

pub struct Browser {
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub engine: EngineId,
    pub language: Language,
    hardware_acceleration: bool,
    adblock_enabled: bool,
    adblock_gate: Arc<AtomicBool>,
    page_theme: PageTheme,
    pinned_extensions: Vec<String>,
    extensions_cache: Vec<ExtensionInfo>,
    extensions_error: Option<String>,
    ai_api_key: String,
    ai_model: String,
    ai_base_url: String,
    google_linked: bool,
    start_background: String,
    /// Text of the New Tab quick-note widget (saved to `quick_note.txt`).
    quick_note: String,
    /// Comma-separated ids of the Bento widgets shown on the start page.
    widget_prefs: String,
    background_notice: Option<String>,
    settings_tab: SettingsTab,
    last_sync: Vec<SyncReport>,
    import_notice: Option<(bool, String)>,
    extension_notice: Option<(bool, String)>,
    vault: Vault,
    history: History,
    bookmarks: Bookmarks,
    searches: SearchTerms,
    downloads: Downloads,
    blocked: Arc<AtomicU64>,
    ipc_token: String,
    next_id: u64,
    chrome_height: f32,
    right_inset: f32,
    last_rect: Option<Rect>,
    /// Kept alive for as long as the tabs exist; owns WebView2's user data folder.
    web_context: WebContext,
    /// Clone of the event loop proxy so background work can report back.
    proxy: EventLoopProxy<UserEvent>,
    /// Floating layer above the page with the suggestions or extensions menu.
    overlay: Option<MenuOverlay>,
    /// Extension action panel (popup.html of an extension) shown as an overlay.
    extension_popup: Option<ExtensionPopup>,
    /// Extension currently shown in the action panel.
    popup_open_id: Option<String>,
    /// Extension being downloaded and unpacked in the background.
    pending_install: Option<String>,
    /// Tab that was showing the store page when the background install began.
    pending_store_tab: Option<u64>,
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
            adblock_enabled: config.adblock,
            adblock_gate: Arc::new(AtomicBool::new(config.adblock)),
            page_theme: config.page_theme,
            pinned_extensions: config.pinned_extensions.clone(),
            extensions_cache: Vec::new(),
            extensions_error: None,
            ai_api_key: config.ai_api_key.clone(),
            ai_model: config.ai_model.clone(),
            ai_base_url: config.ai_base_url.clone(),
            google_linked: false,
            start_background: config.start_background.clone(),
            quick_note: load_quick_note(),
            widget_prefs: load_widget_prefs(),
            background_notice: None,
            settings_tab: SettingsTab::General,
            last_sync: Vec::new(),
            import_notice: None,
            extension_notice: None,
            vault: Vault::load(),
            history: History::load(),
            bookmarks: Bookmarks::load(),
            searches: SearchTerms::load(),
            downloads: Downloads::load(),
            blocked: Arc::new(AtomicU64::new(0)),
            ipc_token: session_token(),
            next_id: 1,
            chrome_height: BASE_CHROME_HEIGHT,
            right_inset: 0.0,
            last_rect: None,
            web_context: WebContext::new(Some(data_dir)),
            proxy: proxy.clone(),
            overlay: None,
            extension_popup: None,
            popup_open_id: None,
            pending_install: None,
            pending_store_tab: None,
        };
        browser.create_tab(window, NewTabContent::Start, &proxy, false)?;
        browser.refresh_extensions();
        browser.refresh_google_account();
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

    pub fn adblock_enabled(&self) -> bool {
        self.adblock_enabled
    }

    /// Current settings, ready to save with [`config::save`].
    pub fn config(&self) -> Config {
        Config {
            engine: self.engine,
            language: self.language,
            hardware_acceleration: self.hardware_acceleration,
            adblock: self.adblock_enabled,
            start_background: self.start_background.clone(),
            page_theme: self.page_theme,
            pinned_extensions: self.pinned_extensions.clone(),
            ai_api_key: self.ai_api_key.clone(),
            ai_model: self.ai_model.clone(),
            ai_base_url: self.ai_base_url.clone(),
        }
    }

    pub fn page_theme(&self) -> PageTheme {
        self.page_theme
    }

    /// Resolved Assistant settings (saved values plus environment fallbacks).
    pub fn ai_settings(&self) -> ai::AiSettings {
        ai::AiSettings::resolve(
            &self.ai_api_key,
            &self.ai_model,
            &self.ai_base_url,
        )
    }

    pub fn set_ai_key(&mut self, key: &str) {
        self.ai_api_key = key.trim().to_string();
    }

    /// Extract the visible text (and selection) of the active web page. The
    /// result arrives as [`BrowserEvent::PageContext`].
    pub fn request_page_context(&self, id: u64) {
        let proxy = self.proxy.clone();
        let send_empty = |proxy: &EventLoopProxy<UserEvent>| {
            let _ = proxy.send_event(UserEvent::Browser(BrowserEvent::PageContext {
                id,
                title: String::new(),
                url: String::new(),
                selection: String::new(),
                text: String::new(),
            }));
        };
        let Some(tab) = self.active_tab() else {
            send_empty(&proxy);
            return;
        };
        if tab.kind != TabKind::Web {
            send_empty(&proxy);
            return;
        }
        let fallback_proxy = proxy.clone();
        let result = tab.webview.evaluate_script_with_callback(
            ai::PAGE_TEXT_SCRIPT,
            move |raw| {
                let cleaned = raw.trim().trim_matches('"');
                let decoded = crate::base64::decode(cleaned)
                    .and_then(|bytes| String::from_utf8(bytes).ok());
                let mut parts = decoded.as_deref().unwrap_or("").splitn(4, '\u{1}');
                let title = parts.next().unwrap_or("").trim().to_string();
                let url = parts.next().unwrap_or("").trim().to_string();
                let selection = parts.next().unwrap_or("").trim().to_string();
                let text = parts.next().unwrap_or("").trim().to_string();
                let _ = proxy.send_event(UserEvent::Browser(BrowserEvent::PageContext {
                    id,
                    title,
                    url,
                    selection,
                    text,
                }));
            },
        );
        if result.is_err() {
            send_empty(&fallback_proxy);
        }
    }

    pub fn history_entries(&self) -> &[HistoryEntry] {
        self.history.entries()
    }

    pub fn bookmark_entries(&self) -> &[BookmarkEntry] {
        self.bookmarks.entries()
    }

    pub fn search_entries(&self) -> &[SearchEntry] {
        self.searches.entries()
    }

    pub fn extensions_snapshot(&self) -> &[ExtensionInfo] {
        &self.extensions_cache
    }

    pub fn extension_notice(&self) -> Option<(bool, &str)> {
        self.extension_notice
            .as_ref()
            .map(|(is_error, message)| (*is_error, message.as_str()))
    }

    /// Extension id that is being downloaded/unpacked right now, if any.
    pub fn installing_extension(&self) -> Option<&str> {
        self.pending_install.as_deref()
    }

    /// Extension from the Chrome Web Store or Edge Add-ons page shown in the
    /// active tab, if any.
    pub fn store_candidate(&self) -> Option<StoreExtension> {
        let tab = self.active_tab()?;
        if tab.kind != TabKind::Web {
            return None;
        }
        extensions::store_extension_from_url(&tab.url)
    }

    /// Number of requests blocked by the native ad blocker in this session.
    pub fn blocked_count(&self) -> u64 {
        self.blocked.load(Ordering::Relaxed)
    }

    /// Save the quick note typed in the New Tab Bento widget.
    pub fn set_quick_note(&mut self, text: &str) {
        let value: String = text.chars().take(1500).collect();
        if self.quick_note == value {
            return;
        }
        self.quick_note = value;
        if let Some(path) = config::data_file("quick_note.txt") {
            let _ = std::fs::write(path, &self.quick_note);
        }
    }

    /// Save which Bento widgets are visible on the New Tab page.
    pub fn set_widget_prefs(&mut self, value: &str) {
        let mut seen: Vec<&str> = Vec::new();
        for part in value.split(',') {
            let part = part.trim().to_ascii_lowercase();
            let name = match part.as_str() {
                "apps" => "apps",
                "note" => "note",
                "privacy" => "privacy",
                _ => continue,
            };
            if !seen.contains(&name) {
                seen.push(name);
            }
        }
        let normalized = if seen.is_empty() {
            "none".to_string()
        } else {
            seen.join(",")
        };
        if self.widget_prefs == normalized {
            return;
        }
        self.widget_prefs = normalized;
        if let Some(path) = config::data_file("widgets.txt") {
            let _ = std::fs::write(path, &self.widget_prefs);
        }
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

    fn settings_data(&self) -> SettingsData {
        let (extension_message, extension_message_is_error) = match &self.extension_notice {
            Some((is_error, message)) => (Some(message.clone()), *is_error),
            None => (None, false),
        };
        SettingsData {
            language: self.language,
            hardware_acceleration: self.hardware_acceleration,
            adblock_enabled: self.adblock_enabled,
            page_theme: self.page_theme,
            tab: self.settings_tab,
            sync_sources: sync::sources(),
            sync_reports: self.last_sync.clone(),
            import_notice: self.import_notice.clone(),
            extensions: self.extensions_cache.clone(),
            extensions_error: self.extensions_error.clone(),
            extension_message,
            extension_message_is_error,
            vault: self.vault.clone(),
        }
    }

    /// Complete HTML for a local page, with the per-session IPC token.
    fn local_html(&self, kind: TabKind) -> Option<String> {
        let html = match kind {
            TabKind::Start => start_page_html(
                self.engine,
                self.language,
                &self.start_background,
                self.background_notice.as_deref(),
                self.blocked_count(),
                self.adblock_enabled,
                &self.quick_note,
                &self.widget_prefs,
            ),
            TabKind::History => pages::history_html(self.language, &self.history),
            TabKind::Downloads => pages::downloads_html(self.language, &self.downloads),
            TabKind::Settings => pages::settings_html(&self.settings_data()),
            TabKind::Web => return None,
        };
        Some(html.replace("%%IPC_TOKEN%%", &self.ipc_token))
    }

    fn html_for_kind(&self, kind: TabKind) -> String {
        self.local_html(kind).unwrap_or_default()
    }

    /// Reload the local pages of the given kinds with fresh HTML.
    pub fn reload_internal(&mut self, kinds: &[TabKind]) {
        let mut pages_html: Vec<(TabKind, String)> = Vec::new();
        for kind in kinds {
            if let Some(html) = self.local_html(*kind) {
                pages_html.push((*kind, html));
            }
        }
        let language = self.language;
        for tab in &mut self.tabs {
            let Some((_, html)) = pages_html.iter().find(|(kind, _)| *kind == tab.kind) else {
                continue;
            };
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
                let _ = tab.webview.load_html(html);
            }
        }
    }

    /// Resume a parked tab and load any local page that changed while it was
    /// hidden.
    fn wake_tab(&mut self, index: usize) {
        let adblock_enabled = self.adblock_enabled;
        let page_theme = self.page_theme;
        let adblock_script = adblock::adblock_script();
        let theme_script = theme::theme_script(page_theme);
        let Some(tab) = self.tabs.get_mut(index) else {
            return;
        };
        tab.wake();
        // Scripts are registered on a parked tab only after it resumes:
        // WebView2 can ignore script changes while a WebView is suspended.
        if tab.needs_adblock_sync {
            tab.needs_adblock_sync = false;
            if adblock_enabled {
                if tab.adblock_script_id.is_none() {
                    match adblock::add_document_script(&tab.webview, &adblock_script) {
                        Ok(id) => tab.adblock_script_id = Some(id),
                        Err(error) => eprintln!("adblock: {error}"),
                    }
                }
            } else if let Some(id) = tab.adblock_script_id.take() {
                adblock::remove_document_script(&tab.webview, &id);
            }
        }
        if tab.needs_theme_sync {
            tab.needs_theme_sync = false;
            if let Some(id) = tab.theme_script_id.take() {
                adblock::remove_document_script(&tab.webview, &id);
            }
            if let Some(script) = &theme_script {
                match adblock::add_document_script(&tab.webview, script) {
                    Ok(id) => tab.theme_script_id = Some(id),
                    Err(error) => eprintln!("theme: {error}"),
                }
            }
            theme::apply_preferred_scheme(&tab.webview, page_theme);
        }
        if !tab.needs_reload {
            return;
        }
        tab.needs_reload = false;
        let kind = tab.kind;
        if kind == TabKind::Web {
            // A web tab that was open while the ad blocker or theme changed.
            let _ = tab.webview.reload();
            tab.loading = true;
            return;
        }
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
        adblock_enabled: bool,
        adblock_gate: Arc<AtomicBool>,
        ipc_token: &str,
        hardware_acceleration: bool,
        page_theme: PageTheme,
        language: Language,
    ) -> wry::Result<(WebView, Option<String>, Option<String>)> {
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

        let init_script = INIT_SCRIPT.to_string();
        let token_prefix = format!("{ipc_token}|");

        let builder = WebViewBuilder::new_with_web_context(web_context)
            .with_bounds(bounds)
            .with_browser_extensions_enabled(true)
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
                    } else if let Some(value) = message.strip_prefix("adblock:") {
                        match value {
                            "on" | "1" | "true" => Some(BrowserEvent::SetAdblock { enabled: true }),
                            "off" | "0" | "false" => Some(BrowserEvent::SetAdblock { enabled: false }),
                            _ => None,
                        }
                    } else if let Some(value) = message.strip_prefix("theme:") {
                        config::PageTheme::from_id(value).map(|theme| BrowserEvent::SetPageTheme { theme })
                    } else if let Some(value) = message.strip_prefix("vault-delete-login:") {
                        value
                            .parse::<u64>()
                            .ok()
                            .map(|id| BrowserEvent::VaultDeleteLogin { id })
                    } else if let Some(value) = message.strip_prefix("vault-delete-personal:") {
                        value
                            .parse::<u64>()
                            .ok()
                            .map(|id| BrowserEvent::VaultDeletePersonal { id })
                    } else if message == "vault-clear" {
                        Some(BrowserEvent::VaultClear)
                    } else if let Some(value) = message.strip_prefix("settings-tab:") {
                        SettingsTab::from_id(value).map(|tab| BrowserEvent::SettingsTab { tab })
                    } else if let Some(color) = message.strip_prefix("bg-color:") {
                        Some(BrowserEvent::BackgroundColor {
                            color: color.to_string(),
                        })
                    } else if message == "bg-photo" {
                        Some(BrowserEvent::BackgroundPhoto)
                    } else if message == "bg-reset" {
                        Some(BrowserEvent::BackgroundReset)
                    } else if message == "settings" {
                        Some(BrowserEvent::OpenSettings)
                    } else if let Some(text) = message.strip_prefix("note:") {
                        Some(BrowserEvent::QuickNote {
                            text: text.to_string(),
                        })
                    } else if let Some(value) = message.strip_prefix("widgets:") {
                        Some(BrowserEvent::WidgetPrefs {
                            value: value.to_string(),
                        })
                    } else if let Some(value) = message.strip_prefix("sync:") {
                        Some(BrowserEvent::Sync {
                            target: value.to_string(),
                        })
                    } else if message == "import-passwords-csv" {
                        Some(BrowserEvent::ImportPasswordsCsv)
                    } else if message == "import-sessions-json" {
                        Some(BrowserEvent::ImportSessionsJson)
                    } else if message == "ext-add-folder" {
                        Some(BrowserEvent::ExtensionAddFolder)
                    } else if message == "ext-add-crx" {
                        Some(BrowserEvent::ExtensionAddCrx)
                    } else if let Some(value) = message.strip_prefix("ext-toggle:") {
                        match value.rsplit_once(':') {
                            Some((id, "on")) => Some(BrowserEvent::ExtensionToggle {
                                id: id.to_string(),
                                enabled: true,
                            }),
                            Some((id, "off")) => Some(BrowserEvent::ExtensionToggle {
                                id: id.to_string(),
                                enabled: false,
                            }),
                            _ => None,
                        }
                    } else if let Some(id) = message.strip_prefix("ext-remove:") {
                        Some(BrowserEvent::ExtensionRemove { id: id.to_string() })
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
                } else if let Some(id) = message.strip_prefix("store-install:") {
                    // Sent by the store helper script; the browser checks that
                    // the id belongs to the store page in the active tab.
                    Some(BrowserEvent::StoreInstall {
                        id: id.to_string(),
                    })
                } else if let Some(id) = message.strip_prefix("store-remove:") {
                    // The store's own "Remove from Chrome" button opens Núcleo's
                    // uninstall confirmation instead of Chrome's broken dialog.
                    Some(BrowserEvent::StoreRemove {
                        id: id.to_string(),
                    })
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
        if let Err(error) = adblock::attach(&webview, blocked, adblock_gate) {
            eprintln!("adblock: {error}");
        }
        // The cosmetic and YouTube scripts are registered separately so they
        // can be removed when the user turns the ad blocker off.
        let script_id = if adblock_enabled {
            match adblock::add_document_script(&webview, &adblock::adblock_script()) {
                Ok(id) => Some(id),
                Err(error) => {
                    eprintln!("adblock: {error}");
                    None
                }
            }
        } else {
            None
        };
        // Store pages get a small helper: it hides the "Switch to Chrome"
        // banner and sends the store's own install button to Núcleo.
        if let Err(error) = adblock::add_document_script(&webview, &extensions::store_dom_script(language)) {
            eprintln!("store script: {error}");
        }
        theme::apply_preferred_scheme(&webview, page_theme);
        let theme_id = match theme::theme_script(page_theme) {
            Some(script) => match adblock::add_document_script(&webview, &script) {
                Ok(id) => Some(id),
                Err(error) => {
                    eprintln!("theme: {error}");
                    None
                }
            },
            None => None,
        };
        // Navigate only after the blocker is attached, so the first page load
        // is filtered too.
        if let Some(url) = initial_url {
            if let Err(error) = webview.load_url(url) {
                eprintln!("Could not open {url}: {error}");
            }
        }
        Ok((webview, script_id, theme_id))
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
        let (webview, adblock_script_id, theme_script_id) = Self::build_webview(
            window,
            &mut self.web_context,
            id,
            initial_url.as_deref(),
            initial_html.as_deref(),
            bounds,
            proxy,
            self.blocked.clone(),
            self.adblock_enabled,
            self.adblock_gate.clone(),
            &ipc_token,
            self.hardware_acceleration,
            self.page_theme,
            language,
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
            local_origin: None,
            adblock_script_id,
            theme_script_id,
            needs_adblock_sync: false,
            needs_theme_sync: false,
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
        let kind = match page {
            InternalPage::History => TabKind::History,
            InternalPage::Downloads => TabKind::Downloads,
            InternalPage::Settings => TabKind::Settings,
        };
        let Some(html) = self.local_html(kind) else {
            return;
        };
        let title = page.title(self.language).to_string();
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.kind = kind;
            tab.title = title;
            tab.url.clear();
            tab.loading = false;
            tab.local_origin = None;
            tab.needs_reload = false;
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
                if tab.kind.is_internal() {
                    tab.local_origin = Some(tab.kind);
                }
                tab.kind = TabKind::Web;
                tab.url = url.clone();
                if tab.title.trim().is_empty() || tab.local_origin.is_some() {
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
        let html = start_page_html(
            self.engine,
            self.language,
            &self.start_background,
            self.background_notice.as_deref(),
            self.blocked_count(),
            self.adblock_enabled,
            &self.quick_note,
            &self.widget_prefs,
        )
        .replace("%%IPC_TOKEN%%", &self.ipc_token);
        let title = self.language.new_tab().to_string();
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.kind = TabKind::Start;
            tab.url.clear();
            tab.title = title;
            tab.loading = false;
            tab.local_origin = None;
            tab.needs_reload = false;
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

    /// Turn the native ad blocker on or off. Already open web pages reload so
    /// the cosmetic filters and the YouTube hooks match the new state, and
    /// blocked requests pass through immediately when it is off.
    pub fn set_adblock(&mut self, enabled: bool) {
        if self.adblock_enabled == enabled {
            return;
        }
        self.adblock_enabled = enabled;
        self.adblock_gate.store(enabled, Ordering::Relaxed);
        let script = adblock::adblock_script();
        let active_id = self.active_id();
        for tab in &mut self.tabs {
            if tab.kind == TabKind::Web && Some(tab.id) != active_id {
                // Inactive web tabs are parked (suspended). WebView2 may
                // ignore script changes while suspended, so sync the tab
                // after it resumes and reload it then. The network gate is
                // already updated for every tab through `adblock_gate`.
                tab.needs_adblock_sync = true;
                tab.needs_reload = true;
                continue;
            }
            if enabled {
                if tab.adblock_script_id.is_none() {
                    match adblock::add_document_script(&tab.webview, &script) {
                        Ok(id) => tab.adblock_script_id = Some(id),
                        Err(error) => eprintln!("adblock: {error}"),
                    }
                }
            } else {
                if let Some(id) = tab.adblock_script_id.take() {
                    adblock::remove_document_script(&tab.webview, &id);
                }
                if tab.kind == TabKind::Web {
                    let _ = tab.webview.evaluate_script(
                        "(function(){var s=document.getElementById('nucleo-adblock-style');if(s)s.remove();})();",
                    );
                }
            }
        }
        match self.active_tab().map(|tab| tab.kind) {
            Some(TabKind::Web) => self.reload_active(),
            Some(TabKind::Settings) | Some(TabKind::Start) => {
                self.reload_internal(&[TabKind::Settings, TabKind::Start])
            }
            _ => {}
        }
    }

    /// Force every web page to render in a light or dark theme, or return to
    /// the automatic theme. Open tabs are updated and reloaded.
    pub fn set_page_theme(&mut self, theme: PageTheme) {
        if self.page_theme == theme {
            return;
        }
        self.page_theme = theme;
        let script = theme::theme_script(theme);
        let active_id = self.active_id();
        for tab in &mut self.tabs {
            theme::apply_preferred_scheme(&tab.webview, theme);
            if tab.kind == TabKind::Web && Some(tab.id) != active_id {
                tab.needs_theme_sync = true;
                tab.needs_reload = true;
                continue;
            }
            if let Some(id) = tab.theme_script_id.take() {
                adblock::remove_document_script(&tab.webview, &id);
            }
            if let Some(script) = &script {
                match adblock::add_document_script(&tab.webview, script) {
                    Ok(id) => tab.theme_script_id = Some(id),
                    Err(error) => eprintln!("theme: {error}"),
                }
            }
            if tab.kind == TabKind::Web {
                // Drop the old filter immediately; the reload below applies
                // the new theme script to a fresh document.
                let _ = tab.webview.evaluate_script(
                    "(function(){var s=document.getElementById('nucleo-theme-style');if(s)s.remove();try{document.documentElement.style.colorScheme='';document.documentElement.removeAttribute('data-nucleo-theme');}catch(_){}})();",
                );
            }
        }
        match self.active_tab().map(|tab| tab.kind) {
            Some(TabKind::Web) => self.reload_active(),
            Some(TabKind::Settings) | Some(TabKind::Start) => {
                self.reload_internal(&[TabKind::Settings, TabKind::Start])
            }
            _ => {}
        }
    }

    pub fn set_settings_tab(&mut self, tab: SettingsTab) {
        self.settings_tab = tab;
        if tab != SettingsTab::Extensions {
            self.extension_notice = None;
        }
    }

    // ── Start page background ────────────────────────────────────────────────
    pub fn set_background_color(&mut self, color: &str) -> bool {
        let value = config::normalize_background(&format!(
            "color:{}",
            color.trim().trim_start_matches('#')
        ));
        if value.is_empty() {
            return false;
        }
        self.start_background = value;
        self.background_notice = None;
        self.reload_internal(&[TabKind::Start]);
        true
    }

    pub fn reset_background(&mut self) {
        self.start_background.clear();
        self.background_notice = None;
        self.reload_internal(&[TabKind::Start]);
    }

    fn background_error(&mut self, message: &str) {
        self.background_notice = Some(message.to_string());
        self.reload_internal(&[TabKind::Start]);
        self.background_notice = None;
    }

    /// Let the user pick a photo from their own files and use it as the start
    /// page background. The image is copied into Núcleo's data folder.
    pub fn choose_background_image(&mut self, parent: Option<isize>) -> bool {
        let title = self.language.background_dialog_title();
        let filter = self.language.background_dialog_filter();
        let Some(path) = dialogs::pick_file(
            parent,
            title,
            filter,
            "*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp",
        ) else {
            return false;
        };
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.to_ascii_lowercase())
            .unwrap_or_default();
        if !matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp") {
            let message = self.language.background_bad_type();
            self.background_error(message);
            return false;
        }
        let Ok(metadata) = std::fs::metadata(&path) else {
            let message = self.language.background_read_error();
            self.background_error(message);
            return false;
        };
        if metadata.len() > 25 * 1024 * 1024 {
            let message = self.language.background_too_large();
            self.background_error(message);
            return false;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            let message = self.language.background_read_error();
            self.background_error(message);
            return false;
        };
        if bytes.is_empty() {
            let message = self.language.background_read_error();
            self.background_error(message);
            return false;
        }
        let Some(dir) = config::data_file("backgrounds") else {
            let message = self.language.background_read_error();
            self.background_error(message);
            return false;
        };
        if std::fs::create_dir_all(&dir).is_err() {
            let message = self.language.background_read_error();
            self.background_error(message);
            return false;
        }
        let file_name = format!("background.{extension}");
        if std::fs::write(dir.join(&file_name), &bytes).is_err() {
            let message = self.language.background_read_error();
            self.background_error(message);
            return false;
        }
        // Keep only the current photo.
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name != file_name && entry.path().is_file() {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
        self.start_background = format!("image:{file_name}");
        self.background_notice = None;
        self.reload_internal(&[TabKind::Start]);
        true
    }

    // ── Syncing browser data ─────────────────────────────────────────────────
    /// Import history and cookies from one browser (or all detected browsers
    /// when `target` is `"all"`). Returns `true` when something was attempted.
    pub fn sync(&mut self, target: &str) -> bool {
        self.settings_tab = SettingsTab::Sync;
        self.extension_notice = None;
        self.import_notice = None;
        let available: Vec<BrowserKind> = sync::sources()
            .into_iter()
            .filter(|source| source.profile_count > 0)
            .map(|source| source.kind)
            .collect();
        let kinds: Vec<BrowserKind> = if target.eq_ignore_ascii_case("all") {
            available
        } else {
            BrowserKind::from_id(target).into_iter().collect()
        };
        if kinds.is_empty() {
            return false;
        }
        let mut reports = Vec::new();
        let mut added_any = false;
        for kind in kinds {
            let collected = sync::collect(kind);
            let history_added = self.history.merge(&collected.history);
            let bookmarks_added = self.bookmarks.merge(&collected.bookmarks);
            let searches_added = self.searches.merge(&collected.searches);
            let (imported, failed) = {
                let raw = self.tabs.get(self.active).map(|tab| tab.webview.webview());
                match raw {
                    Some(raw) => sync::inject_cookies(&raw, &collected.cookies),
                    None => (0, collected.cookies.len()),
                }
            };
            let mut logins = collected.logins;
            self.enrich_login_page_names(&mut logins, &collected.history);
            let logins_added = self.vault.add_logins(kind.name(), &logins);
            let personal_added = self.vault.add_personal(kind.name(), &collected.personal);
            if logins_added > 0 || personal_added > 0 {
                added_any = true;
            }
            reports.push(SyncReport {
                kind,
                history_added,
                bookmarks_added,
                searches_added,
                cookies_imported: imported,
                cookies_skipped: collected.cookies_skipped + failed,
                logins_added,
                logins_skipped: collected.logins_skipped,
                personal_added,
                errors: collected.errors,
            });
        }
        if added_any {
            self.vault.save();
        }
        self.last_sync = reports;
        self.reload_internal(&[TabKind::History, TabKind::Settings]);
        true
    }

    // ── Extensions ───────────────────────────────────────────────────────────
    fn extension_message(&mut self, is_error: bool, message: String) {
        self.extension_notice = Some((is_error, message));
        self.settings_tab = SettingsTab::Extensions;
        self.reload_internal(&[TabKind::Settings]);
    }

    /// Refresh the cached extension list from WebView2. The list is shared by
    /// the Settings page and the toolbar extensions panel.
    pub fn refresh_extensions(&mut self) {
        let raw = self
            .tabs
            .get(self.active)
            .or_else(|| self.tabs.first())
            .map(|tab| tab.webview.webview());
        match raw {
            Some(raw) => match extensions::list(&raw, &self.pinned_extensions) {
                Ok(list) => {
                    self.extensions_cache = list;
                    self.extensions_error = None;
                }
                Err(error) => {
                    self.extensions_cache.clear();
                    self.extensions_error = Some(self.language.extensions_error(&error));
                }
            },
            None => {}
        }
    }

    pub fn add_extension_folder(&mut self, parent: Option<isize>) {
        let Some(folder) = dialogs::pick_folder(parent, self.language.extensions_dialog_folder())
        else {
            return;
        };
        let message = {
            let Some(tab) = self.tabs.get(self.active) else {
                return;
            };
            match extensions::install_folder(&tab.webview.webview(), &folder) {
                Ok(info) => (false, self.language.extension_installed(&info.name)),
                Err(error) => (true, self.language.extension_install_error(&error)),
            }
        };
        self.refresh_extensions();
        self.extension_message(message.0, message.1);
    }

    pub fn add_extension_crx(&mut self, parent: Option<isize>) {
        let Some(file) = dialogs::pick_file(
            parent,
            self.language.extensions_dialog_crx(),
            self.language.extensions_dialog_crx_filter(),
            "*.crx;*.zip",
        ) else {
            return;
        };
        let message = {
            let Some(tab) = self.tabs.get(self.active) else {
                return;
            };
            match extensions::install_crx(&tab.webview.webview(), &file) {
                Ok(info) => (false, self.language.extension_installed(&info.name)),
                Err(error) => (true, self.language.extension_install_error(&error)),
            }
        };
        self.refresh_extensions();
        self.extension_message(message.0, message.1);
    }

    pub fn toggle_extension(&mut self, id: &str, enabled: bool) {
        self.settings_tab = SettingsTab::Extensions;
        let result = match self.tabs.get(self.active) {
            Some(tab) => extensions::set_enabled(&tab.webview.webview(), id, enabled),
            None => return,
        };
        match result {
            Ok(()) => {
                self.extension_notice = None;
                self.refresh_extensions();
                self.reload_internal(&[TabKind::Settings]);
            }
            Err(error) => {
                let message = self.language.extensions_error(&error);
                self.extension_message(true, message);
            }
        }
    }

    pub fn remove_extension(&mut self, id: &str) {
        self.settings_tab = SettingsTab::Extensions;
        // Close the extension's own tabs first so their storage files are not
        // locked when the profile folders are deleted.
        self.close_extension_tabs(id);
        let result = match self.tabs.get(self.active) {
            Some(tab) => extensions::remove(&tab.webview.webview(), id),
            None => return,
        };
        match result {
            Ok(()) => {
                self.pinned_extensions.retain(|pinned| pinned != id);
                self.refresh_extensions();
                let message = self.language.extension_removed().to_string();
                self.extension_message(false, message);
            }
            Err(error) => {
                let message = self.language.extensions_error(&error);
                self.extension_message(true, message);
            }
        }
    }

    /// Close tabs that belonged to a removed extension. WebView2 replaces
    /// their documents with an internal `chrome-search://local-ntp/` error
    /// page once the extension is gone, so those tabs are dead weight.
    fn close_extension_tabs(&mut self, id: &str) {
        let prefix = format!("chrome-extension://{id}/");
        let mut index = self.tabs.len();
        while index > 0 {
            index -= 1;
            if self.tabs.len() <= 1 {
                break;
            }
            let dead = self
                .tabs
                .get(index)
                .map(|tab| {
                    let url = tab.url.as_str();
                    url.starts_with(&prefix)
                        || url.starts_with("chrome-search://")
                        || tab.title.contains("chrome-search://local-ntp")
                })
                .unwrap_or(false);
            if dead {
                self.close_tab(index);
            }
        }
    }

    // ── Floating menu layer and extension action panel ───────────────────────

    fn hidden_layer_rect() -> Rect {
        Rect {
            position: LogicalPosition::new(0.0, BASE_CHROME_HEIGHT as f64 + FLOATING_TOP_GAP as f64)
                .into(),
            size: LogicalSize::new(1.0, 1.0).into(),
        }
    }

    fn ensure_menu_overlay(&mut self, window: &Window) -> bool {
        if self.overlay.is_some() {
            return true;
        }
        let parent = window_hwnd(window);
        let before = parent.map(child_hwnds).unwrap_or_default();
        let proxy = self.proxy.clone();
        let builder = WebViewBuilder::new_with_web_context(&mut self.web_context)
            .with_html(overlay::MENU_HTML)
            .with_bounds(Self::hidden_layer_rect())
            .with_transparent(true)
            .with_focused(false)
            .with_browser_extensions_enabled(true)
            .with_user_agent(USER_AGENT)
            .with_additional_browser_args(browser_arguments(self.hardware_acceleration))
            .with_browser_accelerator_keys(false)
            .with_default_context_menus(false)
            .with_ipc_handler(move |request| {
                let message = request.body().trim().to_string();
                if message.starts_with("overlay:") {
                    let _ = proxy.send_event(UserEvent::Browser(BrowserEvent::Overlay(message)));
                }
            });
        let webview = match builder.build_as_child(window) {
            Ok(webview) => webview,
            Err(error) => {
                eprintln!("overlay: {error}");
                return false;
            }
        };
        let _ = webview.set_visible(false);
        let hwnd = parent.and_then(|parent| new_child_hwnd(&before, parent));
        self.overlay = Some(MenuOverlay {
            webview,
            hwnd,
            ready: false,
            pending_payload: None,
            last_payload: String::new(),
            estimate: 0.0,
            reported_height: None,
            visible: false,
            shown_since: None,
            last_rect: None,
        });
        true
    }

    /// The overlay shell finished loading and can receive render calls.
    pub fn mark_overlay_ready(&mut self) {
        if let Some(overlay) = self.overlay.as_mut() {
            overlay.ready = true;
            overlay.shown_since = Some(Instant::now());
            if let Some(payload) = overlay.pending_payload.take() {
                let _ = overlay.webview.evaluate_script(&overlay::render_script(&payload));
            }
        }
    }

    /// Height reported by the overlay page after rendering its content.
    pub fn set_overlay_height(&mut self, height: f32) {
        if let Some(overlay) = self.overlay.as_mut() {
            let height = height.round().clamp(1.0, 4000.0);
            if overlay.reported_height != Some(height) {
                overlay.reported_height = Some(height);
            }
        }
    }

    /// Show, move or hide the floating menu layer so it matches `spec`. The
    /// page keeps its full size; the layer only covers the menu card.
    pub fn sync_menu_overlay(&mut self, window: &Window, spec: Option<MenuOverlaySpec>) {
        let Some(spec) = spec else {
            if let Some(overlay) = self.overlay.as_mut() {
                if overlay.visible {
                    let _ = overlay.webview.set_visible(false);
                    overlay.visible = false;
                }
                overlay.pending_payload = None;
                overlay.last_payload.clear();
                overlay.reported_height = None;
                overlay.shown_since = None;
                overlay.last_rect = None;
            }
            return;
        };
        if !self.ensure_menu_overlay(window) {
            return;
        }
        let scale = window.scale_factor() as f64;
        let size = window.inner_size();
        let width_logical = (size.width as f64 / scale).max(1.0) as f32;
        let height_logical = (size.height as f64 / scale).max(1.0) as f32;
        let top = BASE_CHROME_HEIGHT + FLOATING_TOP_GAP;
        let (x, width) = match spec.kind {
            OverlayKind::Suggestions => {
                (12.0_f32, (width_logical - 24.0).min(720.0).max(1.0))
            }
            OverlayKind::Extensions => {
                let width = overlay::EXTENSIONS_WIDTH.min(width_logical - 20.0).max(1.0);
                ((width_logical - width - 10.0).max(4.0), width)
            }
        };
        let Some(overlay) = self.overlay.as_mut() else {
            return;
        };
        if overlay.last_payload != spec.payload {
            overlay.last_payload = spec.payload.clone();
            overlay.estimate = spec.estimate_height;
            if overlay.ready {
                let _ = overlay
                    .webview
                    .evaluate_script(&overlay::render_script(&spec.payload));
            } else {
                overlay.pending_payload = Some(spec.payload.clone());
            }
        }
        if !overlay.ready {
            return;
        }
        let since = *overlay.shown_since.get_or_insert_with(Instant::now);
        let known = overlay.reported_height.is_some()
            || since.elapsed() >= Duration::from_millis(220);
        if !known {
            window.request_redraw();
            return;
        }
        let height = overlay
            .reported_height
            .unwrap_or(overlay.estimate)
            .clamp(40.0, (height_logical - top - 8.0).max(40.0));
        let rect = Rect {
            position: LogicalPosition::new(x as f64, top as f64).into(),
            size: LogicalSize::new(width as f64, height as f64).into(),
        };
        let changed = overlay.last_rect != Some(rect);
        // Always re-apply bounds: wry stretches every WebView2 controller to
        // the whole window when the window is resized.
        let _ = overlay.webview.set_bounds(rect);
        overlay.last_rect = Some(rect);
        let mut shown_now = false;
        if !overlay.visible {
            let _ = overlay.webview.set_visible(true);
            overlay.visible = true;
            shown_now = true;
            if let Some(hwnd) = overlay.hwnd {
                raise_hwnd(hwnd);
            }
        }
        if changed {
            window.request_redraw();
        }
        if shown_now {
            // Showing the layer must not take keyboard focus away from the
            // address bar. Keep focus on the parent window so typing continues.
            self.focus_parent_active();
        }
    }

    fn ensure_extension_popup(&mut self, window: &Window) -> bool {
        if self.extension_popup.is_some() {
            return true;
        }
        let parent = window_hwnd(window);
        let before = parent.map(child_hwnds).unwrap_or_default();
        let proxy = self.proxy.clone();
        let p_new = self.proxy.clone();
        let builder = WebViewBuilder::new_with_web_context(&mut self.web_context)
            .with_html("<!doctype html><html><body style=\"margin:0;background:#101620\"></body></html>")
            .with_background_color((17, 22, 32, 255))
            .with_bounds(Self::hidden_layer_rect())
            .with_visible(false)
            .with_focused(false)
            .with_browser_extensions_enabled(true)
            .with_user_agent(USER_AGENT)
            .with_additional_browser_args(browser_arguments(self.hardware_acceleration))
            .with_initialization_script_for_main_only(extensions::EXT_POPUP_SCRIPT.to_string(), true)
            .with_new_window_req_handler(move |url, _features| {
                let _ = p_new.send_event(UserEvent::Browser(BrowserEvent::NewWindow { url }));
                NewWindowResponse::Deny
            })
            .with_ipc_handler(move |request| {
                let message = request.body().trim().to_string();
                if message.starts_with("extpopup:") {
                    let _ = proxy.send_event(UserEvent::Browser(BrowserEvent::ExtPopup { message }));
                }
            });
        let webview = match builder.build_as_child(window) {
            Ok(webview) => webview,
            Err(error) => {
                eprintln!("extension popup: {error}");
                return false;
            }
        };
        let hwnd = parent.and_then(|parent| new_child_hwnd(&before, parent));
        self.extension_popup = Some(ExtensionPopup {
            webview,
            hwnd,
            width: EXT_POPUP_DEFAULT_WIDTH,
            height: EXT_POPUP_DEFAULT_HEIGHT,
            visible: false,
            last_rect: None,
            active_script: None,
        });
        true
    }

    /// True when the panel exists but its page closed itself (`window.close`),
    /// which destroys the WebView2 container. The panel is then recreated on
    /// the next open.
    pub fn extension_popup_closed(&mut self) -> bool {
        let dead = self
            .extension_popup
            .as_ref()
            .map(|popup| popup.hwnd.map(|hwnd| !hwnd_alive(hwnd)).unwrap_or(false))
            .unwrap_or(false);
        if dead {
            self.extension_popup = None;
            self.popup_open_id = None;
        }
        dead
    }

    /// URL of the extension's action panel page, if the extension has one.
    pub fn extension_popup_url(&self, id: &str) -> Option<String> {
        let extension = self.extensions_cache.iter().find(|ext| ext.id == id)?;
        if !extension.enabled {
            return None;
        }
        let page = extension.popup.as_deref()?;
        extensions::extension_page_url(id, page)
    }

    /// Show, resize or hide the extension action panel. `desired` carries the
    /// extension id and the popup page URL; `None` closes the panel.
    pub fn sync_extension_popup(&mut self, window: &Window, desired: Option<(String, String)>) {
        // If the page closed itself, drop the dead WebView and rebuild below.
        self.extension_popup_closed();
        match desired {
            None => {
                self.hide_extension_popup();
            }
            Some((id, url)) => {
                if self.extension_popup.is_none() && !self.ensure_extension_popup(window) {
                    return;
                }
                let fresh = self.popup_open_id.as_deref() != Some(id.as_str());
                if fresh {
                    self.popup_open_id = Some(id.clone());
                    let (active_url, active_title) = self
                        .active_tab()
                        .map(|tab| (tab.url.clone(), tab.title.clone()))
                        .unwrap_or_default();
                    if let Some(popup) = self.extension_popup.as_mut() {
                        popup.width = EXT_POPUP_DEFAULT_WIDTH;
                        popup.height = EXT_POPUP_DEFAULT_HEIGHT;
                        if let Some(old) = popup.active_script.take() {
                            adblock::remove_document_script(&popup.webview, &old);
                        }
                        // Let the popup's chrome.tabs.query see the page tab.
                        let bridge = extensions::popup_tab_bridge_script(&active_url, &active_title);
                        popup.active_script =
                            adblock::add_document_script(&popup.webview, &bridge).ok();
                        let _ = popup.webview.load_url(&url);
                    }
                }
                let scale = window.scale_factor() as f64;
                let size = window.inner_size();
                let width_logical = (size.width as f64 / scale).max(1.0) as f32;
                let height_logical = (size.height as f64 / scale).max(1.0) as f32;
                let top = BASE_CHROME_HEIGHT + FLOATING_TOP_GAP;
                let Some(popup) = self.extension_popup.as_mut() else {
                    return;
                };
                let width = popup
                    .width
                    .clamp(200.0, 800.0)
                    .min((width_logical - 16.0).max(1.0));
                let height = popup
                    .height
                    .clamp(60.0, 640.0)
                    .min((height_logical - top - 8.0).max(40.0));
                let x = (width_logical - width - 10.0).max(4.0);
                let rect = Rect {
                    position: LogicalPosition::new(x as f64, top as f64).into(),
                    size: LogicalSize::new(width as f64, height as f64).into(),
                };
                let _ = popup.webview.set_bounds(rect);
                popup.last_rect = Some(rect);
                if !popup.visible {
                    let _ = popup.webview.set_visible(true);
                    popup.visible = true;
                    if let Some(hwnd) = popup.hwnd {
                        raise_hwnd(hwnd);
                    }
                }
                if fresh {
                    let _ = popup.webview.focus();
                }
            }
        }
    }

    /// The extension page reported its content size.
    pub fn set_ext_popup_size(&mut self, width: f32, height: f32) {
        if let Some(popup) = self.extension_popup.as_mut() {
            let width = width.round().clamp(200.0, 800.0);
            let height = height.round().clamp(60.0, 640.0);
            popup.width = width;
            popup.height = height;
        }
    }

    pub fn hide_extension_popup(&mut self) {
        if let Some(popup) = self.extension_popup.as_mut() {
            if popup.visible {
                let _ = popup.webview.set_visible(false);
                popup.visible = false;
            }
            popup.last_rect = None;
        }
        self.popup_open_id = None;
    }

    // ── Store install (background download + unpack) ─────────────────────────

    /// Start installing an extension from a store. The download and unpack run
    /// on a background thread; the result arrives as `StoreInstallReady` so
    /// the window never freezes during the install.
    pub fn start_store_install(&mut self, store: Store, id: &str) -> bool {
        let id = id.trim().to_ascii_lowercase();
        if !config::valid_extension_id(&id) || self.pending_install.is_some() {
            return false;
        }
        self.refresh_extensions();
        if let Some(existing) = self.extensions_snapshot().iter().find(|ext| ext.id == id) {
            let message = self.language.extension_already_installed(&existing.name);
            self.show_store_toast(&message, false);
            self.extension_notice = Some((false, message));
            self.reload_internal(&[TabKind::Settings]);
            return false;
        }
        self.pending_install = Some(id.clone());
        self.pending_store_tab = self.active_tab().and_then(|tab| {
            let matches_store = tab.kind == TabKind::Web
                && extensions::store_extension_from_url(&tab.url)
                    .map(|candidate| candidate.id.eq_ignore_ascii_case(&id))
                    .unwrap_or(false);
            matches_store.then_some(tab.id)
        });
        self.extension_notice = None;
        self.reload_internal(&[TabKind::Settings]);
        let proxy = self.proxy.clone();
        let install_id = id.clone();
        std::thread::spawn(move || {
            let result = extensions::prepare_store_crx(store, &install_id);
            let _ = proxy.send_event(UserEvent::Browser(BrowserEvent::StoreInstallReady {
                id: install_id,
                result,
            }));
        });
        true
    }

    /// Install the extension whose store page is open in the active tab. The
    /// id comes from the page, so it is checked against the tab URL first.
    pub fn store_install_from_page(&mut self, id: &str) -> bool {
        let Some(candidate) = self.store_candidate() else {
            return false;
        };
        if !candidate.id.eq_ignore_ascii_case(id.trim()) {
            return false;
        }
        self.start_store_install(candidate.store, &candidate.id)
    }

    /// Background download finished: register the extension with WebView2.
    pub fn finish_store_install(
        &mut self,
        id: &str,
        result: Result<extensions::PreparedExtension, String>,
    ) {
        if self.pending_install.as_deref() != Some(id) {
            return;
        }
        self.pending_install = None;
        let store_tab = self.pending_store_tab.take();
        let outcome = match result {
            Ok(prepared) => {
                let raw = self
                    .tabs
                    .get(self.active)
                    .or_else(|| self.tabs.first())
                    .map(|tab| tab.webview.webview());
                match raw {
                    Some(raw) => extensions::add_prepared(&raw, &prepared),
                    None => Err("No web view is available to install the extension.".to_string()),
                }
            }
            Err(error) => Err(error),
        };
        match outcome {
            Ok(info) => {
                let message = self.language.extension_installed(&info.name);
                self.show_store_toast(&message, false);
                self.extension_notice = Some((false, message));
                self.refresh_extensions();
                self.reload_internal(&[TabKind::Settings]);
                // Reload the store page that started the install so its button
                // shows "Remove from Chrome", even if the user switched tabs or
                // the extension opened its own tab during the download.
                let store_index = store_tab.and_then(|tab_id| {
                    self.tabs.iter().position(|tab| {
                        tab.id == tab_id
                            && tab.kind == TabKind::Web
                            && extensions::store_extension_from_url(&tab.url)
                                .map(|candidate| candidate.id == id)
                                .unwrap_or(false)
                    })
                });
                if let Some(index) = store_index {
                    if let Some(tab) = self.tabs.get_mut(index) {
                        tab.loading = true;
                        let _ = tab.webview.reload();
                    }
                } else if self
                    .store_candidate()
                    .map(|candidate| candidate.id == id)
                    .unwrap_or(false)
                {
                    self.reload_active();
                }
            }
            Err(error) => {
                let message = self.language.extension_install_error(&error);
                self.show_store_toast(&message, true);
                self.extension_notice = Some((true, message));
                self.reload_internal(&[TabKind::Settings]);
            }
        }
    }

    /// Show a toast inside the active web page (store pages only).
    fn show_store_toast(&self, message: &str, is_error: bool) {
        if let Some(tab) = self.active_tab() {
            if tab.kind == TabKind::Web {
                let script = extensions::store_toast_script(message, is_error);
                let _ = tab.webview.evaluate_script(&script);
            }
        }
    }

    /// Fill empty login page names from the browser history (exact URL first,
    /// then any page on the same host).
    fn enrich_login_page_names(&self, logins: &mut [NewLogin], extra_history: &[HistoryEntry]) {
        if logins.iter().all(|login| !login.page_name.trim().is_empty()) {
            return;
        }
        let mut titles: Vec<(&str, &str)> = Vec::new();
        for entry in extra_history.iter().chain(self.history.entries().iter()) {
            let title = entry.title.trim();
            if !title.is_empty() {
                titles.push((entry.url.as_str(), title));
            }
        }
        for login in logins.iter_mut() {
            if !login.page_name.trim().is_empty() {
                continue;
            }
            if let Some((_, title)) = titles.iter().find(|(url, _)| *url == login.url) {
                login.page_name = (*title).to_string();
                continue;
            }
            let Some(host) = host_of_url(&login.url) else {
                continue;
            };
            if let Some((_, title)) = titles
                .iter()
                .find(|(url, _)| host_of_url(url).as_deref() == Some(host.as_str()))
            {
                login.page_name = (*title).to_string();
            }
        }
    }

    // ── Password CSV and session JSON import ─────────────────────────────────
    fn read_import_file(&mut self, path: &Path, error_key: fn(Language, &str) -> String) -> Option<String> {
        const MAX_IMPORT_BYTES: u64 = 20 * 1024 * 1024;
        let too_large = self.language.import_file_too_large().to_string();
        let result = std::fs::metadata(path)
            .map_err(|error| error.to_string())
            .and_then(|meta| {
                if meta.len() > MAX_IMPORT_BYTES {
                    Err(too_large)
                } else {
                    std::fs::read(path).map_err(|error| error.to_string())
                }
            });
        match result {
            Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
            Err(error) => {
                let message = error_key(self.language, &error);
                self.import_notice = Some((true, message));
                self.reload_internal(&[TabKind::Settings]);
                None
            }
        }
    }

    pub fn import_passwords_csv(&mut self, parent: Option<isize>) {
        self.settings_tab = SettingsTab::Sync;
        self.extension_notice = None;
        let Some(file) = dialogs::pick_file(
            parent,
            self.language.sync_csv_dialog_title(),
            self.language.sync_csv_filter(),
            "*.csv",
        ) else {
            return;
        };
        let Some(text) = self.read_import_file(&file, Language::csv_import_error) else {
            return;
        };
        let parsed = sync::parse_password_csv(&text);
        let added = self.vault.add_logins("CSV", &parsed.logins);
        if added > 0 {
            self.vault.save();
        }
        let skipped = parsed.rows.saturating_sub(added);
        let message = self.language.csv_import_result(added, skipped);
        self.import_notice = Some((false, message));
        self.reload_internal(&[TabKind::Settings]);
    }

    pub fn import_sessions_json(&mut self, parent: Option<isize>) {
        self.settings_tab = SettingsTab::Sync;
        self.extension_notice = None;
        let Some(file) = dialogs::pick_file(
            parent,
            self.language.sync_json_dialog_title(),
            self.language.sync_json_filter(),
            "*.json",
        ) else {
            return;
        };
        let Some(text) = self.read_import_file(&file, Language::sessions_import_error) else {
            return;
        };
        let parsed = match sync::parse_cookie_json(&text) {
            Ok(parsed) => parsed,
            Err(error) => {
                let localized = match error.as_str() {
                    "The file is not valid JSON." => self.language.sessions_invalid_json().to_string(),
                    "The file does not contain a cookie list." => {
                        self.language.sessions_no_cookie_list().to_string()
                    }
                    other => other.to_string(),
                };
                let message = self.language.sessions_import_error(&localized);
                self.import_notice = Some((true, message));
                self.reload_internal(&[TabKind::Settings]);
                return;
            }
        };
        let (imported, _failed) = {
            let raw = self.tabs.get(self.active).map(|tab| tab.webview.webview());
            match raw {
                Some(raw) => sync::inject_cookies(&raw, &parsed.cookies),
                None => (0, parsed.cookies.len()),
            }
        };
        if imported > 0 {
            self.refresh_google_account();
        }
        let skipped = parsed.total.saturating_sub(imported);
        let message = self.language.sessions_import_result(imported, skipped);
        self.import_notice = Some((false, message));
        self.reload_internal(&[TabKind::Settings]);
    }

    /// Pin or unpin an extension from the toolbar panel.
    pub fn pin_extension(&mut self, id: &str, pinned: bool) -> bool {
        let exists = self.extensions_cache.iter().any(|ext| ext.id == id);
        if !exists || !config::valid_extension_id(id) {
            return false;
        }
        if pinned {
            if !self.pinned_extensions.iter().any(|item| item == id) {
                if self.pinned_extensions.len() >= 4 {
                    return false;
                }
                self.pinned_extensions.push(id.to_string());
            }
        } else {
            self.pinned_extensions.retain(|item| item != id);
        }
        for ext in &mut self.extensions_cache {
            if ext.id == id {
                ext.pinned = pinned;
            }
        }
        true
    }

    /// Open the extension's options page (or its action popup when it has no
    /// options page) in a new tab.
    pub fn extension_url(&self, id: &str, popup_only: bool) -> Option<String> {
        let ext = self.extensions_cache.iter().find(|ext| ext.id == id)?;
        let page = if popup_only {
            ext.popup.as_deref().or(ext.configure_path())
        } else {
            ext.configure_path()
        }?;
        extensions::extension_page_url(id, page)
    }

    // ── Google account ───────────────────────────────────────────────────────
    pub fn google_linked(&self) -> bool {
        self.google_linked
    }

    pub fn refresh_google_account(&mut self) {
        let raw = self
            .tabs
            .get(self.active)
            .map(|tab| tab.webview.webview())
            .or_else(|| self.tabs.first().map(|tab| tab.webview.webview()));
        if let Some(raw) = raw {
            self.google_linked = account::has_google_session(&raw);
        }
    }

    pub fn google_logout(&mut self) -> bool {
        let raw = self
            .tabs
            .get(self.active)
            .map(|tab| tab.webview.webview())
            .or_else(|| self.tabs.first().map(|tab| tab.webview.webview()));
        let removed = match raw {
            Some(raw) => account::clear_google_session(&raw),
            None => 0,
        };
        self.google_linked = false;
        let active_id = self.active_id();
        for tab in &mut self.tabs {
            if tab.kind == TabKind::Web && Some(tab.id) != active_id {
                tab.needs_reload = true;
            }
        }
        if matches!(self.active_tab().map(|tab| tab.kind), Some(TabKind::Web)) {
            self.reload_active();
        }
        removed > 0
    }

    // ── Vault actions ────────────────────────────────────────────────────────
    pub fn delete_vault_login(&mut self, id: u64) -> bool {
        let changed = self.vault.delete_login(id);
        if changed {
            self.reload_internal(&[TabKind::Settings]);
        }
        changed
    }

    pub fn delete_vault_personal(&mut self, id: u64) -> bool {
        let changed = self.vault.delete_personal(id);
        if changed {
            self.reload_internal(&[TabKind::Settings]);
        }
        changed
    }

    pub fn clear_vault(&mut self) -> bool {
        let changed = self.vault.clear();
        if changed {
            self.reload_internal(&[TabKind::Settings]);
        }
        changed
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
        let language = self.language;
        // A tab opened directly with a URL starts from an empty document
        // (about:blank or an empty data: URL from the HTML loader) while its
        // real URL loads. Ignore that first blank navigation so the tab is
        // not turned into a start page.
        let lower_url = url.trim().to_ascii_lowercase();
        let empty_initial = lower_url.is_empty()
            || lower_url == "about:blank"
            || lower_url == "data:text/html,"
            || lower_url == "data:text/html;charset=utf-8;base64,";
        if let Some(tab) = self.tabs.iter().find(|tab| tab.id == id) {
            if tab.kind == TabKind::Web
                && tab.local_origin.is_none()
                && tab.loading
                && empty_initial
            {
                return;
            }
        }
        if is_start_url(url) {
            // Going back (or forward) to a local page: restore the tab state so
            // the address bar and the loading indicator clear instead of
            // keeping the last web URL.
            let mut needs_start_html = false;
            if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                if tab.kind == TabKind::Web {
                    let origin = tab.local_origin.take();
                    let restored = match origin {
                        Some(TabKind::History) => TabKind::History,
                        Some(TabKind::Downloads) => TabKind::Downloads,
                        Some(TabKind::Settings) => TabKind::Settings,
                        _ => TabKind::Start,
                    };
                    // A tab opened directly with a URL starts from an empty
                    // document, not from the start page.
                    needs_start_html = origin.is_none() && restored == TabKind::Start;
                    tab.kind = restored;
                    tab.url.clear();
                    tab.loading = false;
                    tab.title = match restored {
                        TabKind::Start => language.new_tab().to_string(),
                        other => other
                            .internal()
                            .map(|page| page.title(language).to_string())
                            .unwrap_or_default(),
                    };
                } else {
                    tab.loading = false;
                }
            }
            if needs_start_html {
                let html = self.html_for_kind(TabKind::Start);
                if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                    let _ = tab.webview.load_html(&html);
                }
            }
            return;
        }
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            let was_internal = tab.kind.is_internal();
            if was_internal {
                tab.local_origin = Some(tab.kind);
            }
            let changed_url = tab.url != url;
            let fresh = was_internal || tab.title.trim().is_empty() || changed_url;
            tab.kind = TabKind::Web;
            tab.url = url.to_string();
            if changed_url {
                tab.loading = true;
            }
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
        // Saved logins and personal data: only offer the fill chip on sites
        // that have a saved login, and never inject the values otherwise.
        if let Some(script) = self.vault.fill_script(url) {
            if let Some(tab) = self.tabs.iter().find(|tab| tab.id == id) {
                let _ = tab.webview.evaluate_script(&script);
            }
        }
        // Keep the account button in sync after Google pages load.
        if url.contains("google.com") {
            self.refresh_google_account();
        }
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

fn load_quick_note() -> String {
    config::data_file("quick_note.txt")
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|text| text.chars().take(1500).collect())
        .unwrap_or_default()
}

fn load_widget_prefs() -> String {
    let value = config::data_file("widgets.txt")
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default()
        .trim()
        .to_string();
    let all = "apps,note,privacy";
    if value.is_empty() {
        return String::new();
    }
    let mut seen: Vec<&str> = Vec::new();
    for part in value.split(',') {
        let part = part.trim().to_ascii_lowercase();
        let name = match part.as_str() {
            "apps" => "apps",
            "note" => "note",
            "privacy" => "privacy",
            _ => continue,
        };
        if !seen.contains(&name) {
            seen.push(name);
        }
    }
    if seen.is_empty() {
        "none".to_string()
    } else if seen.len() == 3 && all.split(',').all(|name| seen.contains(&name)) {
        String::new()
    } else {
        seen.join(",")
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

/// Lower-case host of a URL without a leading `www.`.
fn host_of_url(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    Some(host.strip_prefix("www.").unwrap_or(&host).to_string())
}
