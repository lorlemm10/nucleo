use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::text::CCursorRange;
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId,
    Frame, Id, Key, Layout, Margin, Modifiers, Painter, Pos2, Rect, RichText, ScrollArea, Sense,
    Shape, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, pos2, vec2,
};
use url::Url;

use crate::ai;
use crate::browser::{BASE_CHROME_HEIGHT, Browser, ENGINE_ROW_HEIGHT, Tab, TabKind};
use crate::engines::EngineId;
use crate::extensions::Store;
use crate::overlay::{
    self, MenuOverlaySpec, OverlayExtension, OverlayKind, OverlayStore, OverlayStrings,
    OverlaySuggestion,
};
use crate::pages::InternalPage;

// ── Palette ──────────────────────────────────────────────────────────────────

// Google Chrome dark palette: #202124 shell, #292A2D panels, #35363A cards,
// #3C4043 borders, #E8EAED text, #9AA0A6 secondary and #8AB4F8 accent.
const C_BG: Color32 = Color32::from_rgb(32, 33, 36);
const C_NAV: Color32 = Color32::from_rgb(41, 42, 45);
const C_PANEL: Color32 = Color32::from_rgb(41, 42, 45);
const C_FIELD: Color32 = Color32::from_rgb(32, 33, 36);
const C_CARD: Color32 = Color32::from_rgb(53, 54, 58);
const C_HOVER: Color32 = Color32::from_rgb(60, 64, 67);
const C_BORDER: Color32 = Color32::from_rgb(60, 64, 67);
const C_BORDER_SOFT: Color32 = Color32::from_rgb(53, 54, 58);
const C_TEXT: Color32 = Color32::from_rgb(232, 234, 237);
const C_DIM: Color32 = Color32::from_rgb(154, 160, 166);
const C_FAINT: Color32 = Color32::from_rgb(128, 134, 139);
const C_RUST: Color32 = Color32::from_rgb(233, 101, 59);
const C_RUST_HOVER: Color32 = Color32::from_rgb(244, 122, 82);
const C_GREEN: Color32 = Color32::from_rgb(129, 201, 149);
const C_ACCENT: Color32 = Color32::from_rgb(138, 180, 248);
const C_ACCENT_HOVER: Color32 = Color32::from_rgb(168, 199, 250);
const C_BLUE_FILL: Color32 = Color32::from_rgb(26, 115, 232);
const C_BLUE_FILL_HOVER: Color32 = Color32::from_rgb(27, 102, 201);
const ASSISTANT_PANEL_WIDTH: f32 = 380.0;

const TAB_BAR_H: f32 = 42.0;
const NAV_BAR_H: f32 = 56.0;
const CARD_GAP: f32 = 10.0;
const MENU_PANEL_WIDTH: f32 = 300.0;
const EXT_MENU_MAX_ROWS: usize = 5;
const SUGGESTION_ROW_H: f32 = 46.0;
const SUGGESTION_MAX_ROWS: usize = 8;

/// One message in the Assistant side panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssistantRole {
    User,
    Assistant,
    Error,
}

#[derive(Clone, Debug)]
pub struct AssistantMessage {
    pub role: AssistantRole,
    pub text: String,
    pub meta: Option<String>,
}

// ── Actions emitted by the UI ────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub enum UiAction {
    Navigate(String),
    NewTab,
    CloseTab(usize),
    SelectTab(usize),
    Back,
    Forward,
    Reload,
    Stop,
    Home,
    SelectEngine(EngineId),
    OpenInternal(InternalPage),
    ToggleAdblock,
    RefreshExtensions,
    RefreshAccount,
    GoogleSignIn,
    GoogleLogout,
    OpenAccountPage,
    /// Ask the Assistant to summarize, list key points, translate or chat.
    AssistantTask { task: ai::Task, question: String },
    /// Save a new API key for the Assistant.
    SaveAiKey(String),
    /// Remove the saved API key and go back to offline summaries.
    ClearAiKey,
    /// Open an address in a new background-free tab (Assistant key page).
    OpenNewTabUrl(String),
    OpenExtension { id: String, popup_only: bool },
    FocusContent,
    FocusOmnibox,
}

// ── UI state ─────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SuggestionKind {
    History,
    Bookmark,
    Search,
    Google,
}

#[derive(Clone, Debug)]
struct Suggestion {
    kind: SuggestionKind,
    title: String,
    subtitle: String,
    /// URL to open, or the query to search for Google suggestions.
    target: String,
}

pub struct UiState {
    pub omnibox: String,
    pub editing: bool,
    pub engine_menu_open: bool,
    pub menu_open: bool,
    pub extensions_open: bool,
    pub favorites_open: bool,
    pub account_open: bool,
    pub assistant_open: bool,
    pub assistant_messages: Vec<AssistantMessage>,
    pub assistant_input: String,
    pub assistant_pending: bool,
    pub assistant_show_key: bool,
    pub assistant_key_input: String,
    pub assistant_key_error: bool,
    assistant_focus: bool,
    /// Index of the Assistant message currently receiving stream fragments.
    assistant_streaming: Option<usize>,
    /// Extension waiting for the uninstall confirmation inside the popup.
    pub ext_confirm: Option<String>,
    /// Extension whose action popup panel is open (small panel below the toolbar).
    pub extension_popup: Option<String>,
    pub(crate) focus_request: bool,
    pub(crate) select_all: bool,
    last_tab_id: Option<u64>,
    last_chrome_click: Option<Instant>,
    suggest_last_input: String,
    suggest_selected: Option<usize>,
    suggest_dismissed: bool,
    suggest_pending: Option<(String, Instant)>,
    suggest_requested_query: String,
    google_query: String,
    google_items: Vec<String>,
}

impl UiState {
    pub fn new() -> Self {
        Self {
            omnibox: String::new(),
            editing: false,
            engine_menu_open: false,
            menu_open: false,
            extensions_open: false,
            favorites_open: false,
            account_open: false,
            assistant_open: false,
            assistant_messages: Vec::new(),
            assistant_input: String::new(),
            assistant_pending: false,
            assistant_show_key: false,
            assistant_key_input: String::new(),
            assistant_key_error: false,
            assistant_focus: false,
            assistant_streaming: None,
            ext_confirm: None,
            extension_popup: None,
            focus_request: false,
            select_all: false,
            last_tab_id: None,
            last_chrome_click: None,
            suggest_last_input: String::new(),
            suggest_selected: None,
            suggest_dismissed: false,
            suggest_pending: None,
            suggest_requested_query: String::new(),
            google_query: String::new(),
            google_items: Vec::new(),
        }
    }

    /// Height of the Rust-drawn chrome at the top of the window. Only the
    /// inline engine picker grows it; the suggestions list, the extensions
    /// popup and extension panels float over the page in their own layer, so
    /// the page is never pushed down.
    pub fn chrome_height(&self, _browser: &Browser) -> f32 {
        let mut height = BASE_CHROME_HEIGHT;
        if self.engine_menu_open {
            height += ENGINE_ROW_HEIGHT;
        }
        height
    }

    /// Close the inline engine picker, the panels and the suggestion menu.
    pub fn close_overlays(&mut self) {
        self.engine_menu_open = false;
        self.menu_open = false;
        self.extensions_open = false;
        self.ext_confirm = None;
        self.extension_popup = None;
        self.favorites_open = false;
        self.account_open = false;
        self.suggest_selected = None;
        self.suggest_pending = None;
        self.suggest_dismissed = false;
    }

    /// Width of the right-hand panel when one is open; the WebView is narrowed
    /// so the egui-drawn panel stays visible next to the page. The extensions
    /// popup is drawn inline below the toolbar instead, so it does not count.
    pub fn side_panel_width(&self) -> f32 {
        if self.assistant_open {
            ASSISTANT_PANEL_WIDTH
        } else if self.menu_open || self.favorites_open || self.account_open {
            MENU_PANEL_WIDTH
        } else {
            0.0
        }
    }

    /// True when the Assistant panel is showing the page context.
    pub fn assistant_history(&self) -> Vec<ai::HistoryTurn> {
        let mut messages = &self.assistant_messages[..];
        // The last message is the pending user turn, added by the panel;
        // the current question is passed separately to the model.
        if let Some(last) = messages.last() {
            if last.role == AssistantRole::User {
                messages = &messages[..messages.len() - 1];
            }
        }
        messages
            .iter()
            .filter(|message| message.role != AssistantRole::Error)
            .map(|message| ai::HistoryTurn {
                from_user: message.role == AssistantRole::User,
                text: message.text.clone(),
            })
            .collect()
    }

    pub fn assistant_push(&mut self, role: AssistantRole, text: String, meta: Option<String>) {
        self.assistant_messages.push(AssistantMessage { role, text, meta });
    }

    /// Append a stream fragment to the Assistant reply, creating the message
    /// on the first fragment so the text appears word by word.
    pub fn assistant_stream_delta(&mut self, delta: &str, meta: &str) {
        if delta.is_empty() {
            return;
        }
        if let Some(index) = self.assistant_streaming {
            if let Some(message) = self.assistant_messages.get_mut(index) {
                if message.role == AssistantRole::Assistant {
                    message.text.push_str(delta);
                    return;
                }
            }
        }
        self.assistant_messages.push(AssistantMessage {
            role: AssistantRole::Assistant,
            text: delta.to_string(),
            meta: Some(meta.to_string()),
        });
        self.assistant_streaming = Some(self.assistant_messages.len() - 1);
    }

    /// Replace the streamed text with the final answer (or add it if the
    /// server sent no fragments).
    pub fn assistant_stream_finish(&mut self, answer: String, meta: Option<String>) {
        if let Some(index) = self.assistant_streaming.take() {
            if let Some(message) = self.assistant_messages.get_mut(index) {
                if message.role == AssistantRole::Assistant {
                    message.text = answer;
                    if meta.is_some() {
                        message.meta = meta;
                    }
                    return;
                }
            }
        }
        self.assistant_push(AssistantRole::Assistant, answer, meta);
    }

    /// Stop streaming and show the error. Any partial answer stays visible.
    pub fn assistant_stream_error(&mut self, error: String) {
        self.assistant_streaming = None;
        self.assistant_push(AssistantRole::Error, error, None);
    }

    pub fn focus_assistant_input(&mut self) {
        self.assistant_focus = true;
    }

    pub fn on_ai_key_saved(&mut self) {
        self.assistant_key_input.clear();
        self.assistant_key_error = false;
        self.assistant_show_key = false;
        self.assistant_focus = true;
    }

    pub fn on_ai_key_removed(&mut self) {
        self.assistant_key_input.clear();
        self.assistant_key_error = false;
        self.assistant_show_key = false;
        self.assistant_focus = true;
    }

    // ── Omnibox suggestions ────────────────────────────────────────────────

    fn reset_suggestions(&mut self, input: &str) {
        let trimmed = input.trim().to_string();
        if trimmed == self.suggest_last_input {
            return;
        }
        self.suggest_last_input = trimmed.clone();
        self.suggest_selected = None;
        self.suggest_dismissed = false;
        self.google_query.clear();
        self.google_items.clear();
        self.suggest_requested_query.clear();
        self.suggest_pending = if should_fetch_google(&trimmed) {
            Some((trimmed, Instant::now() + Duration::from_millis(120)))
        } else {
            None
        };
    }

    /// Query to send to Google's autocomplete endpoint, if the typing pause
    /// has elapsed and the query is new. Called by the app loop after a frame.
    pub fn take_google_request(&mut self) -> Option<String> {
        if !self.editing {
            self.suggest_pending = None;
            return None;
        }
        let (query, due) = self.suggest_pending.as_ref()?;
        if Instant::now() < *due {
            return None;
        }
        let query = query.clone();
        self.suggest_pending = None;
        if query.is_empty() || !should_fetch_google(&query) || query == self.suggest_requested_query {
            return None;
        }
        self.suggest_requested_query = query.clone();
        Some(query)
    }

    /// Store the Google suggestions for a query (called from the app loop).
    pub fn on_suggestions(&mut self, query: String, items: Vec<String>) {
        if query != self.suggest_requested_query {
            return;
        }
        self.google_query = query;
        self.google_items = items;
    }

    pub fn suggestions_open(&self, browser: &Browser) -> bool {
        self.editing && !self.suggest_dismissed && !self.suggestion_list(browser).is_empty()
    }

    /// Hover from the overlay page moves the keyboard selection.
    pub fn set_suggest_hover(&mut self, browser: &Browser, index: usize) -> bool {
        if !self.suggestions_open(browser) {
            return false;
        }
        if index >= self.suggestion_list(browser).len() || self.suggest_selected == Some(index) {
            return false;
        }
        self.suggest_selected = Some(index);
        true
    }

    /// Pick a suggestion clicked in the overlay page.
    pub fn pick_suggestion(&mut self, browser: &Browser, index: usize) -> Option<String> {
        if !self.suggestions_open(browser) {
            return None;
        }
        let target = self.suggestion_list(browser).get(index)?.target.clone();
        self.suggest_selected = None;
        self.suggest_dismissed = false;
        self.suggest_pending = None;
        self.editing = false;
        Some(target)
    }

    /// What the floating overlay layer must show right now: the extensions
    /// popup, the address-bar suggestions, or nothing.
    pub fn overlay_spec(&self, browser: &Browser) -> Option<MenuOverlaySpec> {
        if self.extensions_open {
            return Some(self.extensions_overlay_spec(browser));
        }
        if self.suggestions_open(browser) {
            let suggestions = self.suggestion_list(browser);
            let items: Vec<OverlaySuggestion> = suggestions
                .iter()
                .map(|item| OverlaySuggestion {
                    kind: match item.kind {
                        SuggestionKind::History => "history",
                        SuggestionKind::Bookmark => "bookmark",
                        SuggestionKind::Search => "search",
                        SuggestionKind::Google => "google",
                    },
                    title: item.title.clone(),
                    subtitle: item.subtitle.clone(),
                })
                .collect();
            let selected = self.suggest_selected.filter(|index| *index < items.len());
            let estimate = 10.0 + items.len() as f32 * SUGGESTION_ROW_H;
            return Some(MenuOverlaySpec {
                kind: OverlayKind::Suggestions,
                payload: overlay::suggestions_payload(&items, selected),
                estimate_height: estimate,
            });
        }
        None
    }

    fn extensions_overlay_spec(&self, browser: &Browser) -> MenuOverlaySpec {
        let lang = browser.language;
        let list = browser.extensions_snapshot();
        let visible = list.len().min(EXT_MENU_MAX_ROWS);
        let extensions: Vec<OverlayExtension> = list
            .iter()
            .take(visible)
            .map(|extension| OverlayExtension {
                id: extension.id.clone(),
                name: extension.name.clone(),
                enabled: extension.enabled,
                pinned: extension.pinned,
                has_popup: extension.popup.is_some(),
                has_options: extension.options_page.is_some(),
            })
            .collect();
        let confirm = self.ext_confirm.as_deref().and_then(|id| {
            list.iter()
                .find(|extension| extension.id == id)
                .map(|extension| (extension.id.as_str(), extension.name.as_str()))
        });
        let installing = browser.installing_extension();
        let store = browser.store_candidate().map(|candidate| OverlayStore {
            title: match candidate.store {
                Store::Chrome => "Chrome Web Store",
                Store::Edge => "Edge Add-ons",
            }
            .to_string(),
            id: candidate.id.clone(),
            installed: list.iter().any(|extension| extension.id == candidate.id),
            installing: installing == Some(candidate.id.as_str()),
        });
        let strings = OverlayStrings {
            title: lang.extensions_panel_title().to_string(),
            empty: lang.extensions_panel_empty().to_string(),
            manage: lang.extensions_manage().to_string(),
            more: if list.len() > visible {
                Some(lang.extensions_more(list.len() - visible))
            } else {
                None
            },
            pin: lang.extensions_pin().to_string(),
            unpin: lang.extensions_unpin().to_string(),
            configure: lang.extensions_configure().to_string(),
            uninstall: lang.extensions_uninstall().to_string(),
            install: lang.extensions_install().to_string(),
            installed: lang.extensions_installed().to_string(),
            installing: lang.extensions_installing().to_string(),
            confirm_title_template: lang.extensions_confirm_title_template().to_string(),
            confirm_text: lang.extensions_confirm_text().to_string(),
            confirm_yes: lang.extensions_confirm_yes().to_string(),
            confirm_no: lang.extensions_confirm_no().to_string(),
            close: lang.extensions_close().to_string(),
        };
        let notice = browser
            .extension_notice()
            .map(|(is_error, message)| (message, is_error));
        let mut estimate = 54.0;
        if notice.is_some() {
            estimate += 40.0;
        }
        if store.is_some() {
            estimate += 62.0;
        }
        estimate += if extensions.is_empty() { 44.0 } else { extensions.len() as f32 * 44.0 };
        estimate += 66.0;
        let payload = overlay::extensions_payload(
            &strings,
            notice,
            store.as_ref(),
            &extensions,
            confirm,
        );
        MenuOverlaySpec {
            kind: OverlayKind::Extensions,
            payload,
            estimate_height: estimate,
        }
    }

