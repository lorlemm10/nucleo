use winit::event_loop::EventLoopProxy;
use winit::window::Window;
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::{NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder};

use crate::UserEvent;
use crate::engines::{EngineId, Target, clean_title, host_title, resolve_target};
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
      if (key === 't' || key === 'l' || key === 'w' || key === 'r') {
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

/// Events sent from WebView2 callbacks back to the winit event loop.
#[derive(Clone, Debug)]
pub enum BrowserEvent {
    Navigation { tab: u64, url: String },
    LoadFinished { tab: u64, url: String },
    StartLoaded { tab: u64 },
    Title { tab: u64, title: String },
    NewWindow { url: String },
    Shortcut { tab: u64, key: String },
    BlurChrome { tab: u64 },
    SelectEngine { engine: EngineId },
}

pub struct Tab {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub is_start: bool,
    pub loading: bool,
    pub can_back: bool,
    pub can_forward: bool,
    pub webview: WebView,
}

pub struct Browser {
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub engine: EngineId,
    next_id: u64,
    chrome_height: f32,
    last_rect: Option<Rect>,
    /// Kept alive for as long as the tabs exist; owns WebView2's user data folder.
    web_context: WebContext,
}

impl Browser {
    pub fn new(
        window: &Window,
        engine: EngineId,
        proxy: EventLoopProxy<UserEvent>,
    ) -> Result<Self, String> {
        let data_dir = crate::config::webview_data_dir();
        let _ = std::fs::create_dir_all(&data_dir);
        let mut browser = Self {
            tabs: Vec::new(),
            active: 0,
            engine,
            next_id: 1,
            chrome_height: BASE_CHROME_HEIGHT,
            last_rect: None,
            web_context: WebContext::new(Some(data_dir)),
        };
        browser.create_tab(window, None, &proxy, false)?;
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
        self.active_tab()
            .filter(|tab| !tab.is_start)
            .map(|tab| tab.url.clone())
            .unwrap_or_default()
    }

    pub fn window_title(&self) -> String {
        let page = self
            .active_tab()
            .map(|tab| tab.title.trim())
            .filter(|title| !title.is_empty())
            .unwrap_or("Nueva pestaña");
        format!("{page} — Núcleo")
    }

    fn rect_for(window: &Window, chrome_height: f32) -> Rect {
        let scale = window.scale_factor() as f64;
        let size = window.inner_size();
        let width = (size.width as f64 / scale).max(1.0);
        let height = (size.height as f64 / scale).max(1.0);
        let top = chrome_height as f64;
        Rect {
            position: LogicalPosition::new(0.0, top).into(),
            size: LogicalSize::new(width, (height - top).max(1.0)).into(),
        }
    }

    /// Keep every WebView under the Rust chrome and above the bottom edge.
    pub fn sync_layout(&mut self, window: &Window, chrome_height: f32) {
        self.chrome_height = chrome_height;
        let rect = Self::rect_for(window, chrome_height);
        if self.last_rect == Some(rect) {
            return;
        }
        self.last_rect = Some(rect);
        for tab in &self.tabs {
            let _ = tab.webview.set_bounds(rect);
        }
    }

    fn build_webview(
        window: &Window,
        web_context: &mut WebContext,
        id: u64,
        engine: EngineId,
        initial_url: Option<&str>,
        bounds: Rect,
        proxy: &EventLoopProxy<UserEvent>,
    ) -> wry::Result<WebView> {
        let p_nav = proxy.clone();
        let p_load = proxy.clone();
        let p_title = proxy.clone();
        let p_new = proxy.clone();
        let p_ipc = proxy.clone();

        let mut builder = WebViewBuilder::new_with_web_context(web_context)
            .with_bounds(bounds)
            .with_user_agent(USER_AGENT)
            .with_focused(false)
            .with_initialization_script_for_main_only(INIT_SCRIPT, true)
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
                            BrowserEvent::StartLoaded { tab: id }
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
            .with_ipc_handler(move |request| {
                let message = request.body().trim();
                let event = if message == "blur" {
                    Some(BrowserEvent::BlurChrome { tab: id })
                } else if let Some(key) = message.strip_prefix("shortcut:") {
                    Some(BrowserEvent::Shortcut {
                        tab: id,
                        key: key.to_string(),
                    })
                } else if let Some(value) = message.strip_prefix("engine:") {
                    EngineId::from_id(value).map(|engine| BrowserEvent::SelectEngine { engine })
                } else {
                    None
                };
                if let Some(event) = event {
                    let _ = p_ipc.send_event(UserEvent::Browser(event));
                }
            });

        builder = match initial_url {
            Some(url) => builder.with_url(url),
            None => builder.with_html(start_page_html(engine)),
        };
        builder.build_as_child(window)
    }

    /// Create a tab. `url = None` creates the local start page.
    pub fn create_tab(
        &mut self,
        window: &Window,
        url: Option<String>,
        proxy: &EventLoopProxy<UserEvent>,
        focus_webview: bool,
    ) -> Result<u64, String> {
        let id = self.next_id;
        self.next_id += 1;
        let bounds = Self::rect_for(window, self.chrome_height);
        self.last_rect = Some(bounds);

        let initial = url.as_deref().map(str::trim).filter(|url| !url.is_empty());
        let webview = Self::build_webview(
            window,
            &mut self.web_context,
            id,
            self.engine,
            initial,
            bounds,
            proxy,
        )
            .map_err(|error| format!("No se pudo crear la vista web: {error}"))?;

        for tab in &self.tabs {
            let _ = tab.webview.set_visible(false);
        }

        let (title, stored_url, is_start, loading) = match initial {
            Some(url) => (host_title(url), url.to_string(), false, true),
            None => ("Nueva pestaña".to_string(), String::new(), true, false),
        };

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
            is_start,
            loading,
            can_back: false,
            can_forward: false,
            webview,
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
        if let Some(old) = self.tabs.get(self.active) {
            let _ = old.webview.set_visible(false);
        }
        self.active = index;
        if let Some(tab) = self.tabs.get(index) {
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
            if let Some(tab) = self.tabs.get(self.active) {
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

    /// Navigate the active tab from raw address-bar or start-page text.
    pub fn navigate_active(&mut self, input: &str) -> bool {
        match resolve_target(input, self.engine) {
            Target::Start => {
                self.go_home();
                true
            }
            Target::Url(url) => {
                let Some(tab) = self.tabs.get_mut(self.active) else {
                    return false;
                };
                let was_fresh = tab.is_start || tab.title.is_empty() || tab.title == "Nueva pestaña";
                tab.is_start = false;
                tab.url = url.clone();
                if was_fresh {
                    tab.title = host_title(&url);
                }
                tab.loading = true;
                if let Err(error) = tab.webview.load_url(&url) {
                    eprintln!("No se pudo abrir {url}: {error}");
                    tab.loading = false;
                    return false;
                }
                true
            }
        }
    }

    pub fn go_home(&mut self) {
        let html = start_page_html(self.engine);
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.is_start = true;
            tab.url.clear();
            tab.title = "Nueva pestaña".to_string();
            tab.loading = false;
            let _ = tab.webview.load_html(&html);
        }
    }

    pub fn reload_active(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            if !tab.is_start {
                tab.loading = true;
            }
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
            if !tab.is_start {
                tab.loading = true;
            }
        }
    }

    pub fn forward_active(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            let _ = tab.webview.go_forward();
            if !tab.is_start {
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
        let html = start_page_html(engine);
        for tab in &mut self.tabs {
            if tab.is_start {
                tab.title = "Nueva pestaña".to_string();
                tab.loading = false;
                let _ = tab.webview.load_html(&html);
            }
        }
    }

    pub fn mark_start_loaded(&mut self, id: u64) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.is_start = true;
            tab.url.clear();
            tab.title = "Nueva pestaña".to_string();
            tab.loading = false;
        }
    }

    pub fn mark_navigation(&mut self, id: u64, url: &str) {
        if is_start_url(url) {
            return;
        }
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            let fresh = tab.is_start || tab.title.is_empty() || tab.title == "Nueva pestaña";
            tab.is_start = false;
            tab.url = url.to_string();
            if fresh {
                tab.title = host_title(url);
            }
        }
    }

    pub fn mark_loaded(&mut self, id: u64, url: &str) {
        if is_start_url(url) {
            self.mark_start_loaded(id);
            return;
        }
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.is_start = false;
            tab.url = url.to_string();
            tab.loading = false;
        }
    }

    pub fn set_title(&mut self, id: u64, title: &str) {
        let title = clean_title(title);
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        if tab.is_start {
            return;
        }
        tab.title = title;
    }
}

/// URLs that belong to the local start page.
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