    fn suggestion_list(&self, browser: &Browser) -> Vec<Suggestion> {
        let query = self.omnibox.trim();
        // Keep the start page clean on a new tab: suggestions appear once the
        // user actually types in the Omnibox, not on the empty focused bar.
        if query.is_empty() {
            return Vec::new();
        }
        let q = query.to_lowercase();
        // (score, kind priority, item)
        let mut scored: Vec<(f64, u8, Suggestion)> = Vec::new();
        let max_recent = 1_800_000_000.0_f64;
        let recency = |timestamp: u64| -> f64 {
            ((timestamp as f64) / max_recent).clamp(0.0, 1.0) * 100.0
        };
        {
            for entry in browser.search_entries().iter().take(400) {
                if let Some(score) = match_score(&q, &entry.term, &entry.url) {
                    let target = if entry.url.is_empty() {
                        entry.term.clone()
                    } else {
                        entry.url.clone()
                    };
                    scored.push((
                        score + 25.0 + recency(entry.last_used) * 0.15,
                        3,
                        Suggestion {
                            kind: SuggestionKind::Search,
                            title: entry.term.clone(),
                            subtitle: target.clone(),
                            target,
                        },
                    ));
                }
            }
            for entry in browser.bookmark_entries().iter().take(1500) {
                if let Some(score) = match_score(&q, &entry.title, &entry.url) {
                    scored.push((
                        score + 10.0 + recency(entry.added_at) * 0.15,
                        2,
                        Suggestion {
                            kind: SuggestionKind::Bookmark,
                            title: if entry.title.trim().is_empty() {
                                host_of(&entry.url)
                            } else {
                                entry.title.clone()
                            },
                            subtitle: entry.url.clone(),
                            target: entry.url.clone(),
                        },
                    ));
                }
            }
            for entry in browser.history_entries().iter().take(3000) {
                if let Some(score) = match_score(&q, &entry.title, &entry.url) {
                    scored.push((
                        score + recency(entry.visited_at) * 0.15,
                        1,
                        Suggestion {
                            kind: SuggestionKind::History,
                            title: if entry.title.trim().is_empty() {
                                host_of(&entry.url)
                            } else {
                                entry.title.clone()
                            },
                            subtitle: entry.url.clone(),
                            target: entry.url.clone(),
                        },
                    ));
                }
            }
        }
        scored.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.1.cmp(&a.1))
        });
        let mut seen: HashSet<String> = HashSet::new();
        let mut out: Vec<Suggestion> = Vec::new();
        let local_limit = 6;
        for (_, _, item) in scored {
            if !seen.insert(item.target.to_lowercase()) {
                continue;
            }
            out.push(item);
            if out.len() >= local_limit {
                break;
            }
        }
        if !q.is_empty()
            && should_fetch_google(query)
            && self.google_query.eq_ignore_ascii_case(query)
        {
            for item in &self.google_items {
                if out.len() >= SUGGESTION_MAX_ROWS {
                    break;
                }
                let text = item.trim();
                if text.is_empty() {
                    continue;
                }
                out.push(Suggestion {
                    kind: SuggestionKind::Google,
                    title: text.to_string(),
                    subtitle: String::new(),
                    target: text.to_string(),
                });
            }
        }
        out.truncate(SUGGESTION_MAX_ROWS);
        out
    }

    /// Sync the address bar with the active tab unless the user is typing.
    pub fn prepare(&mut self, browser: &Browser) {
        let active_id = browser.active_id();
        let url = browser.active_display_url();
        if self.last_tab_id != active_id {
            self.last_tab_id = active_id;
            self.editing = false;
            self.engine_menu_open = false;
            self.menu_open = false;
            self.extensions_open = false;
            self.ext_confirm = None;
            self.extension_popup = None;
            self.favorites_open = false;
            self.omnibox = url;
            self.focus_request = false;
            self.select_all = false;
            self.suggest_dismissed = false;
            self.suggest_selected = None;
            self.suggest_pending = None;
        } else if !self.editing {
            self.omnibox = url;
        }
    }

    /// A new tab was created: focus the empty address bar and let the user type.
    pub fn begin_new_tab(&mut self, browser: &Browser) {
        self.last_tab_id = browser.active_id();
        self.editing = true;
        self.omnibox.clear();
        self.focus_request = true;
        self.select_all = false;
        self.engine_menu_open = false;
        self.menu_open = false;
        self.extensions_open = false;
        self.ext_confirm = None;
        self.extension_popup = None;
        self.favorites_open = false;
        self.suggest_dismissed = false;
        self.suggest_selected = None;
        self.suggest_pending = None;
        self.suggest_last_input.clear();
        self.google_query.clear();
        self.google_items.clear();
    }

    /// Ctrl+L or clicking the address bar: show the current URL, selected.
    pub fn focus_omnibox(&mut self, browser: &Browser) {
        self.last_tab_id = browser.active_id();
        self.editing = true;
        self.omnibox = browser.active_display_url();
        self.focus_request = true;
        self.select_all = true;
        self.engine_menu_open = false;
        self.menu_open = false;
        self.extensions_open = false;
        self.ext_confirm = None;
        self.extension_popup = None;
        self.favorites_open = false;
        self.suggest_dismissed = false;
        self.suggest_selected = None;
    }

    /// Drop editing state and copy the active URL into the address bar.
    pub fn sync_to_active(&mut self, browser: &Browser) {
        self.last_tab_id = browser.active_id();
        self.editing = false;
        self.omnibox = browser.active_display_url();
        self.focus_request = false;
        self.select_all = false;
        self.engine_menu_open = false;
        self.menu_open = false;
        self.extensions_open = false;
        self.ext_confirm = None;
        self.extension_popup = None;
        self.favorites_open = false;
        self.suggest_selected = None;
        self.suggest_dismissed = false;
        self.suggest_pending = None;
    }

    pub fn on_blur_from_page(&mut self, browser: &Browser) {
        // Clicking the Rust-drawn chrome also blurs the WebView. Ignore that
        // blur so the popup/toolbar action started by the click stays open.
        if self
            .last_chrome_click
            .map_or(false, |at| at.elapsed() < Duration::from_millis(350))
        {
            return;
        }
        // Do not close the right-hand side panels here: clicking their button
        // blurs the WebView, so closing on blur would make them impossible to
        // open. The floating menus and extension panels do close, like in
        // Chrome and Brave.
        if self.editing {
            self.editing = false;
            self.omnibox = browser.active_display_url();
            self.focus_request = false;
            self.select_all = false;
            self.suggest_selected = None;
            self.suggest_pending = None;
        }
        self.extensions_open = false;
        self.ext_confirm = None;
        self.extension_popup = None;
    }

    pub fn on_engine_changed(&mut self, browser: &Browser, from_page: bool) {
        self.engine_menu_open = false;
        self.menu_open = false;
        self.extensions_open = false;
        self.ext_confirm = None;
        self.extension_popup = None;
        self.favorites_open = false;
        self.last_tab_id = browser.active_id();
        if from_page {
            self.editing = false;
            self.omnibox = browser.active_display_url();
            self.focus_request = false;
            self.select_all = false;
            self.suggest_selected = None;
            self.suggest_pending = None;
        } else if self.editing {
            // The user picked an engine while typing a query: keep the text
            // and put the caret back in the address bar.
            self.focus_request = true;
            self.select_all = false;
        }
    }
}

// ── Theme / fonts ────────────────────────────────────────────────────────────

pub fn configure_context(ctx: &egui::Context) {
            ctx.set_theme(egui::ThemePreference::Dark);

    let mut fonts = FontDefinitions::default();
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let font_dir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("Fonts");

    let load = |fonts: &mut FontDefinitions, key: &str, file: &str| -> bool {
        match std::fs::read(font_dir.join(file)) {
            Ok(bytes) => {
                fonts
                    .font_data
                    .insert(key.to_string(), Arc::new(FontData::from_owned(bytes)));
                true
            }
            Err(_) => false,
        }
    };

    if load(&mut fonts, "nucleo-regular", "segoeui.ttf") {
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "nucleo-regular".to_string());
    }

    let add_weight = |fonts: &mut FontDefinitions, family: &str, key: &str, file: &str| {
        let mut list = fallback.clone();
        if load(fonts, key, file) {
            list.insert(0, key.to_string());
        }
        fonts
            .families
            .insert(FontFamily::Name(family.into()), list);
    };
    add_weight(&mut fonts, "semibold", "nucleo-semibold", "seguisb.ttf");
    add_weight(&mut fonts, "bold", "nucleo-bold", "segoeuib.ttf");
    ctx.set_fonts(fonts);

    ctx.all_styles_mut(|style| {
        style.visuals.panel_fill = C_BG;
        style.visuals.dark_mode = true;
        style.visuals.window_fill = C_PANEL;
        style.visuals.extreme_bg_color = C_FIELD;
        style.visuals.text_edit_bg_color = Some(Color32::TRANSPARENT);
        style.visuals.weak_text_color = Some(C_FAINT);
        style.visuals.override_text_color = Some(C_TEXT);
        style.visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(138, 180, 248, 95);
        style.visuals.selection.stroke = Stroke::new(1.0, C_TEXT);
        style.visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
        style.visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        style.visuals.widgets.hovered.bg_fill = Color32::TRANSPARENT;
        style.visuals.widgets.hovered.weak_bg_fill = Color32::TRANSPARENT;
        style.visuals.widgets.active.bg_fill = Color32::TRANSPARENT;
        style.visuals.widgets.active.weak_bg_fill = Color32::TRANSPARENT;
        style.spacing.item_spacing = vec2(6.0, 6.0);
    });
}

// ── Drawing ──────────────────────────────────────────────────────────────────

impl UiState {
    pub fn draw(&mut self, ui: &mut Ui, browser: &Browser) -> Vec<UiAction> {
        let ctx = ui.ctx().clone();
        let full = ui.max_rect();
        let origin = full.min;
        let w = full.width();
        let h = full.height();
        let r = |x: f32, y: f32, ww: f32, hh: f32| {
            Rect::from_min_size(origin + vec2(x, y), vec2(ww, hh))
        };
        let painter = ui.painter().clone();
        let mut actions: Vec<UiAction> = Vec::new();
        let omni_id = Id::unique("nucleo_omnibox");
        let engine = browser.engine;
        let lang = browser.language;
        let accent = accent_color(engine);
        let assistant_w = if w >= 1120.0 { 104.0 } else { 34.0 };
        let top_assistant_rect = r(w - 12.0 - assistant_w, 7.0, assistant_w, 28.0);
        let menu_btn_rect = r(top_assistant_rect.min.x - origin.x - 6.0 - 28.0, 7.0, 28.0, 28.0);
        let account_btn_rect = r(menu_btn_rect.min.x - origin.x - 6.0 - 28.0, 7.0, 28.0, 28.0);

        // Global keyboard shortcuts (active while the Rust chrome has focus).
        let ctrl = Modifiers::COMMAND;
        let (k_new, k_close, k_bar, k_reload, k_back, k_forward, k_history, k_downloads) =
            ctx.input_mut(|i| {
                (
                    i.consume_key(ctrl, Key::T),
                    i.consume_key(ctrl, Key::W),
                    i.consume_key(ctrl, Key::L),
                    i.consume_key(ctrl, Key::R) || i.consume_key(Modifiers::NONE, Key::F5),
                    i.consume_key(Modifiers::ALT, Key::ArrowLeft),
                    i.consume_key(Modifiers::ALT, Key::ArrowRight),
                    i.consume_key(ctrl, Key::H),
                    i.consume_key(ctrl, Key::J),
                )
            });
        if k_bar {
            self.focus_omnibox(browser);
            actions.push(UiAction::FocusOmnibox);
        }
        if k_new {
            actions.push(UiAction::NewTab);
        }
        if k_close {
            actions.push(UiAction::CloseTab(browser.active));
        }
        if k_reload {
            actions.push(UiAction::Reload);
        }
        if k_back {
            actions.push(UiAction::Back);
        }
        if k_forward {
            actions.push(UiAction::Forward);
        }
        if k_history {
            self.menu_open = false;
            self.extensions_open = false;
            self.favorites_open = false;
            actions.push(UiAction::OpenInternal(InternalPage::History));
        }
        if k_downloads {
            self.menu_open = false;
            self.extensions_open = false;
            self.favorites_open = false;
            actions.push(UiAction::OpenInternal(InternalPage::Downloads));
        }

        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        if escape && self.suggestions_open(browser) {
            // First Esc only closes the suggestions list and keeps typing.
            self.suggest_dismissed = true;
            self.suggest_selected = None;
            ctx.request_repaint();
        } else if escape
            && (self.engine_menu_open
                || self.editing
                || self.menu_open
                || self.extensions_open
                || self.favorites_open
                || self.account_open
                || self.assistant_open)
        {
            let was_editing = self.editing;
            self.engine_menu_open = false;
            self.menu_open = false;
            self.extensions_open = false;
            self.ext_confirm = None;
            self.extension_popup = None;
            self.favorites_open = false;
            self.account_open = false;
            self.assistant_open = false;
            self.suggest_selected = None;
            self.suggest_dismissed = false;
            self.suggest_pending = None;
            if was_editing {
                self.editing = false;
                self.omnibox = browser.active_display_url();
                self.focus_request = false;
                self.select_all = false;
                ctx.memory_mut(|m| m.surrender_focus(omni_id));
            }
            actions.push(UiAction::FocusContent);
        }

        // Base chrome background: Chrome-style dark shell.
        painter.rect_filled(full, 0.0, C_BG);
        painter.rect_filled(r(0.0, 0.0, w, TAB_BAR_H), 0.0, C_BG);
        painter.rect_filled(r(0.0, TAB_BAR_H, w, NAV_BAR_H), 0.0, C_NAV);
        painter.line_segment(
            [
                origin + vec2(0.0, TAB_BAR_H + 0.5),
                origin + vec2(w, TAB_BAR_H + 0.5),
            ],
            Stroke::new(1.0, C_BORDER_SOFT),
        );
        if !self.engine_menu_open {
            painter.line_segment(
                [origin + vec2(0.0, 97.5), origin + vec2(w, 97.5)],
                Stroke::new(1.0, C_BORDER_SOFT),
            );
        }

        // ── Brand mark ───────────────────────────────────────────────────────
        let brand_rect = r(12.0, 6.0, 30.0, 30.0);
        let brand_resp = ui.interact(brand_rect, ui.scope_id().with("brand"), Sense::click());
        if brand_resp.hovered() {
            painter.rect_filled(brand_rect, CornerRadius::same(9), C_RUST_HOVER);
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        } else {
            painter.rect_filled(brand_rect, CornerRadius::same(9), C_RUST);
        }
        painter.line_segment(
            [
                pos2(brand_rect.min.x + 7.0, brand_rect.min.y + 3.0),
                pos2(brand_rect.max.x - 7.0, brand_rect.min.y + 3.0),
            ],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 70)),
        );
        painter.text(
            brand_rect.center() + vec2(0.0, -0.6),
            Align2::CENTER_CENTER,
            "N",
            bold(17.0),
            Color32::WHITE,
        );
        if brand_resp.clicked() {
            self.engine_menu_open = false;
            self.menu_open = false;
            self.extensions_open = false;
            self.favorites_open = false;
            self.account_open = false;
            actions.push(UiAction::Home);
        }

        // ── Tabs ─────────────────────────────────────────────────────────────
        let tabs_x = 48.0;
        let gap = 4.0;
        let tab_count = browser.tabs.len().max(1) as f32;
        let cluster_x = account_btn_rect.min.x - origin.x - 2.0;
        let available = (cluster_x - 40.0 - tabs_x).max(120.0);
        // Shrink tabs as needed so every open tab stays visible and never covers «+».
        let tab_w = ((available - gap * (tab_count - 1.0)) / tab_count).clamp(12.0, 228.0);
        let tab_top = 5.0;
        let tab_height = 32.0;

        for (index, tab) in browser.tabs.iter().enumerate() {
            let x = tabs_x + index as f32 * (tab_w + gap);
            let tab_rect = r(x, tab_top, tab_w, tab_height);
            let active_tab = index == browser.active;
            let tab_resp = ui.interact(tab_rect, ui.scope_id().with(("tab", tab.id)), Sense::click());
            let tab_hover = tab_resp.hovered();
            let compact = tab_w < 104.0;
            let tiny = tab_w < 46.0;

            let pill = CornerRadius::same(16);
            if active_tab {
                painter.rect_filled(tab_rect, pill, C_CARD);
                painter.rect_stroke(
                    tab_rect,
                    pill,
                    Stroke::new(1.0, C_BORDER),
                    StrokeKind::Inside,
                );
            } else if tab_hover {
                painter.rect_filled(tab_rect, pill, with_alpha(Color32::WHITE, 18));
            }

            // Close button. In tiny tabs it replaces the favicon on hover.
            let close_rect = if tiny {
                r(x + tab_w * 0.5 - 10.0, tab_top + 6.0, 20.0, 20.0)
            } else {
                r(x + tab_w - 26.0, tab_top + 6.0, 20.0, 20.0)
            };
            let close_resp = ui.interact(
                close_rect,
                ui.scope_id().with(("tab-close", tab.id)),
                Sense::click(),
            );
            let close_hover = close_resp.hovered();
            let show_close = if tiny {
                tab_hover || close_hover
            } else {
                active_tab || tab_hover || close_hover
            };

            // Favicon.
            if !(tiny && show_close) {
                let fav_x = if tiny {
                    x + tab_w * 0.5
                } else if compact {
                    x + 17.0
                } else {
                    x + 19.0
                };
                let fav_center = origin + vec2(fav_x, tab_top + 16.0);
                let fav_radius = if tiny {
                    5.5
                } else if compact {
                    7.0
                } else {
                    7.5
                };
                painter.circle_filled(fav_center, fav_radius, tab_accent(tab));
                if tab_w >= 24.0 {
                    painter.text(
                        fav_center + vec2(0.0, -0.4),
                        Align2::CENTER_CENTER,
                        favicon_initial(tab),
                        bold(8.5),
                        Color32::WHITE,
                    );
                }
            }

            if close_hover {
                painter.circle_filled(close_rect.center(), if tiny { 9.0 } else { 10.0 }, C_HOVER);
            }
            if show_close {
                let color = if close_hover {
                    C_TEXT
                } else if active_tab {
                    C_DIM
                } else {
                    C_FAINT
                };
                draw_icon(
                    &painter,
                    close_rect.center(),
                    if compact { 9.5 } else { 10.5 },
                    Icon::Close,
                    color,
                    1.6,
                );
            }

            // Title (hidden when tabs are too narrow to read it).
            if !compact {
                let title_font = if active_tab { semibold(13.0) } else { font(13.0) };
                let title_color = if active_tab || tab_hover { C_TEXT } else { C_DIM };
                let title_left = x + 32.0;
                let title_right = x + tab_w - if show_close { 29.0 } else { 11.0 };
                let title_width = (title_right - title_left).max(8.0);
                let title_text = if tab.title.trim().is_empty() {
                    lang.new_tab()
                } else {
                    tab.title.as_str()
                };
                let title = truncate_to_width(&painter, title_text, title_font.clone(), title_width);
                painter
                    .with_clip_rect(r(title_left - 1.0, tab_top + 1.0, title_width + 4.0, 30.0))
                    .text(
                        origin + vec2(title_left, tab_top + 16.5),
                        Align2::LEFT_CENTER,
                        title,
                        title_font,
                        title_color,
                    );
            }

            if close_resp.clicked() {
                actions.push(UiAction::CloseTab(index));
            } else if tab_resp.clicked() {
                actions.push(UiAction::SelectTab(index));
            } else if close_hover || tab_hover {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
        }

        // New tab button.
        let plus_x = (tabs_x + tab_count * tab_w + (tab_count - 1.0) * gap + 4.0)
            .min(cluster_x - 32.0);
        let plus_rect = r(plus_x, 8.0, 26.0, 26.0);
        let plus_resp = ui.interact(plus_rect, ui.scope_id().with("new-tab"), Sense::click());
        if plus_resp.hovered() {
            painter.rect_filled(plus_rect, CornerRadius::same(13), C_HOVER);
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        draw_icon(
            &painter,
            plus_rect.center(),
            12.5,
            Icon::Plus,
            if plus_resp.hovered() { C_TEXT } else { C_DIM },
            1.7,
        );
        if plus_resp.clicked() {
            self.engine_menu_open = false;
            self.menu_open = false;
            self.extensions_open = false;
            self.favorites_open = false;
            self.account_open = false;
            actions.push(UiAction::NewTab);
        }

        // Highlighted AI action in the top row.
        let top_asst_resp = ui
            .interact(top_assistant_rect, ui.scope_id().with("assistant-top"), Sense::click())
            .on_hover_text(lang.assistant());
        let top_asst_hover = top_asst_resp.hovered();
        painter.rect_filled(
            top_assistant_rect,
            CornerRadius::same(14),
            if top_asst_hover || self.assistant_open {
                C_BLUE_FILL_HOVER
            } else {
                C_BLUE_FILL
            },
        );
        if self.assistant_open {
            painter.rect_stroke(
                top_assistant_rect,
                CornerRadius::same(14),
                Stroke::new(1.2, C_ACCENT),
                StrokeKind::Inside,
            );
        }
        if assistant_w > 50.0 {
            let cy = top_assistant_rect.center().y;
            draw_icon(
                &painter,
                pos2(top_assistant_rect.min.x + 17.0, cy),
                13.5,
                Icon::Sparkle,
                Color32::WHITE,
                1.5,
            );
            painter.text(
                pos2(top_assistant_rect.min.x + 28.0, cy - 0.4),
                Align2::LEFT_CENTER,
                lang.assistant(),
                semibold(11.5),
                Color32::WHITE,
            );
        } else {
            draw_icon(
                &painter,
                top_assistant_rect.center(),
                14.0,
                Icon::Sparkle,
                Color32::WHITE,
                1.5,
            );
        }
        if top_asst_hover {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if top_asst_resp.clicked() {
            self.engine_menu_open = false;
            self.menu_open = false;
            self.extensions_open = false;
            self.ext_confirm = None;
            self.extension_popup = None;
            self.favorites_open = false;
            self.account_open = false;
            self.assistant_open = !self.assistant_open;
            self.editing = false;
            self.omnibox = browser.active_display_url();
            self.focus_request = false;
            self.select_all = false;
            self.suggest_selected = None;
            self.suggest_pending = None;
            ctx.memory_mut(|m| m.surrender_focus(omni_id));
            if self.assistant_open {
                self.assistant_focus = true;
                actions.push(UiAction::FocusOmnibox);
            } else {
                actions.push(UiAction::FocusContent);
            }
            ctx.request_repaint();
        }

        // ── Navigation buttons ───────────────────────────────────────────────
        let active_tab = browser.active_tab();
        let can_back = active_tab.map(|tab| tab.can_back).unwrap_or(false);
        let can_forward = active_tab.map(|tab| tab.can_forward).unwrap_or(false);
        let loading = active_tab.map(|tab| tab.loading).unwrap_or(false);
        let nav_items: [(Icon, bool, UiAction); 3] = [
            (Icon::Back, can_back, UiAction::Back),
            (Icon::Forward, can_forward, UiAction::Forward),
            (
                if loading { Icon::Close } else { Icon::Reload },
                true,
                if loading { UiAction::Stop } else { UiAction::Reload },
            ),
        ];
        for (i, (icon, enabled, action)) in nav_items.into_iter().enumerate() {
            let rect = r(12.0 + i as f32 * 36.0, 53.0, 34.0, 34.0);
            let resp = ui.interact(
                rect,
                ui.scope_id().with(("nav", i)),
                if enabled { Sense::click() } else { Sense::hover() },
            );
            let hovered = enabled && resp.hovered();
            if hovered {
                painter.rect_filled(rect, CornerRadius::same(11), C_HOVER);
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            let color = if !enabled {
                Color32::from_rgb(95, 99, 104)
            } else if hovered {
                C_TEXT
            } else {
                C_DIM
            };
            draw_icon(&painter, rect.center(), 17.5, icon, color, 1.75);
            if enabled && resp.clicked() {
                self.engine_menu_open = false;
                self.menu_open = false;
                self.extensions_open = false;
                self.favorites_open = false;
                actions.push(action);
            }
        }

                // ── Address bar ──────────────────────────────────────────────────────
        let ext_btn_rect = r(w - 12.0 - 34.0, 53.0, 34.0, 34.0);
        let downloads_btn_rect = r(ext_btn_rect.min.x - origin.x - 1.0 - 34.0, 53.0, 34.0, 34.0);
        let favorites_btn_rect = r(downloads_btn_rect.min.x - origin.x - 1.0 - 34.0, 53.0, 34.0, 34.0);
        let shield_btn_rect = r(12.0 + 3.0 * 36.0, 53.0, 34.0, 34.0);
        let engine_label = engine.name();
        let pinned_exts: Vec<_> = browser
            .extensions_snapshot()
            .iter()
            .filter(|extension| extension.pinned)
            .cloned()
            .collect();
        let right_limit = favorites_btn_rect.min.x - origin.x;
        let bar_x = 162.0;
        let min_bar = 170.0;
        let pin_room = (right_limit - 10.0 - min_bar - bar_x - 8.0).max(0.0);
        let pin_count = ((pin_room / 33.0).floor() as usize)
            .min(pinned_exts.len())
            .min(4);
        let pinned_start = right_limit - pin_count as f32 * 33.0 - 4.0;
        let bar_right = (if pin_count > 0 { pinned_start - 6.0 } else { right_limit - 6.0 })
            .max(bar_x + 120.0);
        let bar_rect = r(bar_x, 53.0, bar_right - bar_x, 34.0);
        let chip_w = if bar_right - bar_x > 420.0 { 114.0 } else { 44.0 };
        let chip_rect = r(bar_right - 5.0 - chip_w, 56.0, chip_w, 28.0);
        let bar_resp = ui.interact(bar_rect, omni_id.with("bar"), Sense::click());
        let bar_hover = bar_resp.hovered();
        let editing = self.editing;

        painter.rect_filled(bar_rect, CornerRadius::same(17), C_FIELD);
        painter.rect_stroke(
            bar_rect,
            CornerRadius::same(17),
            Stroke::new(
                if editing { 1.4 } else { 1.0 },
                if editing {
                    C_ACCENT
                } else if bar_hover {
                    Color32::from_rgb(95, 99, 104)
                } else {
                    C_BORDER
                },
            ),
            StrokeKind::Inside,
        );
        if editing {
            painter.rect_stroke(
                bar_rect.expand(2.0),
                CornerRadius::same(19),
                Stroke::new(1.5, Color32::from_rgba_unmultiplied(138, 180, 248, 52)),
                StrokeKind::Inside,
            );
        }

        // Left glyph: search on the start page, lock on HTTPS, globe otherwise.
        let icon_center = pos2(bar_rect.min.x + 20.0, bar_rect.center().y);
        let is_start = active_tab.map(|tab| tab.is_start()).unwrap_or(true);
        let is_https = active_tab
            .map(|tab| !tab.is_start() && tab.url.starts_with("https://"))
            .unwrap_or(false);
        if is_start {
            draw_icon(&painter, icon_center, 16.0, Icon::Search, C_ACCENT, 1.8);
        } else if is_https {
            draw_icon(&painter, icon_center, 15.5, Icon::Lock, C_GREEN, 1.7);
        } else {
            draw_icon(&painter, icon_center, 16.0, Icon::Globe, C_DIM, 1.6);
        }

        let text_rect = Rect::from_min_max(
            pos2(bar_rect.min.x + 38.0, bar_rect.min.y + 2.0),
            pos2(chip_rect.min.x - 6.0, bar_rect.max.y - 2.0),
        );

        let mut want_focus = self.focus_request;
        self.focus_request = false;
        let mut want_select_all = self.select_all;
        self.select_all = false;
        if want_focus {
            ctx.memory_mut(|m| m.request_focus(omni_id));
        }

        let enter_before = ctx.input(|i| i.key_pressed(Key::Enter));
        let had_omni_focus = ctx.memory(|m| m.has_focus(omni_id));

        // Suggestions shown this frame (used for arrow-key navigation and
        // for Enter when the user picked one with the keyboard).
        let all_suggestions = if self.editing {
            self.suggestion_list(browser)
        } else {
            Vec::new()
        };
        let (arrow_up, arrow_down) = if self.editing && !all_suggestions.is_empty() {
            ctx.input_mut(|i| {
                (
                    i.consume_key(Modifiers::NONE, Key::ArrowUp),
                    i.consume_key(Modifiers::NONE, Key::ArrowDown),
                )
            })
        } else {
            (false, false)
        };
        if arrow_down {
            let max = all_suggestions.len().saturating_sub(1);
            if self.suggest_dismissed {
                self.suggest_dismissed = false;
                self.suggest_selected = Some(0);
            } else {
                self.suggest_selected = Some(match self.suggest_selected {
                    None => 0,
                    Some(index) => (index + 1).min(max),
                });
            }
            ctx.request_repaint();
        }
        if arrow_up {
            let max = all_suggestions.len().saturating_sub(1);
            if self.suggest_dismissed {
                self.suggest_dismissed = false;
                self.suggest_selected = Some(max);
            } else {
                self.suggest_selected = Some(match self.suggest_selected {
                    None => max,
                    Some(index) => index.saturating_sub(1),
                });
            }
            ctx.request_repaint();
        }

        let placeholder = engine.placeholder(lang);
        let widget = TextEdit::singleline(&mut self.omnibox)
            .id(omni_id)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .background_color(Color32::TRANSPARENT)
            .text_color(C_TEXT)
            .font(font(14.5))
            .desired_width(f32::INFINITY)
            .align(Align2::LEFT_CENTER)
            .hint_text(
                RichText::new(placeholder)
                    .color(C_FAINT)
                    .font(font(14.5)),
            );
        let text_resp = ui.put(text_rect, widget);

        let clicked_bar = bar_resp.clicked();
        let clicked_text = text_resp.clicked();
        let gained_focus = text_resp.gained_focus();
        if (clicked_bar || clicked_text || gained_focus) && !self.editing {
            // First click on the address bar: enter edit mode and select all.
            self.editing = true;
            self.engine_menu_open = false;
            self.menu_open = false;
            self.extensions_open = false;
            self.favorites_open = false;
            want_focus = true;
            want_select_all = clicked_bar || clicked_text;
            self.suggest_dismissed = false;
            self.suggest_selected = None;
            let current = self.omnibox.clone();
            self.reset_suggestions(&current);
        } else if clicked_bar && !clicked_text {
            // Clicked the icon/padding of the bar while already editing.
            self.editing = true;
            want_focus = true;
            self.suggest_dismissed = false;
            self.suggest_selected = None;
        }
        if self.editing && (text_resp.changed() || self.omnibox.trim() != self.suggest_last_input) {
            let current = self.omnibox.clone();
            self.reset_suggestions(&current);
        }
        if clicked_bar || clicked_text {
            // Make sure the native window (not WebView2) owns the keyboard.
            actions.push(UiAction::FocusOmnibox);
        }

        if want_focus {
            ctx.memory_mut(|m| m.request_focus(omni_id));
            ctx.request_repaint();
        }
        if want_select_all {
            if let Some(mut state) = TextEdit::load_state(&ctx, omni_id) {
                state
                    .cursor
                    .set_char_range(Some(CCursorRange::select_all_str(&self.omnibox)));
                TextEdit::store_state(&ctx, omni_id, state);
            }
        }
        if (bar_resp.hovered() || text_rect.contains(ctx.pointer_interact_pos().unwrap_or(pos2(-1.0, -1.0))))
            && !text_resp.hovered()
        {
            ctx.set_cursor_icon(CursorIcon::Text);
        }

        if self.editing && enter_before && (had_omni_focus || text_resp.has_focus() || text_resp.lost_focus()) {
            let chosen = if self.suggest_dismissed {
                None
            } else {
                self.suggest_selected
                    .and_then(|index| all_suggestions.get(index))
                    .cloned()
            };
            if let Some(item) = chosen {
                self.suggest_selected = None;
                self.suggest_pending = None;
                self.editing = false;
                self.omnibox = item.target.clone();
                ctx.memory_mut(|m| m.surrender_focus(omni_id));
                actions.push(UiAction::Navigate(item.target));
            } else {
                self.suggest_pending = None;
                actions.push(UiAction::Navigate(self.omnibox.clone()));
            }
        }
        if self.editing {
            if let Some((_, due)) = &self.suggest_pending {
                let now = Instant::now();
                if *due > now {
                    ctx.request_repaint_after(*due - now);
                } else {
                    ctx.request_repaint();
                }
            }
        }

        // ── Engine chip inside the Omnibox ──────────────────────────────────
        let chip_resp = ui
            .interact(chip_rect, ui.scope_id().with("engine-pill"), Sense::click())
            .on_hover_text(format!("{} · {}", engine_label, lang.engine_picker_title()));
        let chip_hover = chip_resp.hovered();
        let chip_open = self.engine_menu_open;
        let chip_fill = if chip_open {
            blend(C_CARD, accent, 0.20)
        } else if chip_hover {
            blend(C_CARD, accent, 0.14)
        } else {
            blend(C_FIELD, accent, 0.10)
        };
        let chip_border = blend(
            C_BORDER,
            accent,
            if chip_open {
                0.90
            } else if chip_hover {
                0.65
            } else {
                0.34
            },
        );
        painter.rect_filled(chip_rect, CornerRadius::same(14), chip_fill);
        painter.rect_stroke(
            chip_rect,
            CornerRadius::same(14),
            Stroke::new(1.0, chip_border),
            StrokeKind::Inside,
        );
        if chip_w > 56.0 {
            draw_engine_icon(
                &painter,
                pos2(chip_rect.min.x + 15.0, chip_rect.center().y),
                7.5,
                engine,
                accent,
                1.6,
            );
            let label_room = chip_w - 26.0 - 16.0;
            let label = truncate_to_width(&painter, engine_label, semibold(11.0), label_room);
            painter.text(
                pos2(chip_rect.min.x + 25.0, chip_rect.center().y - 0.4),
                Align2::LEFT_CENTER,
                label,
                semibold(11.0),
                C_TEXT,
            );
            draw_icon(
                &painter,
                pos2(chip_rect.max.x - 12.0, chip_rect.center().y + 0.4),
                8.5,
                Icon::ChevronDown,
                C_DIM,
                1.6,
            );
        } else {
            draw_engine_icon(
                &painter,
                pos2(chip_rect.min.x + 15.0, chip_rect.center().y),
                7.5,
                engine,
                accent,
                1.6,
            );
            draw_icon(
                &painter,
                pos2(chip_rect.max.x - 14.0, chip_rect.center().y + 0.4),
                8.5,
                Icon::ChevronDown,
                C_DIM,
                1.6,
            );
        }
        if chip_hover {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if chip_resp.clicked() {
            self.menu_open = false;
            self.extensions_open = false;
            self.assistant_open = false;
            self.favorites_open = false;
            self.account_open = false;
            self.engine_menu_open = !self.engine_menu_open;
            ctx.request_repaint();
            // The Rust chrome (not WebView2) must own the keyboard so Esc and
            // the shortcuts keep working while the picker is open.
            actions.push(UiAction::FocusOmnibox);
            if !self.engine_menu_open && !self.editing {
                actions.push(UiAction::FocusContent);
            }
        }

        // ── Ad blocker button ────────────────────────────────────────────────
        let adblock_on = browser.adblock_enabled();
        let shield_resp = ui.interact(
            shield_btn_rect,
            ui.scope_id().with("adblock-button"),
            Sense::click(),
        )
        .on_hover_text(lang.adblock_toggle_hint(adblock_on));
        let shield_hover = shield_resp.hovered();
        if adblock_on {
            painter.rect_filled(
                shield_btn_rect,
                CornerRadius::same(11),
                blend(C_NAV, C_GREEN, if shield_hover { 0.22 } else { 0.12 }),
            );
            painter.rect_stroke(
                shield_btn_rect,
                CornerRadius::same(11),
                Stroke::new(1.0, blend(C_NAV, C_GREEN, if shield_hover { 0.9 } else { 0.5 })),
                StrokeKind::Inside,
            );
        } else if shield_hover {
            painter.rect_filled(shield_btn_rect, CornerRadius::same(11), C_HOVER);
        }
        let shield_color = if adblock_on {
            if shield_hover { Color32::from_rgb(168, 218, 181) } else { C_GREEN }
        } else if shield_hover {
            C_DIM
        } else {
            C_FAINT
        };
        draw_icon(&painter, shield_btn_rect.center(), 18.0, Icon::Shield, shield_color, 1.7);
        if !adblock_on {
            let c = shield_btn_rect.center();
            painter.line_segment(
                [c + vec2(-7.0, 7.0), c + vec2(7.0, -7.0)],
                Stroke::new(2.0, shield_color),
            );
        }
        if shield_hover {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if shield_resp.clicked() {
            self.engine_menu_open = false;
            self.menu_open = false;
            self.extensions_open = false;
            self.favorites_open = false;
            ctx.request_repaint();
            actions.push(UiAction::ToggleAdblock);
        }

        // ── Extensions button ────────────────────────────────────────────────
        let ext_resp = ui
            .interact(ext_btn_rect, ui.scope_id().with("extensions-button"), Sense::click())
            .on_hover_text(lang.extensions_panel_title());
        let ext_hover = ext_resp.hovered();
        if self.extensions_open {
            painter.rect_filled(ext_btn_rect, CornerRadius::same(11), blend(C_HOVER, C_ACCENT, 0.22));
            painter.rect_stroke(
                ext_btn_rect,
                CornerRadius::same(11),
                Stroke::new(1.0, blend(C_BORDER, C_ACCENT, 0.60)),
                StrokeKind::Inside,
            );
        } else if ext_hover {
            painter.rect_filled(ext_btn_rect, CornerRadius::same(11), C_HOVER);
        }
        draw_icon(
            &painter,
            ext_btn_rect.center(),
            17.5,
            Icon::Puzzle,
            if self.extensions_open {
                C_ACCENT
            } else if ext_hover {
                C_TEXT
            } else {
                C_DIM
            },
            1.7,
        );
        if ext_hover {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if ext_resp.clicked() {
            self.engine_menu_open = false;
            self.menu_open = false;
            self.assistant_open = false;
            self.favorites_open = false;
            self.account_open = false;
            self.extensions_open = !self.extensions_open;
            self.ext_confirm = None;
            self.extension_popup = None;
            self.editing = false;
            self.omnibox = browser.active_display_url();
            self.focus_request = false;
            self.select_all = false;
            ctx.memory_mut(|m| m.surrender_focus(omni_id));
            if self.extensions_open {
                actions.push(UiAction::RefreshExtensions);
            } else {
                actions.push(UiAction::FocusContent);
            }
            // Keep the keyboard on the native window so Esc closes the popup.
            actions.push(UiAction::FocusOmnibox);
            ctx.request_repaint();
        }

        // ── Favorites button ─────────────────────────────────────────────────
        let favorites_resp = ui
            .interact(favorites_btn_rect, ui.scope_id().with("favorites-button"), Sense::click())
            .on_hover_text(lang.favorites());
        let favorites_hover = favorites_resp.hovered();
        if self.favorites_open {
            painter.rect_filled(favorites_btn_rect, CornerRadius::same(11), blend(C_HOVER, C_ACCENT, 0.22));
            painter.rect_stroke(
                favorites_btn_rect,
                CornerRadius::same(11),
                Stroke::new(1.0, blend(C_BORDER, C_ACCENT, 0.60)),
                StrokeKind::Inside,
            );
        } else if favorites_hover {
            painter.rect_filled(favorites_btn_rect, CornerRadius::same(11), C_HOVER);
        }
        draw_icon(
            &painter,
            favorites_btn_rect.center(),
            18.0,
            Icon::Star,
            if self.favorites_open {
                C_ACCENT
            } else if favorites_hover {
                C_TEXT
            } else {
                C_DIM
            },
            1.6,
        );
        if favorites_hover {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if favorites_resp.clicked() {
            self.engine_menu_open = false;
            self.menu_open = false;
            self.extensions_open = false;
            self.assistant_open = false;
            self.account_open = false;
            self.favorites_open = !self.favorites_open;
            self.ext_confirm = None;
            self.extension_popup = None;
            self.editing = false;
            self.omnibox = browser.active_display_url();
            self.focus_request = false;
            self.select_all = false;
            ctx.memory_mut(|m| m.surrender_focus(omni_id));
            actions.push(UiAction::FocusOmnibox);
            if !self.favorites_open {
                actions.push(UiAction::FocusContent);
            }
            ctx.request_repaint();
        }

        // ── Downloads button ─────────────────────────────────────────────────
        let downloads_resp = ui
            .interact(downloads_btn_rect, ui.scope_id().with("downloads-button"), Sense::click())
            .on_hover_text(lang.downloads());
        let downloads_hover = downloads_resp.hovered();
        if downloads_hover {
            painter.rect_filled(downloads_btn_rect, CornerRadius::same(11), C_HOVER);
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        draw_icon(
            &painter,
            downloads_btn_rect.center(),
            17.5,
            Icon::Download,
            if downloads_hover { C_TEXT } else { C_DIM },
            1.7,
        );
        if downloads_resp.clicked() {
            self.engine_menu_open = false;
            self.menu_open = false;
            self.extensions_open = false;
            self.assistant_open = false;
            self.favorites_open = false;
            self.account_open = false;
            actions.push(UiAction::OpenInternal(InternalPage::Downloads));
        }

        // ── Pinned extension shortcuts ───────────────────────────────────────
        for (index, extension) in pinned_exts.iter().take(pin_count).enumerate() {
            let x = pinned_start + index as f32 * 33.0;
            let rect = r(x, 55.0, 30.0, 30.0);
            let resp = ui
                .interact(rect, ui.scope_id().with(("pinned-ext", extension.id.as_str())), Sense::click())
                .on_hover_text(format!("{} (v{})", extension.name, extension.version));
            let hovered = resp.hovered();
            painter.rect_filled(
                rect,
                CornerRadius::same(9),
                if hovered { C_HOVER } else { C_CARD },
            );
            painter.rect_stroke(
                rect,
                CornerRadius::same(9),
                Stroke::new(1.0, if hovered { C_BORDER } else { C_BORDER_SOFT }),
                StrokeKind::Inside,
            );
            if !extension.enabled {
                painter.rect_filled(rect, CornerRadius::same(9), Color32::from_rgba_unmultiplied(32, 33, 36, 170));
            }
            let initial = extension
                .name
                .chars()
                .find(|ch| ch.is_alphanumeric())
                .map(|ch| ch.to_ascii_uppercase().to_string())
                .unwrap_or_else(|| "E".to_string());
            painter.text(
                rect.center() + vec2(0.0, -0.5),
                Align2::CENTER_CENTER,
                initial,
                bold(12.0),
                if hovered { C_TEXT } else { C_DIM },
            );
            if hovered {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                self.account_open = false;
                actions.push(UiAction::OpenExtension {
                    id: extension.id.clone(),
                    popup_only: true,
                });
            }
        }

        // ── Menu button ──────────────────────────────────────────────────────
        let menu_resp = ui.interact(
            menu_btn_rect,
            ui.scope_id().with("menu-button"),
            Sense::click(),
        );
        let menu_hover = menu_resp.hovered();
        if self.menu_open {
            painter.rect_filled(menu_btn_rect, CornerRadius::same(14), blend(C_HOVER, C_ACCENT, 0.24));
            painter.rect_stroke(
                menu_btn_rect,
                CornerRadius::same(14),
                Stroke::new(1.0, blend(C_BORDER, C_ACCENT, 0.55)),
                StrokeKind::Inside,
            );
        } else if menu_hover {
            painter.rect_filled(menu_btn_rect, CornerRadius::same(14), C_HOVER);
        }
        draw_icon(
            &painter,
            menu_btn_rect.center(),
            15.0,
            if self.menu_open { Icon::Close } else { Icon::Menu },
            if self.menu_open {
                C_ACCENT
            } else if menu_hover {
                C_TEXT
            } else {
                C_DIM
            },
            1.7,
        );
        if menu_hover {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if menu_resp.clicked() {
            self.extensions_open = false;
            self.assistant_open = false;
            self.favorites_open = false;
            self.account_open = false;
            self.menu_open = !self.menu_open;
            self.engine_menu_open = false;
            if self.menu_open {
                self.editing = false;
                self.omnibox = browser.active_display_url();
                self.focus_request = false;
                self.select_all = false;
                ctx.memory_mut(|m| m.surrender_focus(omni_id));
                // Give the keyboard to the native chrome so Esc closes the menu.
                actions.push(UiAction::FocusOmnibox);
            } else {
                actions.push(UiAction::FocusContent);
            }
            ctx.request_repaint();
        }

        // ── Google account button ────────────────────────────────────────────
        let account_resp = ui
            .interact(
                account_btn_rect,
                ui.scope_id().with("account-button"),
                Sense::click(),
            )
            .on_hover_text(lang.account_title());
        let account_hover = account_resp.hovered();
        let account_linked = browser.google_linked();
        if self.account_open {
            painter.rect_filled(
                account_btn_rect,
                CornerRadius::same(11),
                blend(C_NAV, C_BLUE_FILL, 0.24),
            );
            painter.rect_stroke(
                account_btn_rect,
                CornerRadius::same(11),
                Stroke::new(1.0, blend(C_NAV, C_ACCENT, 0.8)),
                StrokeKind::Inside,
            );
        } else if account_hover {
            painter.rect_filled(account_btn_rect, CornerRadius::same(11), C_HOVER);
        }
        let avatar_center = account_btn_rect.center();
        let avatar_fill = if account_linked {
            C_BLUE_FILL
        } else if account_hover || self.account_open {
            C_HOVER
        } else {
            C_FIELD
        };
        painter.circle_filled(avatar_center, 12.5, avatar_fill);
        painter.circle_stroke(
            avatar_center,
            12.5,
            Stroke::new(1.0, if account_linked { C_ACCENT } else { C_BORDER }),
        );
        painter.text(
            avatar_center + vec2(0.0, -0.5),
            Align2::CENTER_CENTER,
            "G",
            semibold(12.0),
            if account_linked { Color32::WHITE } else { C_DIM },
        );
        if account_hover {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if account_resp.clicked() {
            self.engine_menu_open = false;
            self.menu_open = false;
            self.extensions_open = false;
            self.ext_confirm = None;
            self.extension_popup = None;
            self.favorites_open = false;
            self.assistant_open = false;
            self.account_open = !self.account_open;
            if self.account_open {
                self.editing = false;
                self.omnibox = browser.active_display_url();
                self.focus_request = false;
                self.select_all = false;
                ctx.memory_mut(|m| m.surrender_focus(omni_id));
                actions.push(UiAction::FocusOmnibox);
                actions.push(UiAction::RefreshAccount);
            } else {
                actions.push(UiAction::FocusContent);
            }
            ctx.request_repaint();
        }

        // ── Inline engine picker ─────────────────────────────────────────────
        if self.engine_menu_open {
            painter.rect_filled(r(0.0, BASE_CHROME_HEIGHT, w, ENGINE_ROW_HEIGHT), 0.0, C_PANEL);
            painter.line_segment(
                [origin + vec2(0.0, BASE_CHROME_HEIGHT + 0.5), origin + vec2(w, BASE_CHROME_HEIGHT + 0.5)],
                Stroke::new(1.0, C_BORDER_SOFT),
            );
            painter.line_segment(
                [origin + vec2(0.0, BASE_CHROME_HEIGHT + ENGINE_ROW_HEIGHT - 0.5), origin + vec2(w, BASE_CHROME_HEIGHT + ENGINE_ROW_HEIGHT - 0.5)],
                Stroke::new(1.0, C_BORDER),
            );

            let total_w = (w - 24.0).min(514.0);
            let card_w = ((total_w - CARD_GAP) / 2.0).floor();
            let x0 = w - 12.0 - (card_w * 2.0 + CARD_GAP);
            let label_room = x0 - 28.0;
            if label_room > 190.0 {
                painter.text(
                    origin + vec2(26.0, BASE_CHROME_HEIGHT + 25.0),
                    Align2::LEFT_CENTER,
                    lang.engine_picker_title(),
                    semibold(10.5),
                    C_FAINT,
                );
                painter.text(
                    origin + vec2(26.0, BASE_CHROME_HEIGHT + 43.0),
                    Align2::LEFT_CENTER,
                    lang.engine_picker_hint(),
                    font(12.5),
                    C_DIM,
                );
            }

            for (i, option) in EngineId::ALL.iter().enumerate() {
                let x = x0 + i as f32 * (card_w + CARD_GAP);
                let card_rect = r(x, BASE_CHROME_HEIGHT + 10.0, card_w, 46.0);
                let resp = ui.interact(
                    card_rect,
                    ui.scope_id().with(("engine-option", option.id())),
                    Sense::click(),
                );
                let selected = engine == *option;
                let option_accent = accent_color(*option);
                let hovered = resp.hovered();
                let fill = if selected {
                    blend(C_PANEL, option_accent, 0.13)
                } else if hovered {
                    C_HOVER
                } else {
                    C_CARD
                };
                let border = if selected {
                    blend(C_PANEL, option_accent, 0.75)
                } else if hovered {
                    blend(C_BORDER, option_accent, 0.45)
                } else {
                    C_BORDER
                };
                painter.rect_filled(card_rect, CornerRadius::same(12), fill);
                painter.rect_stroke(
                    card_rect,
                    CornerRadius::same(12),
                    Stroke::new(1.0, border),
                    StrokeKind::Inside,
                );

                let icon_center = pos2(card_rect.min.x + 26.0, card_rect.center().y);
                painter.circle_filled(icon_center, 14.0, with_alpha(option_accent, 42));
                draw_engine_icon(&painter, icon_center, 8.0, *option, option_accent, 1.7);

                painter.text(
                    pos2(card_rect.min.x + 48.0, card_rect.center().y - 7.5),
                    Align2::LEFT_CENTER,
                    option.name(),
                    semibold(13.5),
                    C_TEXT,
                );
                painter.text(
                    pos2(card_rect.min.x + 48.0, card_rect.center().y + 9.0),
                    Align2::LEFT_CENTER,
                    option.tagline(lang),
                    font(11.5),
                    C_DIM,
                );

                if selected {
                    let check_center = pos2(card_rect.max.x - 22.0, card_rect.center().y);
                    painter.circle_filled(check_center, 9.0, option_accent);
                    draw_icon(
                        &painter,
                        check_center,
                        10.0,
                        Icon::Check,
                        Color32::WHITE,
                        2.0,
                    );
                }

                if resp.clicked() {
                    self.engine_menu_open = false;
                    ctx.request_repaint();
                    actions.push(UiAction::SelectEngine(*option));
                }
                if hovered {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
            }
        }

        // ── Menu panel ───────────────────────────────────────────────────────
        if self.menu_open {
            let panel_x = w - MENU_PANEL_WIDTH;
            let top = BASE_CHROME_HEIGHT;
            painter.rect_filled(
                r(panel_x, top, MENU_PANEL_WIDTH, (h - top).max(0.0)),
                0.0,
                C_PANEL,
            );
            painter.line_segment(
                [
                    origin + vec2(panel_x + 0.5, top),
                    origin + vec2(panel_x + 0.5, h),
                ],
                Stroke::new(1.0, C_BORDER),
            );

            let pad = 12.0;
            let mut y = top + 14.0;
            let items: [(Icon, &str, Option<&str>, UiAction); 4] = [
                (Icon::Plus, lang.new_tab(), Some("Ctrl+T"), UiAction::NewTab),
                (
                    Icon::History,
                    lang.history(),
                    Some("Ctrl+H"),
                    UiAction::OpenInternal(InternalPage::History),
                ),
                (
                    Icon::Download,
                    lang.downloads(),
                    Some("Ctrl+J"),
                    UiAction::OpenInternal(InternalPage::Downloads),
                ),
                (
                    Icon::Settings,
                    lang.settings(),
                    None,
                    UiAction::OpenInternal(InternalPage::Settings),
                ),
            ];
            for (icon, label, shortcut, action) in items {
                let item_rect = r(panel_x + pad, y, MENU_PANEL_WIDTH - pad * 2.0, 42.0);
                let resp = ui.interact(
                    item_rect,
                    ui.scope_id().with(("menu-item", label)),
                    Sense::click(),
                );
                let hovered = resp.hovered();
                if hovered {
                    painter.rect_filled(item_rect, CornerRadius::same(10), C_HOVER);
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                let text_color = if hovered { C_TEXT } else { Color32::from_rgb(189, 193, 198) };
                draw_icon(
                    &painter,
                    pos2(item_rect.min.x + 22.0, item_rect.center().y),
                    16.5,
                    icon,
                    if hovered { C_TEXT } else { C_DIM },
                    1.7,
                );
                painter.text(
                    pos2(item_rect.min.x + 42.0, item_rect.center().y - 0.5),
                    Align2::LEFT_CENTER,
                    label,
                    if hovered { semibold(13.5) } else { font(13.5) },
                    text_color,
                );
                if let Some(shortcut) = shortcut {
                    painter.text(
                        pos2(item_rect.max.x - 10.0, item_rect.center().y - 0.5),
                        Align2::RIGHT_CENTER,
                        shortcut,
                        font(11.5),
                        C_FAINT,
                    );
                }
                if resp.clicked() {
                    self.menu_open = false;
            self.extensions_open = false;
            self.favorites_open = false;
                    ctx.request_repaint();
                    actions.push(action);
                }
                y += 46.0;
            }
            y += 6.0;
            painter.line_segment(
                [
                    origin + vec2(panel_x + pad, y),
                    origin + vec2(w - pad, y),
                ],
                Stroke::new(1.0, C_BORDER_SOFT),
            );
            y += 14.0;

            // Ad blocker status: informational, not a setting.
            let status_rect = r(panel_x + pad, y, MENU_PANEL_WIDTH - pad * 2.0, 56.0);
            painter.rect_filled(status_rect, CornerRadius::same(12), C_CARD);
            painter.rect_stroke(
                status_rect,
                CornerRadius::same(12),
                Stroke::new(1.0, C_BORDER_SOFT),
                StrokeKind::Inside,
            );
            let shield_center = pos2(status_rect.min.x + 24.0, status_rect.center().y);
            let shield_tone = if adblock_on { C_GREEN } else { C_FAINT };
            painter.circle_filled(shield_center, 14.0, with_alpha(shield_tone, 34));
            draw_icon(&painter, shield_center, 15.0, Icon::Shield, shield_tone, 1.6);
            painter.text(
                pos2(status_rect.min.x + 46.0, status_rect.center().y - 8.0),
                Align2::LEFT_CENTER,
                lang.ad_blocker(),
                semibold(12.5),
                C_TEXT,
            );
            painter.text(
                pos2(status_rect.min.x + 46.0, status_rect.center().y + 8.0),
                Align2::LEFT_CENTER,
                lang.adblock_status(adblock_on, browser.blocked_count()),
                font(11.5),
                C_DIM,
            );
        }

        // ── Google account panel ─────────────────────────────────────────────
        if self.account_open {
            let panel_x = w - MENU_PANEL_WIDTH;
            let top = BASE_CHROME_HEIGHT;
            painter.rect_filled(
                r(panel_x, top, MENU_PANEL_WIDTH, (h - top).max(0.0)),
                0.0,
                C_PANEL,
            );
            painter.line_segment(
                [
                    origin + vec2(panel_x + 0.5, top),
                    origin + vec2(panel_x + 0.5, h),
                ],
                Stroke::new(1.0, C_BORDER),
            );
            let pad = 16.0;
            let inner_x = panel_x + pad;
            let inner_w = MENU_PANEL_WIDTH - pad * 2.0;
            let mut y = top + 20.0;
            let linked = browser.google_linked();
            let avatar = pos2(origin.x + inner_x + 24.0, origin.y + y + 22.0);
            painter.circle_filled(avatar, 24.0, if linked { C_BLUE_FILL } else { C_CARD });
            painter.circle_stroke(
                avatar,
                24.0,
                Stroke::new(1.0, if linked { C_ACCENT } else { C_BORDER }),
            );
            painter.text(
                avatar + vec2(0.0, -1.0),
                Align2::CENTER_CENTER,
                "G",
                bold(22.0),
                if linked { Color32::WHITE } else { C_DIM },
            );
            painter.text(
                pos2(avatar.x + 34.0, avatar.y - 9.0),
                Align2::LEFT_CENTER,
                lang.account_title(),
                semibold(15.0),
                C_TEXT,
            );
            painter.text(
                pos2(avatar.x + 34.0, avatar.y + 10.0),
                Align2::LEFT_CENTER,
                if linked {
                    lang.account_linked()
                } else {
                    lang.account_sign_in()
                },
                font(11.5),
                if linked { C_GREEN } else { C_DIM },
            );
            let close_rect = r(panel_x + MENU_PANEL_WIDTH - pad - 26.0, top + 14.0, 26.0, 26.0);
            let close_resp = ui.interact(
                close_rect,
                ui.scope_id().with("account-close"),
                Sense::click(),
            );
            if close_resp.hovered() {
                painter.rect_filled(close_rect, CornerRadius::same(13), C_HOVER);
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            draw_icon(
                &painter,
                close_rect.center(),
                11.0,
                Icon::Close,
                if close_resp.hovered() { C_TEXT } else { C_DIM },
                1.6,
            );
            if close_resp.clicked() {
                self.account_open = false;
                actions.push(UiAction::FocusContent);
                ctx.request_repaint();
            }
            y += 66.0;
            let desc = if linked {
                lang.account_linked_desc()
            } else {
                lang.account_desc()
            };
            let galley = painter.layout(desc.to_owned(), font(12.5), C_DIM, inner_w);
            let desc_h = galley.size().y;
            painter.galley(origin + vec2(inner_x, y), galley, C_DIM);
            y += desc_h + 16.0;
            if linked {
                let open_rect = r(inner_x, y, inner_w, 40.0);
                let open_resp = ui.interact(
                    open_rect,
                    ui.scope_id().with("account-open"),
                    Sense::click(),
                );
                painter.rect_filled(
                    open_rect,
                    CornerRadius::same(11),
                    if open_resp.hovered() { C_HOVER } else { C_CARD },
                );
                painter.rect_stroke(
                    open_rect,
                    CornerRadius::same(11),
                    Stroke::new(1.0, C_BORDER),
                    StrokeKind::Inside,
                );
                painter.text(
                    open_rect.center() + vec2(0.0, -0.5),
                    Align2::CENTER_CENTER,
                    lang.account_open(),
                    semibold(12.5),
                    C_TEXT,
                );
                if open_resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                if open_resp.clicked() {
                    actions.push(UiAction::OpenAccountPage);
                }
                y += 50.0;
                let out_rect = r(inner_x, y, inner_w, 40.0);
                let out_resp = ui.interact(
                    out_rect,
                    ui.scope_id().with("account-signout"),
                    Sense::click(),
                );
                painter.rect_filled(
                    out_rect,
                    CornerRadius::same(11),
                    if out_resp.hovered() {
                        Color32::from_rgba_unmultiplied(242, 139, 130, 34)
                    } else {
                        C_CARD
                    },
                );
                painter.rect_stroke(
                    out_rect,
                    CornerRadius::same(11),
                    Stroke::new(
                        1.0,
                        if out_resp.hovered() {
                            Color32::from_rgba_unmultiplied(242, 139, 130, 160)
                        } else {
                            C_BORDER_SOFT
                        },
                    ),
                    StrokeKind::Inside,
                );
                painter.text(
                    out_rect.center() + vec2(0.0, -0.5),
                    Align2::CENTER_CENTER,
                    lang.account_sign_out(),
                    semibold(12.5),
                    if out_resp.hovered() {
                        Color32::from_rgb(242, 139, 130)
                    } else {
                        C_TEXT
                    },
                );
                if out_resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                if out_resp.clicked() {
                    actions.push(UiAction::GoogleLogout);
                }
                y += 54.0;
            } else {
                let in_rect = r(inner_x, y, inner_w, 42.0);
                let in_resp = ui.interact(
                    in_rect,
                    ui.scope_id().with("account-signin"),
                    Sense::click(),
                );
                painter.rect_filled(
                    in_rect,
                    CornerRadius::same(11),
                    if in_resp.hovered() {
                        C_BLUE_FILL_HOVER
                    } else {
                        C_BLUE_FILL
                    },
                );
                painter.text(
                    in_rect.center() + vec2(0.0, -0.5),
                    Align2::CENTER_CENTER,
                    lang.account_sign_in(),
                    semibold(13.0),
                    Color32::WHITE,
                );
                if in_resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                if in_resp.clicked() {
                    actions.push(UiAction::GoogleSignIn);
                }
                y += 56.0;
            }
            painter.line_segment(
                [
                    origin + vec2(inner_x, y),
                    origin + vec2(inner_x + inner_w, y),
                ],
                Stroke::new(1.0, C_BORDER_SOFT),
            );
            y += 12.0;
            let note = painter.layout(lang.account_note().to_owned(), font(11.0), C_FAINT, inner_w);
            painter.galley(origin + vec2(inner_x, y), note, C_FAINT);
        }

        // ── Favorites panel ──────────────────────────────────────────────────
        if self.favorites_open {
            let panel_x = w - MENU_PANEL_WIDTH;
            let top = BASE_CHROME_HEIGHT;
            painter.rect_filled(r(panel_x, top, MENU_PANEL_WIDTH, (h - top).max(0.0)), 0.0, C_PANEL);
            painter.line_segment(
                [origin + vec2(panel_x + 0.5, top), origin + vec2(panel_x + 0.5, h)],
                Stroke::new(1.0, C_BORDER),
            );
            let pad = 16.0;
            let inner_x = panel_x + pad;
            let inner_w = MENU_PANEL_WIDTH - pad * 2.0;
            let header_y = top + 26.0;
            let star_center = pos2(origin.x + inner_x + 14.0, origin.y + header_y);
            painter.circle_filled(star_center, 14.0, with_alpha(C_ACCENT, 28));
            draw_icon(&painter, star_center, 15.0, Icon::Star, C_ACCENT, 1.6);
            painter.text(
                pos2(star_center.x + 24.0, star_center.y - 0.5),
                Align2::LEFT_CENTER,
                lang.favorites(),
                semibold(15.0),
                C_TEXT,
            );
            let close_rect = r(panel_x + MENU_PANEL_WIDTH - pad - 26.0, header_y - 13.0, 26.0, 26.0);
            let close_resp = ui.interact(close_rect, ui.scope_id().with("favorites-close"), Sense::click());
            if close_resp.hovered() {
                painter.rect_filled(close_rect, CornerRadius::same(13), C_HOVER);
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            draw_icon(
                &painter,
                close_rect.center(),
                11.0,
                Icon::Close,
                if close_resp.hovered() { C_TEXT } else { C_DIM },
                1.6,
            );
            if close_resp.clicked() {
                self.favorites_open = false;
                actions.push(UiAction::FocusContent);
                ctx.request_repaint();
            }
            let mut y = header_y + 24.0;
            painter.line_segment(
                [origin + vec2(inner_x, y), origin + vec2(inner_x + inner_w, y)],
                Stroke::new(1.0, C_BORDER_SOFT),
            );
            y += 10.0;
            let entries = browser.bookmark_entries();
            if entries.is_empty() {
                let center = pos2(origin.x + inner_x + inner_w * 0.5, origin.y + y + 54.0);
                painter.circle_filled(center, 22.0, C_CARD);
                painter.circle_stroke(center, 22.0, Stroke::new(1.0, C_BORDER_SOFT));
                draw_icon(&painter, center, 20.0, Icon::Star, C_FAINT, 1.5);
                painter.text(
                    pos2(center.x, center.y + 40.0),
                    Align2::CENTER_CENTER,
                    lang.favorites_empty(),
                    font(12.5),
                    C_DIM,
                );
            } else {
                let row_h = 52.0;
                let max_rows = ((h - y - 18.0) / row_h).max(1.0).floor() as usize;
                for entry in entries.iter().take(max_rows) {
                    let row = r(inner_x, y, inner_w, row_h - 4.0);
                    let resp = ui.interact(
                        row,
                        ui.scope_id().with(("favorite-row", entry.url.as_str())),
                        Sense::click(),
                    );
                    let hovered = resp.hovered();
                    if hovered {
                        painter.rect_filled(row, CornerRadius::same(11), C_HOVER);
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let fav_center = pos2(origin.x + inner_x + 22.0, origin.y + y + 24.0);
                    let mut hash: u32 = 2166136261;
                    for byte in entry.url.bytes() {
                        hash = hash.wrapping_mul(16777619) ^ byte as u32;
                    }
                    let color = FAVICON_PALETTE[(hash as usize) % FAVICON_PALETTE.len()];
                    painter.circle_filled(fav_center, 12.0, color);
                    let raw_title = if entry.title.trim().is_empty() {
                        entry.url.as_str()
                    } else {
                        entry.title.trim()
                    };
                    let initial = raw_title
                        .chars()
                        .find(|ch| ch.is_alphanumeric())
                        .map(|ch| ch.to_ascii_uppercase().to_string())
                        .unwrap_or_else(|| "N".to_string());
                    painter.text(
                        fav_center + vec2(0.0, -0.4),
                        Align2::CENTER_CENTER,
                        initial,
                        bold(10.5),
                        Color32::WHITE,
                    );
                    let host = Url::parse(&entry.url)
                        .ok()
                        .and_then(|url| url.host_str().map(|host| host.trim_start_matches("www.").to_string()))
                        .unwrap_or_else(|| entry.url.clone());
                    let title = truncate_to_width(&painter, raw_title, semibold(12.5), inner_w - 54.0);
                    let host = truncate_to_width(&painter, &host, font(11.0), inner_w - 54.0);
                    let text_x = origin.x + inner_x + 42.0;
                    painter.text(
                        pos2(text_x, origin.y + y + 17.5),
                        Align2::LEFT_CENTER,
                        title,
                        semibold(12.5),
                        if hovered { C_ACCENT } else { C_TEXT },
                    );
                    painter.text(
                        pos2(text_x, origin.y + y + 34.5),
                        Align2::LEFT_CENTER,
                        host,
                        font(11.0),
                        C_DIM,
                    );
                    if resp.clicked() {
                        self.favorites_open = false;
                        ctx.request_repaint();
                        actions.push(UiAction::Navigate(entry.url.clone()));
                        actions.push(UiAction::FocusContent);
                    }
                    y += row_h;
                }
            }
        }

        // Close the suggestions when egui focus leaves the address bar (for
        // example after clicking another toolbar control). The overlay page
        // itself never sends egui pointer events, so clicking it keeps them.
        if self.editing
            && had_omni_focus
            && !text_resp.has_focus()
            && !want_focus
            && !clicked_bar
            && !clicked_text
            && !gained_focus
            && ctx.input(|i| i.pointer.any_click())
        {
            self.suggest_dismissed = true;
            self.suggest_selected = None;
        }
        if let Some(index) = self.suggest_selected {
            if index >= all_suggestions.len() {
                self.suggest_selected = None;
            }
        }

        // Any click on the Rust toolbar (tabs, address bar, buttons) closes an
        // open extension action panel; a pinned extension click reopens one
        // through its own action.
        let toolbar_click = ctx.input(|i| i.pointer.any_click())
            && ctx
                .pointer_interact_pos()
                .map_or(false, |pos| pos.y < origin.y + BASE_CHROME_HEIGHT);
        if toolbar_click {
            self.extension_popup = None;
            self.last_chrome_click = Some(Instant::now());
        }

        // ── Assistant side panel ─────────────────────────────────────────────
        if self.assistant_open {
            self.draw_assistant_panel(ui, browser, &mut actions, origin, w, h);
        }

        // ── Loading bar ──────────────────────────────────────────────────────
        if loading {
            let time = ctx.input(|i| i.time);
            let phase = (time * 0.55).fract() as f32;
            let bar_w = w * 0.30;
            let start_x = -bar_w + phase * (w + bar_w);
            painter.rect_filled(r(0.0, 95.6, w, 2.4), 0.0, with_alpha(accent, 38));
            let clip = painter.with_clip_rect(r(0.0, 94.5, w, 4.0));
            clip.rect_filled(
                r(start_x, 95.6, bar_w, 2.4),
                CornerRadius::same(1),
                with_alpha(accent, 235),
            );
            ctx.request_repaint_after(Duration::from_millis(16));
        }

        actions
    }

    fn draw_assistant_panel(
        &mut self,
        ui: &mut Ui,
        browser: &Browser,
        actions: &mut Vec<UiAction>,
        origin: Pos2,
        w: f32,
        h: f32,
    ) {
        let ctx = ui.ctx().clone();
        let painter = ui.painter().clone();
        let r = |x: f32, y: f32, ww: f32, hh: f32| {
            Rect::from_min_size(origin + vec2(x, y), vec2(ww, hh))
        };
        let lang = browser.language;
        let ai = browser.ai_settings();
        let configured = ai.configured();
        let panel_w = ASSISTANT_PANEL_WIDTH.min((w - 80.0).max(260.0));
        let panel_x = w - panel_w;
        let top = BASE_CHROME_HEIGHT;

        // Panel surface and left divider.
        painter.rect_filled(r(panel_x, top, panel_w, (h - top).max(0.0)), 0.0, C_PANEL);
        painter.line_segment(
            [origin + vec2(panel_x + 0.5, top), origin + vec2(panel_x + 0.5, h)],
            Stroke::new(1.0, C_BORDER),
        );

        // Header.
        let sparkle_center = origin + vec2(panel_x + 27.0, top + 29.0);
        painter.circle_filled(sparkle_center, 15.0, blend(C_CARD, C_BLUE_FILL, 0.24));
        draw_icon(&painter, sparkle_center, 16.0, Icon::Sparkle, C_ACCENT, 1.5);
        painter.text(
            origin + vec2(panel_x + 49.0, top + 21.0),
            Align2::LEFT_CENTER,
            lang.assistant(),
            semibold(15.0),
            C_TEXT,
        );
        let subtitle_room = (panel_w - 49.0 - 80.0).max(40.0);
        if configured {
            let provider = truncate_to_width(
                &painter,
                &ai.provider_label(),
                font(11.0),
                (subtitle_room - 78.0).max(40.0),
            );
            let px = origin.x + panel_x + 49.0;
            let py = origin.y + top + 38.0;
            painter.text(pos2(px, py), Align2::LEFT_CENTER, &provider, font(11.0), C_DIM);
            let change_label = lang.assistant_change_key();
            let change_x = px + measure(&painter, &provider, font(11.0)) + 8.0;
            let change_w = measure(&painter, change_label, font(11.0));
            if !self.assistant_pending && change_x + change_w <= origin.x + panel_x + panel_w - 80.0 {
                let change_rect = Rect::from_min_size(
                    pos2(change_x, origin.y + top + 27.0),
                    vec2(change_w + 8.0, 22.0),
                );
                let change_resp = ui.interact(
                    change_rect,
                    ui.scope_id().with("assistant-change-key"),
                    Sense::click(),
                );
                painter.text(
                    pos2(change_x + 4.0, py),
                    Align2::LEFT_CENTER,
                    change_label,
                    semibold(11.0),
                    if change_resp.hovered() { C_ACCENT_HOVER } else { C_ACCENT },
                );
                if change_resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                if change_resp.clicked() {
                    self.assistant_show_key = true;
                    self.assistant_key_error = false;
                    self.assistant_focus = false;
                    actions.push(UiAction::FocusOmnibox);
                    ctx.request_repaint();
                }
            }
        } else {
            let subtitle = truncate_to_width(
                &painter,
                lang.assistant_subtitle(),
                font(11.0),
                subtitle_room,
            );
            painter.text(
                origin + vec2(panel_x + 49.0, top + 38.0),
                Align2::LEFT_CENTER,
                subtitle,
                font(11.0),
                C_DIM,
            );
        }

        let close_rect = r(panel_x + panel_w - 12.0 - 28.0, top + 15.0, 28.0, 28.0);
        let close_resp = ui.interact(
            close_rect,
            ui.scope_id().with("assistant-close"),
            Sense::click(),
        );
        if close_resp.hovered() {
            painter.rect_filled(close_rect, CornerRadius::same(14), C_HOVER);
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        draw_icon(
            &painter,
            close_rect.center(),
            12.5,
            Icon::Close,
            if close_resp.hovered() { C_TEXT } else { C_DIM },
            1.6,
        );
        if close_resp.clicked() {
            self.assistant_open = false;
            actions.push(UiAction::FocusContent);
            ctx.request_repaint();
        }
        if !self.assistant_messages.is_empty() && !self.assistant_pending {
            let new_rect = r(panel_x + panel_w - 12.0 - 28.0 - 34.0, top + 15.0, 28.0, 28.0);
            let new_resp = ui
                .interact(new_rect, ui.scope_id().with("assistant-new-chat"), Sense::click())
                .on_hover_text(lang.assistant_new_chat());
            if new_resp.hovered() {
                painter.rect_filled(new_rect, CornerRadius::same(14), C_HOVER);
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            draw_icon(
                &painter,
                new_rect.center(),
                12.5,
                Icon::Plus,
                if new_resp.hovered() { C_TEXT } else { C_DIM },
                1.6,
            );
            if new_resp.clicked() {
                self.assistant_messages.clear();
                self.assistant_input.clear();
                self.assistant_streaming = None;
                self.assistant_show_key = false;
                self.assistant_key_error = false;
                self.assistant_focus = true;
                actions.push(UiAction::FocusOmnibox);
                ctx.request_repaint();
            }
        }
        painter.line_segment(
            [
                origin + vec2(panel_x, top + 61.0),
                origin + vec2(panel_x + panel_w, top + 61.0),
            ],
            Stroke::new(1.0, C_BORDER_SOFT),
        );

        // Quick actions.
        let chips = [
            (ai::Task::Summarize, lang.assistant_summarize()),
            (ai::Task::KeyPoints, lang.assistant_key_points()),
            (ai::Task::Translate, lang.assistant_translate()),
        ];
        let mut chip_x = panel_x + 14.0;
        for (index, (task, label)) in chips.into_iter().enumerate() {
            let font_id = semibold(11.5);
            let chip_w = (measure(&painter, label, font_id.clone()) + 44.0).ceil();
            if chip_x + chip_w > panel_x + panel_w - 10.0 {
                break;
            }
            let rect = r(chip_x, top + 72.0, chip_w, 30.0);
            let resp = ui.interact(
                rect,
                ui.scope_id().with(("assistant-chip", index)),
                Sense::click(),
            );
            let hovered = resp.hovered() && !self.assistant_pending;
            let tone = if self.assistant_pending {
                C_FAINT
            } else if hovered {
                C_ACCENT_HOVER
            } else {
                C_ACCENT
            };
            painter.rect_filled(rect, CornerRadius::same(15), if hovered { C_HOVER } else { C_CARD });
            painter.rect_stroke(
                rect,
                CornerRadius::same(15),
                Stroke::new(
                    1.0,
                    if hovered {
                        blend(C_BORDER, C_ACCENT, 0.6)
                    } else {
                        C_BORDER
                    },
                ),
                StrokeKind::Inside,
            );
            draw_icon(&painter, pos2(rect.min.x + 16.0, rect.center().y), 11.5, Icon::Sparkle, tone, 1.35);
            painter.text(
                pos2(rect.min.x + 26.0, rect.center().y - 0.4),
                Align2::LEFT_CENTER,
                label,
                font_id,
                if self.assistant_pending {
                    C_FAINT
                } else if hovered {
                    C_TEXT
                } else {
                    Color32::from_rgb(189, 193, 198)
                },
            );
            if hovered {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() && !self.assistant_pending {
                actions.push(UiAction::FocusOmnibox);
                let needs_key = task == ai::Task::Translate || task == ai::Task::Chat;
                if needs_key && !configured {
                    self.assistant_show_key = true;
                    self.assistant_key_error = false;
                    self.assistant_focus = false;
                } else {
                    self.assistant_messages.push(AssistantMessage {
                        role: AssistantRole::User,
                        text: label.to_string(),
                        meta: None,
                    });
                    self.assistant_pending = true;
                    self.assistant_streaming = None;
                    self.assistant_show_key = false;
                    actions.push(UiAction::AssistantTask {
                        task,
                        question: String::new(),
                    });
                }
                ctx.request_repaint();
            }
            chip_x += chip_w + 8.0;
        }

        let show_setup = self.assistant_show_key || (!configured && self.assistant_messages.is_empty());
        let page_title = browser.active_tab().filter(|tab| tab.kind == TabKind::Web).map(|tab| {
            if tab.title.trim().is_empty() {
                host_of(&tab.url)
            } else {
                tab.title.trim().to_string()
            }
        });
        let input_area_h = if show_setup {
            12.0
        } else if page_title.is_some() {
            80.0
        } else {
            62.0
        };
        let body_top = top + 112.0;
        let body_bottom = (h - input_area_h).max(body_top + 60.0);
        let body_rect = Rect::from_min_size(
            origin + vec2(panel_x, body_top),
            vec2(panel_w, (body_bottom - body_top).max(40.0)),
        );
        let messages = self.assistant_messages.clone();
        let pending = self.assistant_pending;
        let streaming = self.assistant_streaming;

        let mut body_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(body_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        let mut scroll = ScrollArea::vertical()
            .id_salt("nucleo_assistant_scroll")
            .auto_shrink([false, false]);
        if !show_setup && !messages.is_empty() {
            scroll = scroll.stick_to_bottom(true);
        }
        scroll.show(&mut body_ui, |ui| {
            ui.set_width(body_rect.width());
            if show_setup {
                self.assistant_setup_card(ui, actions, lang, configured);
            } else {
                if messages.is_empty() && !pending {
                    ui.add_space((body_rect.height() * 0.16).clamp(10.0, 86.0));
                    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::hover());
                    let center = row.center();
                    ui.painter().circle_filled(center, 22.0, blend(C_CARD, C_BLUE_FILL, 0.22));
                    draw_icon(ui.painter(), center, 23.0, Icon::Sparkle, C_ACCENT, 1.6);
                    let title_text = lang.assistant_welcome_title();
                    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
                    ui.painter().text(
                        pos2(row.center().x, row.min.y + 4.0),
                        Align2::CENTER_TOP,
                        title_text,
                        semibold(18.0),
                        C_TEXT,
                    );
                    let wrap = (body_rect.width() - 64.0).max(140.0);
                    let body_galley = ui.painter().layout(
                        lang.assistant_welcome_body().to_string(),
                        font(12.5),
                        C_DIM,
                        wrap,
                    );
                    let gh = body_galley.size().y + 12.0;
                    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), gh), Sense::hover());
                    let gx = row.center().x - body_galley.size().x / 2.0;
                    ui.painter().galley(pos2(gx, row.min.y + 2.0), body_galley, C_DIM);
                }

                let avail = (body_rect.width() - 28.0).max(80.0);
                for (index, message) in messages.iter().enumerate() {
                    match message.role {
                        AssistantRole::User => {
                            let galley = ui.painter().layout(
                                message.text.clone(),
                                font(13.0),
                                C_TEXT,
                                avail * 0.78,
                            );
                            let bubble_w = (galley.size().x + 24.0).min(avail);
                            let bubble_h = galley.size().y + 16.0;
                            ui.add_space(6.0);
                            let (row, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), bubble_h),
                                Sense::hover(),
                            );
                            let bubble = Rect::from_min_size(
                                pos2(row.max.x - 12.0 - bubble_w, row.min.y),
                                vec2(bubble_w, bubble_h),
                            );
                            ui.painter().rect_filled(
                                bubble,
                                CornerRadius::same(14),
                                Color32::from_rgb(44, 62, 92),
                            );
                            ui.painter().galley(
                                bubble.min + vec2(12.0, 8.0),
                                galley,
                                C_TEXT,
                            );
                        }
                        AssistantRole::Assistant => {
                            ui.add_space(8.0);
                            let text_w = (avail - 8.0).max(80.0);
                            let mut meta_galley = None;
                            let mut meta_h = 0.0;
                            if let Some(meta) = &message.meta {
                                let g = ui.painter().layout(
                                    meta.clone(),
                                    font(10.5),
                                    C_FAINT,
                                    text_w,
                                );
                                meta_h = g.size().y + 4.0;
                                meta_galley = Some(g);
                            }
                            let mut text = message.text.clone();
                            if streaming == Some(index) {
                                text.push_str(" ▍");
                            }
                            let galley = ui.painter().layout(
                                text,
                                font(13.0),
                                C_TEXT,
                                text_w,
                            );
                            let total_h = meta_h + galley.size().y + 6.0;
                            let (row, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), total_h),
                                Sense::hover(),
                            );
                            let x0 = row.min.x + 16.0;
                            let mut y = row.min.y + 2.0;
                            if let Some(g) = meta_galley {
                                ui.painter().galley(pos2(x0, y), g, C_FAINT);
                                y += meta_h;
                            }
                            ui.painter().galley(pos2(x0, y), galley, C_TEXT);
                        }
                        AssistantRole::Error => {
                            ui.add_space(8.0);
                            let inner_w = (avail - 24.0).max(80.0);
                            let title_galley = ui.painter().layout(
                                lang.assistant_error_title().to_string(),
                                semibold(11.5),
                                Color32::from_rgb(242, 139, 130),
                                inner_w,
                            );
                            let title_h = title_galley.size().y;
                            let text_galley = ui.painter().layout(
                                message.text.clone(),
                                font(12.5),
                                Color32::from_rgb(242, 186, 180),
                                inner_w,
                            );
                            let card_h = 20.0 + title_h + 4.0 + text_galley.size().y;
                            let (row, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), card_h),
                                Sense::hover(),
                            );
                            let card = Rect::from_min_size(
                                pos2(row.min.x + 12.0, row.min.y),
                                vec2(avail - 4.0, card_h),
                            );
                            ui.painter().rect_filled(
                                card,
                                CornerRadius::same(12),
                                Color32::from_rgba_unmultiplied(242, 139, 130, 28),
                            );
                            ui.painter().rect_stroke(
                                card,
                                CornerRadius::same(12),
                                Stroke::new(1.0, Color32::from_rgba_unmultiplied(242, 139, 130, 90)),
                                StrokeKind::Inside,
                            );
                            ui.painter().galley(
                                card.min + vec2(12.0, 10.0),
                                title_galley,
                                Color32::from_rgb(242, 139, 130),
                            );
                            ui.painter().galley(
                                card.min + vec2(12.0, 10.0 + title_h + 4.0),
                                text_galley,
                                Color32::from_rgb(242, 186, 180),
                            );
                        }
                    }
                }

                if pending && streaming.is_none() {
                    ui.add_space(10.0);
                    let phase = ((ui.input(|i| i.time) * 2.6) as usize) % 4;
                    let dots = ["", ".", "..", "..."][phase];
                    let text = format!("{}{}", lang.assistant_thinking(), dots);
                    let galley = ui.painter().layout(text, font(12.5), C_ACCENT, avail - 20.0);
                    let h_row = galley.size().y + 14.0;
                    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), h_row), Sense::hover());
                    draw_icon(
                        ui.painter(),
                        pos2(row.min.x + 23.0, row.min.y + h_row / 2.0),
                        12.5,
                        Icon::Sparkle,
                        C_ACCENT,
                        1.4,
                    );
                    ui.painter().galley(pos2(row.min.x + 35.0, row.min.y + 6.0), galley, C_ACCENT);
                    ui.ctx().request_repaint_after(Duration::from_millis(120));
                }

                if !configured && !messages.is_empty() {
                    ui.add_space(10.0);
                    let banner_w = (avail - 4.0).max(120.0);
                    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 66.0), Sense::hover());
                    let card = Rect::from_min_size(pos2(row.min.x + 12.0, row.min.y), vec2(banner_w, 62.0));
                    let resp = ui.interact(
                        card,
                        ui.scope_id().with("assistant-connect-banner"),
                        Sense::click(),
                    );
                    ui.painter().rect_filled(
                        card,
                        CornerRadius::same(12),
                        if resp.hovered() { C_HOVER } else { C_CARD },
                    );
                    ui.painter().rect_stroke(
                        card,
                        CornerRadius::same(12),
                        Stroke::new(1.0, blend(C_BORDER, C_ACCENT, 0.45)),
                        StrokeKind::Inside,
                    );
                    draw_icon(
                        ui.painter(),
                        pos2(card.min.x + 24.0, card.center().y),
                        15.0,
                        Icon::Sparkle,
                        C_ACCENT,
                        1.4,
                    );
                    ui.painter().text(
                        pos2(card.min.x + 42.0, card.center().y - 9.0),
                        Align2::LEFT_CENTER,
                        lang.assistant_setup_title(),
                        semibold(12.5),
                        C_TEXT,
                    );
                    let hint = truncate_to_width(
                        ui.painter(),
                        lang.assistant_connect_hint(),
                        font(10.5),
                        (banner_w - 54.0).max(60.0),
                    );
                    ui.painter().text(
                        pos2(card.min.x + 42.0, card.center().y + 8.0),
                        Align2::LEFT_CENTER,
                        hint,
                        font(10.5),
                        C_DIM,
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        self.assistant_show_key = true;
                        self.assistant_key_error = false;
                        self.assistant_focus = false;
                        actions.push(UiAction::FocusOmnibox);
                        ui.ctx().request_repaint();
                    }
                }
                ui.add_space(8.0);
            }
        });

        if show_setup {
            return;
        }

        // Page context line and input box.
        painter.line_segment(
            [
                origin + vec2(panel_x, body_bottom + 0.5),
                origin + vec2(panel_x + panel_w, body_bottom + 0.5),
            ],
            Stroke::new(1.0, C_BORDER_SOFT),
        );
        if let Some(title) = &page_title {
            let context = lang.assistant_context(title);
            let text = truncate_to_width(&painter, &context, font(10.5), panel_w - 32.0);
            painter.text(
                origin + vec2(panel_x + 16.0, body_bottom + 14.0),
                Align2::LEFT_CENTER,
                text,
                font(10.5),
                C_FAINT,
            );
        }
        let input_h = 42.0;
        let input_y = h - 12.0 - input_h;
        let input_rect = r(panel_x + 14.0, input_y, panel_w - 28.0 - 44.0, input_h);
        let assistant_input_id = Id::unique("nucleo_assistant_input");
        let want_focus = self.assistant_focus;
        self.assistant_focus = false;
        if want_focus {
            ctx.memory_mut(|m| m.request_focus(assistant_input_id));
        }
        let input_focused = ctx.memory(|m| m.has_focus(assistant_input_id)) || want_focus;
        painter.rect_filled(input_rect, CornerRadius::same(21), C_FIELD);
        painter.rect_stroke(
            input_rect,
            CornerRadius::same(21),
            Stroke::new(
                if input_focused { 1.3 } else { 1.0 },
                if input_focused {
                    blend(C_BORDER, C_ACCENT, 0.75)
                } else {
                    C_BORDER
                },
            ),
            StrokeKind::Inside,
        );
        let input_text_rect = Rect::from_min_max(
            input_rect.min + vec2(14.0, 2.0),
            input_rect.max - vec2(12.0, 2.0),
        );
        let widget = TextEdit::singleline(&mut self.assistant_input)
            .id(assistant_input_id)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .background_color(Color32::TRANSPARENT)
            .text_color(C_TEXT)
            .font(font(13.0))
            .desired_width(f32::INFINITY)
            .align(Align2::LEFT_CENTER)
            .hint_text(
                RichText::new(lang.assistant_input_placeholder())
                    .color(C_FAINT)
                    .font(font(13.0)),
            );
        let input_resp = ui.put(input_text_rect, widget);
        if input_resp.clicked() || input_resp.gained_focus() {
            actions.push(UiAction::FocusOmnibox);
        }

        let send_rect = r(panel_x + panel_w - 14.0 - 38.0, input_y + 2.0, 38.0, 38.0);
        let can_send = !self.assistant_pending && !self.assistant_input.trim().is_empty();
        let send_resp = ui.interact(
            send_rect,
            ui.scope_id().with("assistant-send"),
            if self.assistant_pending { Sense::hover() } else { Sense::click() },
        );
        let send_hover = can_send && send_resp.hovered();
        let send_fill = if self.assistant_pending {
            C_CARD
        } else if can_send {
            if send_hover { C_BLUE_FILL_HOVER } else { C_BLUE_FILL }
        } else {
            C_CARD
        };
        painter.circle_filled(send_rect.center(), 19.0, send_fill);
        draw_icon(
            &painter,
            send_rect.center() + vec2(0.0, -0.4),
            15.0,
            Icon::ArrowUp,
            if can_send { Color32::WHITE } else { C_FAINT },
            2.0,
        );
        if send_hover {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }

        let mut submit = false;
        if input_resp.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
            submit = true;
        }
        if send_resp.clicked() && !self.assistant_pending {
            actions.push(UiAction::FocusOmnibox);
            submit = true;
        }
        if submit && !self.assistant_pending {
            let question = self.assistant_input.trim().to_string();
            if !question.is_empty() {
                if !configured {
                    self.assistant_show_key = true;
                    self.assistant_key_error = false;
                    self.assistant_focus = false;
                } else {
                    self.assistant_input.clear();
                    self.assistant_messages.push(AssistantMessage {
                        role: AssistantRole::User,
                        text: question.clone(),
                        meta: None,
                    });
                    self.assistant_pending = true;
                    self.assistant_streaming = None;
                    actions.push(UiAction::AssistantTask {
                        task: ai::Task::Chat,
                        question,
                    });
                    self.assistant_focus = true;
                    ctx.memory_mut(|m| m.request_focus(assistant_input_id));
                }
                actions.push(UiAction::FocusOmnibox);
                ctx.request_repaint();
            }
        }
    }

    fn assistant_setup_card(
        &mut self,
        ui: &mut Ui,
        actions: &mut Vec<UiAction>,
        lang: crate::i18n::Language,
        configured: bool,
    ) {
        let painter = ui.painter().clone();
        let ctx = ui.ctx().clone();
        let width = (ui.available_width() - 24.0).max(160.0);
        let inner_w = width - 32.0;
        let body_galley = painter.layout(
            lang.assistant_setup_body().to_string(),
            font(12.5),
            C_DIM,
            inner_w,
        );
        let body_h = body_galley.size().y;
        let error_h = if self.assistant_key_error { 20.0 } else { 0.0 };
        let cancel_h = if configured { 28.0 } else { 0.0 };
        let height = 24.0 + 30.0 + 8.0 + body_h + 16.0 + 40.0 + 10.0 + 40.0 + 10.0 + error_h + cancel_h + 14.0;
        let (row, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), height + 12.0),
            Sense::hover(),
        );
        let card = Rect::from_min_size(pos2(row.min.x + 12.0, row.min.y + 4.0), vec2(width, height));
        painter.rect_filled(card, CornerRadius::same(16), blend(C_CARD, C_BLUE_FILL, 0.14));
        painter.rect_stroke(
            card,
            CornerRadius::same(16),
            Stroke::new(1.0, blend(C_BORDER, C_ACCENT, 0.35)),
            StrokeKind::Inside,
        );
        let mut y = card.min.y + 18.0;
        let icon_center = pos2(card.min.x + 16.0 + 15.0, y + 14.0);
        painter.circle_filled(icon_center, 15.0, blend(C_CARD, C_BLUE_FILL, 0.30));
        draw_icon(&painter, icon_center, 16.0, Icon::Sparkle, C_ACCENT, 1.5);
        painter.text(
            pos2(card.min.x + 16.0 + 40.0, y + 14.0),
            Align2::LEFT_CENTER,
            lang.assistant_setup_title(),
            semibold(16.0),
            C_TEXT,
        );
        y += 46.0;
        painter.galley(pos2(card.min.x + 16.0, y), body_galley, C_DIM);
        y += body_h + 14.0;

        let get_rect = Rect::from_min_size(pos2(card.min.x + 16.0, y), vec2(inner_w, 40.0));
        let get_resp = ui.interact(get_rect, ui.scope_id().with("assistant-get-key"), Sense::click());
        painter.rect_filled(
            get_rect,
            CornerRadius::same(10),
            if get_resp.hovered() { C_BLUE_FILL_HOVER } else { C_BLUE_FILL },
        );
        painter.text(
            get_rect.center(),
            Align2::CENTER_CENTER,
            lang.assistant_get_key(),
            semibold(13.0),
            Color32::WHITE,
        );
        if get_resp.hovered() {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if get_resp.clicked() {
            actions.push(UiAction::OpenNewTabUrl(
                "https://aistudio.google.com/apikey".to_string(),
            ));
            actions.push(UiAction::FocusOmnibox);
        }
        y += 50.0;

        let key_rect = Rect::from_min_size(pos2(card.min.x + 16.0, y), vec2(inner_w, 40.0));
        let key_id = Id::unique("nucleo_assistant_key");
        painter.rect_filled(key_rect, CornerRadius::same(10), C_FIELD);
        painter.rect_stroke(
            key_rect,
            CornerRadius::same(10),
            Stroke::new(1.0, C_BORDER),
            StrokeKind::Inside,
        );
        let key_text_rect = Rect::from_min_max(
            key_rect.min + vec2(12.0, 2.0),
            key_rect.max - vec2(12.0, 2.0),
        );
        let widget = TextEdit::singleline(&mut self.assistant_key_input)
            .id(key_id)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .background_color(Color32::TRANSPARENT)
            .text_color(C_TEXT)
            .font(font(13.0))
            .desired_width(f32::INFINITY)
            .align(Align2::LEFT_CENTER)
            .password(true)
            .hint_text(
                RichText::new(lang.assistant_key_placeholder())
                    .color(C_FAINT)
                    .font(font(13.0)),
            );
        let key_resp = ui.put(key_text_rect, widget);
        if key_resp.has_focus() {
            painter.rect_stroke(
                key_rect,
                CornerRadius::same(10),
                Stroke::new(1.2, blend(C_BORDER, C_ACCENT, 0.75)),
                StrokeKind::Inside,
            );
        }
        if key_resp.clicked() || key_resp.gained_focus() {
            actions.push(UiAction::FocusOmnibox);
            ctx.request_repaint();
        }
        y += 50.0;

        let save_rect = Rect::from_min_size(pos2(card.min.x + 16.0, y), vec2(inner_w, 40.0));
        let save_resp = ui.interact(save_rect, ui.scope_id().with("assistant-save-key"), Sense::click());
        painter.rect_filled(
            save_rect,
            CornerRadius::same(10),
            if save_resp.hovered() { C_BLUE_FILL_HOVER } else { C_BLUE_FILL },
        );
        painter.text(
            save_rect.center(),
            Align2::CENTER_CENTER,
            lang.assistant_save_key(),
            semibold(13.0),
            Color32::WHITE,
        );
        if save_resp.hovered() {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        let mut save = false;
        if key_resp.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
            save = true;
        }
        if save_resp.clicked() {
            save = true;
        }
        y += 50.0;
        if self.assistant_key_error {
            painter.text(
                pos2(card.min.x + 16.0, y),
                Align2::LEFT_TOP,
                lang.assistant_key_required(),
                font(11.5),
                Color32::from_rgb(242, 139, 130),
            );
            y += error_h;
        }
        if configured {
            let cancel_label = lang.assistant_cancel();
            let remove_label = lang.assistant_remove_key();
            let cancel_w = measure(&painter, cancel_label, semibold(12.0)) + 20.0;
            let remove_w = measure(&painter, remove_label, semibold(12.0)) + 20.0;
            let cancel_rect = Rect::from_min_size(
                pos2(card.min.x + 16.0 + inner_w - cancel_w, y),
                vec2(cancel_w, 26.0),
            );
            let cancel_resp = ui.interact(cancel_rect, ui.scope_id().with("assistant-cancel-key"), Sense::click());
            painter.text(
                cancel_rect.center(),
                Align2::CENTER_CENTER,
                cancel_label,
                semibold(12.0),
                if cancel_resp.hovered() { C_TEXT } else { C_DIM },
            );
            if cancel_resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            if cancel_resp.clicked() {
                self.assistant_show_key = false;
                self.assistant_key_error = false;
                self.assistant_focus = true;
                actions.push(UiAction::FocusOmnibox);
                ctx.request_repaint();
            }
            let remove_rect = Rect::from_min_size(
                pos2(card.min.x + 16.0, y),
                vec2(remove_w, 26.0),
            );
            let remove_resp = ui.interact(remove_rect, ui.scope_id().with("assistant-remove-key"), Sense::click());
            let danger = Color32::from_rgb(242, 139, 130);
            painter.text(
                remove_rect.center(),
                Align2::CENTER_CENTER,
                remove_label,
                semibold(12.0),
                if remove_resp.hovered() { blend(danger, Color32::WHITE, 0.25) } else { danger },
            );
            if remove_resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            if remove_resp.clicked() {
                actions.push(UiAction::ClearAiKey);
                actions.push(UiAction::FocusOmnibox);
                ctx.request_repaint();
            }
        }
        if save {
            let key = self.assistant_key_input.trim().to_string();
            if key.is_empty() {
                self.assistant_key_error = true;
            } else {
                self.assistant_key_error = false;
                actions.push(UiAction::SaveAiKey(key));
                actions.push(UiAction::FocusOmnibox);
            }
            ctx.request_repaint();
        }
    }
}

// ── Fonts / colours ──────────────────────────────────────────────────────────

fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

fn accent_color(engine: EngineId) -> Color32 {
    let (r, g, b) = engine.accent_rgb();
    Color32::from_rgb(r, g, b)
}

fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

fn measure(painter: &Painter, text: &str, font: FontId) -> f32 {
    painter
        .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
        .size()
        .x
}

fn truncate_to_width(painter: &Painter, text: &str, font: FontId, max_width: f32) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    if measure(painter, text, font.clone()) <= max_width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut low = 0usize;
    let mut high = chars.len();
    while low < high {
        let mid = (low + high + 1) / 2;
        let mut trial: String = chars[..mid].iter().collect();
        trial.push('…');
        if measure(painter, &trial, font.clone()) <= max_width {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let mut out: String = chars[..low].iter().collect();
    out.push('…');
    out
}

// ── Tab favicons ─────────────────────────────────────────────────────────────

const FAVICON_PALETTE: [Color32; 8] = [
    Color32::from_rgb(86, 150, 255),
    Color32::from_rgb(155, 109, 255),
    Color32::from_rgb(62, 196, 148),
    Color32::from_rgb(240, 154, 72),
    Color32::from_rgb(236, 100, 122),
    Color32::from_rgb(74, 190, 214),
    Color32::from_rgb(176, 132, 92),
    Color32::from_rgb(132, 158, 255),
];

/// Only plain text queries go to Google's autocomplete endpoint, not URLs or
/// internal schemes.
fn should_fetch_google(query: &str) -> bool {
    let lower = query.trim().to_ascii_lowercase();
    if lower.is_empty() || lower.contains(' ') {
        return !lower.is_empty() && !lower.contains("://");
    }
    if lower.contains("://") || lower.starts_with("about:") || lower.starts_with("chrome:") || lower.starts_with("nucleo:") || lower.starts_with("file:") {
        return false;
    }
    // A single word with a dot and a common TLD is treated as a URL. Other
    // dotted words (node.js, socket.io, vue.js…) are sent to Google.
    if let Some((_, tld)) = lower.rsplit_once('.') {
        const TLDS: &[&str] = &[
            "com", "org", "net", "edu", "gov", "info", "io", "dev", "app", "ai", "co", "me",
            "tv", "xyz", "online", "store", "site", "web", "gg", "to", "ly", "be", "es", "mx",
            "ar", "uk", "de", "fr", "it", "nl", "us", "ca", "jp", "ru", "in", "br", "ch", "se",
            "no", "eu",
        ];
        if TLDS.contains(&tld) {
            return false;
        }
    }
    true
}

/// Relevance of one history/bookmark/search entry for the typed query.
fn match_score(q_lower: &str, title: &str, url: &str) -> Option<f64> {
    let title_l = title.to_lowercase();
    let url_l = url.to_lowercase();
    let host_l = host_of(url).to_lowercase();
    let base = if title_l == q_lower || url_l == q_lower || host_l == q_lower {
        1000.0
    } else if title_l.starts_with(q_lower) {
        760.0
    } else if host_l.starts_with(q_lower) || url_l.starts_with(q_lower) {
        680.0
    } else if title_l.contains(q_lower) {
        540.0
    } else if url_l.contains(q_lower) {
        430.0
    } else if !q_lower.is_empty()
        && q_lower
            .split_whitespace()
            .all(|word| title_l.contains(word) || url_l.contains(word))
    {
        330.0
    } else {
        return None;
    };
    Some(base)
}

fn host_of(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(|host| host.to_string()))
        .map(|host| host.trim_start_matches("www.").to_string())
        .unwrap_or_default()
}

fn tab_accent(tab: &Tab) -> Color32 {
    if tab.is_start() {
        return C_RUST;
    }
    let host = host_of(&tab.url);
    let hash = host
        .bytes()
        .fold(0u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
    FAVICON_PALETTE[(hash as usize) % FAVICON_PALETTE.len()]
}

fn favicon_initial(tab: &Tab) -> String {
    if tab.is_start() {
        return "N".to_string();
    }
    host_of(&tab.url)
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "•".to_string())
}

// ── Vector icons ─────────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
enum Icon {
    Back,
    Forward,
    Reload,
    Star,
    Sparkle,
    Plus,
    Close,
    ChevronDown,
    Search,
    Lock,
    Globe,
    Check,
    Menu,
    History,
    Download,
    Settings,
    Shield,
    Puzzle,
    ArrowUp,
}

fn draw_icon(painter: &Painter, center: Pos2, size: f32, icon: Icon, color: Color32, width: f32) {
    let s = size * 0.5;
    let stroke = Stroke::new(width, color);
    let pt = |x: f32, y: f32| pos2(center.x + x * s, center.y + y * s);

    match icon {
        Icon::Back => {
            painter.add(Shape::line(
                vec![pt(0.06, -0.72), pt(-0.62, 0.0), pt(0.06, 0.72)],
                stroke,
            ));
            painter.line_segment([pt(-0.62, 0.0), pt(0.82, 0.0)], stroke);
        }
        Icon::Forward => {
            painter.add(Shape::line(
                vec![pt(-0.06, -0.72), pt(0.62, 0.0), pt(-0.06, 0.72)],
                stroke,
            ));
            painter.line_segment([pt(0.62, 0.0), pt(-0.82, 0.0)], stroke);
        }
        Icon::Reload => {
            let radius = 0.68;
            let start = -0.95_f32;
            let sweep = 1.62 * std::f32::consts::TAU;
            let steps = 28;
            let mut pts = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let angle = start + sweep * (i as f32 / steps as f32);
                pts.push(pt(angle.cos() * radius, angle.sin() * radius));
            }
            painter.add(Shape::line(pts, stroke));
            let sx = start.cos() * radius;
            let sy = start.sin() * radius;
            let tx = -start.sin();
            let ty = start.cos();
            let tip = pt(sx + tx * 0.62, sy + ty * 0.62);
            let base_in = pt(sx - tx * 0.06 - ty * 0.40, sy - ty * 0.06 + tx * 0.40);
            let base_out = pt(sx - tx * 0.06 + ty * 0.40, sy - ty * 0.06 - tx * 0.40);
            painter.add(Shape::convex_polygon(
                vec![tip, base_in, base_out],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Star => {
            let mut pts = Vec::with_capacity(10);
            for index in 0..10 {
                let angle = -std::f32::consts::FRAC_PI_2
                    + index as f32 * std::f32::consts::PI / 5.0;
                let radius = if index % 2 == 0 { 0.86 } else { 0.38 };
                pts.push(pt(angle.cos() * radius, angle.sin() * radius));
            }
            painter.add(Shape::closed_line(pts, stroke));
        }
        Icon::Sparkle => {
            painter.add(Shape::closed_line(
                vec![
                    pt(0.0, -0.86),
                    pt(0.24, -0.24),
                    pt(0.86, 0.0),
                    pt(0.24, 0.24),
                    pt(0.0, 0.86),
                    pt(-0.24, 0.24),
                    pt(-0.86, 0.0),
                    pt(-0.24, -0.24),
                ],
                stroke,
            ));
            painter.circle_filled(pt(-0.58, -0.58), (0.13 * s).max(1.0), color);
        }
        Icon::Plus => {
            painter.line_segment([pt(-0.68, 0.0), pt(0.68, 0.0)], stroke);
            painter.line_segment([pt(0.0, -0.68), pt(0.0, 0.68)], stroke);
        }
        Icon::ArrowUp => {
            painter.line_segment([pt(0.0, 0.74), pt(0.0, -0.66)], stroke);
            painter.add(Shape::line(
                vec![pt(-0.62, -0.04), pt(0.0, -0.68), pt(0.62, -0.04)],
                stroke,
            ));
        }
        Icon::Close => {
            painter.line_segment([pt(-0.58, -0.58), pt(0.58, 0.58)], stroke);
            painter.line_segment([pt(0.58, -0.58), pt(-0.58, 0.58)], stroke);
        }
        Icon::ChevronDown => {
            painter.add(Shape::line(
                vec![pt(-0.6, -0.28), pt(0.0, 0.34), pt(0.6, -0.28)],
                stroke,
            ));
        }
        Icon::Search => {
            painter.circle_stroke(pt(-0.12, -0.12), 0.56 * s, stroke);
            painter.line_segment([pt(0.30, 0.30), pt(0.80, 0.80)], stroke);
        }
        Icon::Lock => {
            let body = Rect::from_min_max(
                pos2(center.x - 0.56 * s, center.y - 0.04 * s),
                pos2(center.x + 0.56 * s, center.y + 0.76 * s),
            );
            let radius = (0.18 * s).clamp(1.0, 5.0).round() as u8;
            painter.rect_filled(body, CornerRadius::same(radius), color);
            let shackle_r = 0.34 * s;
            let cc = pos2(center.x, center.y - 0.08 * s);
            let steps = 14;
            let mut pts = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let angle = std::f32::consts::PI
                    + std::f32::consts::PI * (i as f32 / steps as f32);
                pts.push(pos2(cc.x + angle.cos() * shackle_r, cc.y + angle.sin() * shackle_r));
            }
            painter.add(Shape::line(pts, stroke));
            painter.circle_filled(
                pos2(center.x, center.y + 0.34 * s),
                (0.11 * s).max(1.2),
                C_FIELD,
            );
        }
        Icon::Globe => {
            painter.circle_stroke(center, 0.76 * s, stroke);
            let mut pts = Vec::with_capacity(25);
            for i in 0..=24 {
                let angle = std::f32::consts::TAU * (i as f32 / 24.0);
                pts.push(pos2(
                    center.x + angle.cos() * 0.34 * s,
                    center.y + angle.sin() * 0.76 * s,
                ));
            }
            painter.add(Shape::closed_line(pts, stroke));
            painter.line_segment([pt(-0.76, 0.0), pt(0.76, 0.0)], stroke);
        }
        Icon::Check => {
            painter.add(Shape::line(
                vec![pt(-0.55, 0.02), pt(-0.12, 0.46), pt(0.62, -0.46)],
                Stroke::new(width.max(1.8), color),
            ));
        }
        Icon::Menu => {
            for dy in [-0.52, 0.0, 0.52] {
                painter.line_segment([pt(-0.72, dy), pt(0.72, dy)], stroke);
            }
        }
        Icon::History => {
            painter.circle_stroke(center, 0.72 * s, stroke);
            painter.add(Shape::line(
                vec![pt(0.0, -0.40), pt(0.0, 0.04), pt(0.36, 0.24)],
                stroke,
            ));
        }
        Icon::Download => {
            painter.line_segment([pt(0.0, -0.76), pt(0.0, 0.30)], stroke);
            painter.add(Shape::line(
                vec![pt(-0.46, -0.14), pt(0.0, 0.32), pt(0.46, -0.14)],
                stroke,
            ));
            painter.line_segment([pt(-0.66, 0.74), pt(0.66, 0.74)], stroke);
        }
        Icon::Settings => {
            painter.circle_stroke(center, 0.32 * s, stroke);
            for index in 0..8 {
                let angle = std::f32::consts::TAU * (index as f32 / 8.0);
                let inner = 0.50 * s;
                let outer = 0.80 * s;
                painter.line_segment(
                    [
                        pos2(center.x + angle.cos() * inner, center.y + angle.sin() * inner),
                        pos2(center.x + angle.cos() * outer, center.y + angle.sin() * outer),
                    ],
                    stroke,
                );
            }
        }
        Icon::Puzzle => {
            let body = Rect::from_center_size(pt(0.0, 0.12), vec2(1.05 * s, 1.05 * s));
            painter.rect_stroke(body, CornerRadius::same((0.2 * s) as u8), stroke, StrokeKind::Middle);
            painter.circle_stroke(pt(0.0, -0.42), 0.22 * s, stroke);
            painter.circle_stroke(pt(0.55, 0.12), 0.22 * s, stroke);
            painter.circle_stroke(pt(-0.26, 0.64), 0.22 * s, stroke);
        }
        Icon::Shield => {
            painter.add(Shape::closed_line(
                vec![
                    pt(0.0, -0.82),
                    pt(0.68, -0.52),
                    pt(0.68, 0.02),
                    pt(0.48, 0.44),
                    pt(0.0, 0.84),
                    pt(-0.48, 0.44),
                    pt(-0.68, 0.02),
                    pt(-0.68, -0.52),
                ],
                stroke,
            ));
            painter.add(Shape::line(
                vec![pt(-0.28, 0.02), pt(-0.06, 0.24), pt(0.32, -0.18)],
                stroke,
            ));
        }
    }
}

fn draw_engine_icon(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    engine: EngineId,
    color: Color32,
    width: f32,
) {
    match engine {
        EngineId::Tor => {
            painter.circle_stroke(center, radius, Stroke::new(width, color));
            painter.circle_stroke(center, radius * 0.58, Stroke::new(width, color));
            painter.circle_filled(center, (radius * 0.24).max(1.4), color);
        }
        EngineId::Chrononium => {
            let r = radius;
            let pts = vec![
                pos2(center.x, center.y - r),
                pos2(center.x + r * 0.34, center.y - r * 0.34),
                pos2(center.x + r, center.y),
                pos2(center.x + r * 0.34, center.y + r * 0.34),
                pos2(center.x, center.y + r),
                pos2(center.x - r * 0.34, center.y + r * 0.34),
                pos2(center.x - r, center.y),
                pos2(center.x - r * 0.34, center.y - r * 0.34),
            ];
            painter.add(Shape::convex_polygon(
                pts.clone(),
                with_alpha(color, 50),
                Stroke::NONE,
            ));
            painter.add(Shape::closed_line(pts, Stroke::new(width, color)));
            painter.circle_filled(center, (r * 0.23).max(1.4), color);
        }
    }
}
