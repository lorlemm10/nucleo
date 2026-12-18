use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::text::CCursorRange;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId,
    Frame, Id, Key, Margin, Modifiers, Painter, Pos2, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind, TextEdit, Ui, pos2, vec2,
};
use url::Url;

use crate::browser::{BASE_CHROME_HEIGHT, Browser, ENGINE_ROW_HEIGHT, Tab};
use crate::engines::EngineId;
use crate::extensions::Store;
use crate::pages::InternalPage;

// ── Palette ──────────────────────────────────────────────────────────────────

const C_BG: Color32 = Color32::from_rgb(8, 11, 17);
const C_TABBAR: Color32 = Color32::from_rgb(11, 14, 21);
const C_NAV: Color32 = Color32::from_rgb(20, 25, 36);
const C_PANEL: Color32 = Color32::from_rgb(13, 17, 25);
const C_FIELD: Color32 = Color32::from_rgb(10, 14, 21);
const C_CARD: Color32 = Color32::from_rgb(15, 20, 30);
const C_HOVER: Color32 = Color32::from_rgb(33, 42, 58);
const C_BORDER: Color32 = Color32::from_rgb(38, 47, 63);
const C_BORDER_SOFT: Color32 = Color32::from_rgb(28, 36, 50);
const C_TEXT: Color32 = Color32::from_rgb(241, 245, 250);
const C_DIM: Color32 = Color32::from_rgb(154, 166, 184);
const C_FAINT: Color32 = Color32::from_rgb(104, 118, 138);
const C_RUST: Color32 = Color32::from_rgb(233, 101, 59);
const C_RUST_HOVER: Color32 = Color32::from_rgb(244, 122, 82);
const C_GREEN: Color32 = Color32::from_rgb(62, 207, 142);

const TAB_BAR_H: f32 = 42.0;
const NAV_BAR_H: f32 = 56.0;
const CARD_GAP: f32 = 10.0;
const MENU_PANEL_WIDTH: f32 = 300.0;
const EXT_MENU_WIDTH: f32 = 376.0;
const EXT_MENU_ROW_H: f32 = 40.0;
const EXT_MENU_MAX_ROWS: usize = 5;
const SUGGESTION_ROW_H: f32 = 46.0;
const SUGGESTION_MAX_ROWS: usize = 8;
const SUGGESTION_GAP: f32 = 8.0;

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
    OpenExtension { id: String, popup_only: bool },
    PinExtension { id: String, pinned: bool },
    RemoveExtension { id: String },
    InstallStore { store: Store, id: String },
    OpenExtensionsSettings,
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
    pub account_open: bool,
    pub(crate) focus_request: bool,
    pub(crate) select_all: bool,
    last_tab_id: Option<u64>,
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
            account_open: false,
            focus_request: false,
            select_all: false,
            last_tab_id: None,
            suggest_last_input: String::new(),
            suggest_selected: None,
            suggest_dismissed: false,
            suggest_pending: None,
            suggest_requested_query: String::new(),
            google_query: String::new(),
            google_items: Vec::new(),
        }
    }

    /// Height of the Rust-drawn chrome at the top of the window. WebView2 is
    /// moved below it, so any inline list (engine picker, omni-box suggestions,
    /// extensions popup) needs its height counted here.
    pub fn chrome_height(&self, browser: &Browser) -> f32 {
        let mut height = BASE_CHROME_HEIGHT;
        if self.engine_menu_open {
            height += ENGINE_ROW_HEIGHT;
        }
        if self.extensions_open {
            height += 8.0 + self.extensions_menu_body(browser) + 8.0;
        }
        if self.suggestions_open(browser) {
            height += SUGGESTION_GAP + self.suggestion_panel_height(browser);
        }
        height
    }

    /// Close the inline engine picker, the panels and the suggestion menu.
    pub fn close_overlays(&mut self) {
        self.engine_menu_open = false;
        self.menu_open = false;
        self.extensions_open = false;
        self.account_open = false;
        self.suggest_selected = None;
        self.suggest_pending = None;
        self.suggest_dismissed = false;
    }

    /// Width of the right-hand panel when one is open; the WebView is narrowed
    /// so the egui-drawn panel stays visible next to the page. The extensions
    /// popup is drawn inline below the toolbar instead, so it does not count.
    pub fn side_panel_width(&self) -> f32 {
        if self.menu_open || self.account_open {
            MENU_PANEL_WIDTH
        } else {
            0.0
        }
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

    fn suggestion_panel_height(&self, browser: &Browser) -> f32 {
        let count = self.suggestion_list(browser).len();
        if count == 0 {
            0.0
        } else {
            10.0 + count.min(SUGGESTION_MAX_ROWS) as f32 * SUGGESTION_ROW_H
        }
    }

    fn suggestions_open(&self, browser: &Browser) -> bool {
        self.editing && !self.suggest_dismissed && !self.suggestion_list(browser).is_empty()
    }

    fn suggestion_list(&self, browser: &Browser) -> Vec<Suggestion> {
        let query = self.omnibox.trim();
        let q = query.to_lowercase();
        // (score, kind priority, item)
        let mut scored: Vec<(f64, u8, Suggestion)> = Vec::new();
        let max_recent = 1_800_000_000.0_f64;
        let recency = |timestamp: u64| -> f64 {
            ((timestamp as f64) / max_recent).clamp(0.0, 1.0) * 100.0
        };
        if q.is_empty() {
            for entry in browser.search_entries().iter().take(80) {
                let target = if entry.url.is_empty() {
                    entry.term.clone()
                } else {
                    entry.url.clone()
                };
                scored.push((
                    recency(entry.last_used) + 20.0,
                    3,
                    Suggestion {
                        kind: SuggestionKind::Search,
                        title: entry.term.clone(),
                        subtitle: target.clone(),
                        target,
                    },
                ));
            }
            for entry in browser.bookmark_entries().iter().take(80) {
                scored.push((
                    recency(entry.added_at) + 10.0,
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
            for entry in browser.history_entries().iter().take(120) {
                scored.push((
                    recency(entry.visited_at),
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
        } else {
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
        let local_limit = if q.is_empty() { SUGGESTION_MAX_ROWS } else { 6 };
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

    // ── Extensions popup height ────────────────────────────────────────────

    fn notice_height(message: &str) -> f32 {
        let lines = ((message.chars().count() as f32) / 52.0).ceil().clamp(1.0, 4.0);
        lines * 15.0 + 14.0
    }

    fn extensions_menu_body(&self, browser: &Browser) -> f32 {
        let mut height = 10.0 + 34.0; // padding + header
        if let Some((_, message)) = browser.extension_notice() {
            height += Self::notice_height(message) + 8.0;
        }
        if browser.store_candidate().is_some() {
            height += 54.0 + 8.0;
        }
        let list = browser.extensions_snapshot();
        if list.is_empty() {
            height += 44.0;
        } else {
            let visible = list.len().min(EXT_MENU_MAX_ROWS);
            height += visible as f32 * (EXT_MENU_ROW_H + 4.0);
            if list.len() > visible {
                height += 22.0;
            }
            height += 4.0;
        }
        height += 1.0 + 16.0; // divider and margins
        height += 38.0; // manage button
        height += 10.0; // bottom padding
        height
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
            self.account_open = false;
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
        self.account_open = false;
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
        self.account_open = false;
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
        self.account_open = false;
        self.suggest_selected = None;
        self.suggest_dismissed = false;
        self.suggest_pending = None;
    }

    pub fn on_blur_from_page(&mut self, browser: &Browser) {
        // Do not close the menu here: clicking the menu button blurs the
        // WebView, so closing on blur would make the menu impossible to open
        // while the page has keyboard focus. Esc, the X button and the other
        // chrome controls close it instead.
        if self.editing {
            self.editing = false;
            self.omnibox = browser.active_display_url();
            self.focus_request = false;
            self.select_all = false;
            self.suggest_selected = None;
            self.suggest_pending = None;
        }
    }

    pub fn on_engine_changed(&mut self, browser: &Browser, from_page: bool) {
        self.engine_menu_open = false;
        self.menu_open = false;
        self.extensions_open = false;
        self.account_open = false;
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
        style.visuals.window_fill = C_PANEL;
        style.visuals.extreme_bg_color = C_FIELD;
        style.visuals.text_edit_bg_color = Some(Color32::TRANSPARENT);
        style.visuals.weak_text_color = Some(C_FAINT);
        style.visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(233, 101, 59, 115);
        style.visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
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
            self.account_open = false;
            actions.push(UiAction::OpenInternal(InternalPage::History));
        }
        if k_downloads {
            self.menu_open = false;
            self.extensions_open = false;
            self.account_open = false;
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
                || self.account_open)
        {
            let was_editing = self.editing;
            self.engine_menu_open = false;
            self.menu_open = false;
            self.extensions_open = false;
            self.account_open = false;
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

        // Base chrome background.
        painter.rect_filled(full, 0.0, C_BG);
        painter.rect_filled(r(0.0, 0.0, w, TAB_BAR_H), 0.0, C_TABBAR);
        painter.rect_filled(r(0.0, TAB_BAR_H, w, NAV_BAR_H), 0.0, C_NAV);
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
            self.account_open = false;
            actions.push(UiAction::Home);
        }

        // ── Tabs ─────────────────────────────────────────────────────────────
        let tabs_x = 50.0;
        let gap = 4.0;
        let tab_count = browser.tabs.len().max(1) as f32;
        let available = (w - tabs_x - 46.0).max(120.0);
        // Shrink tabs as needed so every open tab stays visible and never covers «+».
        let tab_w = ((available - gap * (tab_count - 1.0)) / tab_count).clamp(12.0, 236.0);
        let tab_top = 6.0;
        let tab_height = 36.0;

        for (index, tab) in browser.tabs.iter().enumerate() {
            let x = tabs_x + index as f32 * (tab_w + gap);
            let tab_rect = r(x, tab_top, tab_w, tab_height);
            let active_tab = index == browser.active;
            let tab_resp = ui.interact(tab_rect, ui.scope_id().with(("tab", tab.id)), Sense::click());
            let tab_hover = tab_resp.hovered();
            let compact = tab_w < 104.0;
            let tiny = tab_w < 46.0;

            let corners = CornerRadius {
                nw: 11,
                ne: 11,
                sw: 0,
                se: 0,
            };
            if active_tab {
                painter.rect_filled(tab_rect, corners, C_NAV);
                let line_w = tab_w - 28.0;
                if line_w > 2.0 {
                    painter.rect_filled(
                        r(x + 14.0, tab_top + 1.0, line_w, 2.0),
                        CornerRadius::same(1),
                        C_RUST,
                    );
                }
            } else if tab_hover {
                painter.rect_filled(tab_rect, corners, Color32::from_rgb(18, 23, 34));
            }

            // Close button. In tiny tabs it replaces the favicon on hover.
            let close_rect = if tiny {
                r(x + tab_w * 0.5 - 10.0, tab_top + 8.0, 20.0, 20.0)
            } else {
                r(x + tab_w - 27.0, tab_top + 8.0, 20.0, 20.0)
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
                let fav_center = origin + vec2(fav_x, tab_top + 19.0);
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
                let title_color = if active_tab {
                    C_TEXT
                } else if tab_hover {
                    Color32::from_rgb(216, 224, 236)
                } else {
                    C_DIM
                };
                let title_left = x + 33.0;
                let title_right = x + tab_w - if show_close { 31.0 } else { 12.0 };
                let title_width = (title_right - title_left).max(8.0);
                let title_text = if tab.title.trim().is_empty() {
                    lang.new_tab()
                } else {
                    tab.title.as_str()
                };
                let title = truncate_to_width(&painter, title_text, title_font.clone(), title_width);
                painter
                    .with_clip_rect(r(title_left - 1.0, tab_top + 3.0, title_width + 4.0, 30.0))
                    .text(
                        origin + vec2(title_left, tab_top + 19.0),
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
        let plus_x = (tabs_x + tab_count * tab_w + (tab_count - 1.0) * gap + 6.0).min(w - 42.0);
        let plus_rect = r(plus_x, 9.0, 28.0, 28.0);
        let plus_resp = ui.interact(plus_rect, ui.scope_id().with("new-tab"), Sense::click());
        if plus_resp.hovered() {
            painter.rect_filled(plus_rect, CornerRadius::same(8), C_HOVER);
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        draw_icon(
            &painter,
            plus_rect.center(),
            13.0,
            Icon::Plus,
            if plus_resp.hovered() { C_TEXT } else { C_DIM },
            1.8,
        );
        if plus_resp.clicked() {
            self.engine_menu_open = false;
            self.menu_open = false;
            self.extensions_open = false;
            self.account_open = false;
            actions.push(UiAction::NewTab);
        }

        // ── Navigation buttons ───────────────────────────────────────────────
        let active_tab = browser.active_tab();
        let can_back = active_tab.map(|tab| tab.can_back).unwrap_or(false);
        let can_forward = active_tab.map(|tab| tab.can_forward).unwrap_or(false);
        let loading = active_tab.map(|tab| tab.loading).unwrap_or(false);
        let nav_items: [(Icon, bool, UiAction); 4] = [
            (Icon::Back, can_back, UiAction::Back),
            (Icon::Forward, can_forward, UiAction::Forward),
            (
                if loading { Icon::Close } else { Icon::Reload },
                true,
                if loading { UiAction::Stop } else { UiAction::Reload },
            ),
            (Icon::Home, true, UiAction::Home),
        ];
        for (i, (icon, enabled, action)) in nav_items.into_iter().enumerate() {
            let rect = r(12.0 + i as f32 * 37.0, 53.0, 34.0, 34.0);
            let resp = ui.interact(
                rect,
                ui.scope_id().with(("nav", i)),
                if enabled { Sense::click() } else { Sense::hover() },
            );
            let hovered = enabled && resp.hovered();
            if hovered {
                painter.rect_filled(rect, CornerRadius::same(10), C_HOVER);
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            let color = if !enabled {
                Color32::from_rgba_unmultiplied(104, 118, 138, 120)
            } else if hovered {
                C_TEXT
            } else {
                C_DIM
            };
            draw_icon(&painter, rect.center(), 18.0, icon, color, 1.85);
            if enabled && resp.clicked() {
                self.engine_menu_open = false;
                self.menu_open = false;
            self.extensions_open = false;
            self.account_open = false;
                actions.push(action);
            }
        }

        // ── Address bar ──────────────────────────────────────────────────────
        let menu_btn_rect = r(w - 46.0, 52.0, 36.0, 36.0);
        let account_btn_rect = r(w - 88.0, 52.0, 36.0, 36.0);
        let ext_btn_rect = r(w - 130.0, 52.0, 36.0, 36.0);
        let shield_btn_rect = r(w - 172.0, 52.0, 36.0, 36.0);
        let engine_label = engine.name();
        let label_w = measure(&painter, engine_label, semibold(13.0));
        let pill_w = 12.0 + 16.0 + 7.0 + label_w + 6.0 + 9.0 + 11.0;
        let pill_rect = r(w - 180.0 - pill_w, 52.0, pill_w, 36.0);
        let pinned_exts: Vec<_> = browser
            .extensions_snapshot()
            .iter()
            .filter(|extension| extension.pinned)
            .take(4)
            .cloned()
            .collect();
        let pinned_start = pill_rect.min.x - origin.x - 6.0 - pinned_exts.len() as f32 * 36.0;
        let bar_x = 166.0;
        let bar_right = (if pinned_exts.is_empty() {
            pill_rect.min.x - origin.x - 10.0
        } else {
            pinned_start - 8.0
        })
        .max(bar_x + 120.0);
        let bar_rect = r(bar_x, 52.0, bar_right - bar_x, 36.0);
        let bar_resp = ui.interact(bar_rect, omni_id.with("bar"), Sense::click());
        let bar_hover = bar_resp.hovered();
        let editing = self.editing;

        painter.rect_filled(
            bar_rect,
            CornerRadius::same(18),
            if editing {
                Color32::from_rgb(11, 15, 23)
            } else {
                C_FIELD
            },
        );
        painter.rect_stroke(
            bar_rect,
            CornerRadius::same(18),
            Stroke::new(
                if editing { 1.4 } else { 1.0 },
                if editing {
                    C_RUST
                } else if bar_hover {
                    Color32::from_rgb(64, 78, 102)
                } else {
                    C_BORDER
                },
            ),
            StrokeKind::Inside,
        );
        if editing {
            painter.rect_stroke(
                bar_rect.expand(2.0),
                CornerRadius::same(20),
                Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(233, 101, 59, 50),
                ),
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
            draw_icon(&painter, icon_center, 16.5, Icon::Search, C_DIM, 1.8);
        } else if is_https {
            draw_icon(&painter, icon_center, 16.5, Icon::Lock, C_GREEN, 1.7);
        } else {
            draw_icon(&painter, icon_center, 16.5, Icon::Globe, C_DIM, 1.6);
        }

        let text_rect = Rect::from_min_max(
            pos2(bar_rect.min.x + 39.0, bar_rect.min.y + 2.0),
            pos2(bar_rect.max.x - 14.0, bar_rect.max.y - 2.0),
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
            self.account_open = false;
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

        // ── Engine pill ──────────────────────────────────────────────────────
        let pill_resp = ui.interact(pill_rect, ui.scope_id().with("engine-pill"), Sense::click());
        let pill_hover = pill_resp.hovered();
        let pill_open = self.engine_menu_open;
        let pill_fill = if pill_open {
            blend(C_NAV, accent, 0.20)
        } else if pill_hover {
            blend(C_NAV, accent, 0.16)
        } else {
            blend(C_NAV, accent, 0.09)
        };
        let pill_border = blend(
            C_NAV,
            accent,
            if pill_open {
                0.85
            } else if pill_hover {
                0.65
            } else {
                0.40
            },
        );
        painter.rect_filled(pill_rect, CornerRadius::same(18), pill_fill);
        painter.rect_stroke(
            pill_rect,
            CornerRadius::same(18),
            Stroke::new(1.0, pill_border),
            StrokeKind::Inside,
        );
        draw_engine_icon(
            &painter,
            pos2(pill_rect.min.x + 20.0, pill_rect.center().y),
            8.5,
            engine,
            accent,
            1.7,
        );
        painter.text(
            pos2(pill_rect.min.x + 34.0, pill_rect.center().y - 0.5),
            Align2::LEFT_CENTER,
            engine_label,
            semibold(13.0),
            C_TEXT,
        );
        draw_icon(
            &painter,
            pos2(pill_rect.max.x - 17.0, pill_rect.center().y + 0.5),
            10.0,
            Icon::ChevronDown,
            C_DIM,
            1.7,
        );
        if pill_hover {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if pill_resp.clicked() {
            self.menu_open = false;
            self.extensions_open = false;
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
                blend(C_NAV, C_GREEN, if shield_hover { 0.24 } else { 0.12 }),
            );
            painter.rect_stroke(
                shield_btn_rect,
                CornerRadius::same(11),
                Stroke::new(1.0, blend(C_NAV, C_GREEN, if shield_hover { 0.85 } else { 0.5 })),
                StrokeKind::Inside,
            );
        } else if shield_hover {
            painter.rect_filled(shield_btn_rect, CornerRadius::same(11), C_HOVER);
        }
        let shield_color = if adblock_on {
            if shield_hover { Color32::from_rgb(130, 236, 190) } else { C_GREEN }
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
            self.account_open = false;
            ctx.request_repaint();
            actions.push(UiAction::ToggleAdblock);
        }

        // ── Extensions button ────────────────────────────────────────────────
        let ext_resp = ui
            .interact(ext_btn_rect, ui.scope_id().with("extensions-button"), Sense::click())
            .on_hover_text(lang.extensions_panel_title());
        let ext_hover = ext_resp.hovered();
        if self.extensions_open {
            painter.rect_filled(ext_btn_rect, CornerRadius::same(11), blend(C_NAV, C_RUST, 0.22));
            painter.rect_stroke(
                ext_btn_rect,
                CornerRadius::same(11),
                Stroke::new(1.0, blend(C_NAV, C_RUST, 0.75)),
                StrokeKind::Inside,
            );
        } else if ext_hover {
            painter.rect_filled(ext_btn_rect, CornerRadius::same(11), C_HOVER);
        }
        draw_icon(
            &painter,
            ext_btn_rect.center(),
            18.0,
            Icon::Puzzle,
            if self.extensions_open || ext_hover { C_TEXT } else { C_DIM },
            1.7,
        );
        if ext_hover {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if ext_resp.clicked() {
            self.engine_menu_open = false;
            self.menu_open = false;
            self.account_open = false;
            self.extensions_open = !self.extensions_open;
            if self.extensions_open {
                self.editing = false;
                self.omnibox = browser.active_display_url();
                self.focus_request = false;
                self.select_all = false;
                ctx.memory_mut(|m| m.surrender_focus(omni_id));
                actions.push(UiAction::FocusOmnibox);
                actions.push(UiAction::RefreshExtensions);
            } else {
                actions.push(UiAction::FocusContent);
            }
            ctx.request_repaint();
        }

        // ── Account button ───────────────────────────────────────────────────
        let account_resp = ui
            .interact(account_btn_rect, ui.scope_id().with("account-button"), Sense::click())
            .on_hover_text(lang.account_title());
        let account_hover = account_resp.hovered();
        let account_linked = browser.google_linked();
        if self.account_open {
            painter.rect_filled(account_btn_rect, CornerRadius::same(11), blend(C_NAV, Color32::from_rgb(66, 133, 244), 0.24));
            painter.rect_stroke(
                account_btn_rect,
                CornerRadius::same(11),
                Stroke::new(1.0, blend(C_NAV, Color32::from_rgb(66, 133, 244), 0.8)),
                StrokeKind::Inside,
            );
        } else if account_hover {
            painter.rect_filled(account_btn_rect, CornerRadius::same(11), C_HOVER);
        }
        let avatar_center = account_btn_rect.center();
        let avatar_fill = if account_linked {
            Color32::from_rgb(66, 133, 244)
        } else if account_hover || self.account_open {
            C_HOVER
        } else {
            C_FIELD
        };
        painter.circle_filled(avatar_center, 12.5, avatar_fill);
        painter.circle_stroke(avatar_center, 12.5, Stroke::new(1.0, if account_linked { Color32::from_rgb(138, 180, 248) } else { C_BORDER }));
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

        // ── Pinned extension shortcuts ───────────────────────────────────────
        for (index, extension) in pinned_exts.iter().enumerate() {
            let x = pinned_start + index as f32 * 36.0;
            let rect = r(x, 54.0, 32.0, 32.0);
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
                painter.rect_filled(rect, CornerRadius::same(9), Color32::from_rgba_unmultiplied(10, 13, 20, 120));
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
            painter.rect_filled(menu_btn_rect, CornerRadius::same(11), blend(C_NAV, C_RUST, 0.22));
            painter.rect_stroke(
                menu_btn_rect,
                CornerRadius::same(11),
                Stroke::new(1.0, blend(C_NAV, C_RUST, 0.75)),
                StrokeKind::Inside,
            );
        } else if menu_hover {
            painter.rect_filled(menu_btn_rect, CornerRadius::same(11), C_HOVER);
        }
        draw_icon(
            &painter,
            menu_btn_rect.center(),
            18.0,
            if self.menu_open { Icon::Close } else { Icon::Menu },
            if self.menu_open || menu_hover { C_TEXT } else { C_DIM },
            1.8,
        );
        if menu_hover {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if menu_resp.clicked() {
            self.extensions_open = false;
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
                    blend(C_PANEL, option_accent, 0.16)
                } else if hovered {
                    Color32::from_rgb(22, 28, 40)
                } else {
                    C_CARD
                };
                let border = if selected {
                    blend(C_PANEL, option_accent, 0.85)
                } else if hovered {
                    Color32::from_rgb(66, 80, 104)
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
                        Color32::from_rgb(10, 13, 19),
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
                let text_color = if hovered {
                    C_TEXT
                } else {
                    Color32::from_rgb(222, 230, 241)
                };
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
            self.account_open = false;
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

        // ── Extensions popup (small floating card under the puzzle button) ───
        if self.extensions_open {
            let body_h = self.extensions_menu_body(browser);
            let card_x = (w - EXT_MENU_WIDTH - 10.0).max(10.0);
            let card_y = BASE_CHROME_HEIGHT + 8.0;
            let card = r(card_x, card_y, EXT_MENU_WIDTH, body_h);
            let pointer = ctx.pointer_interact_pos();
            // Clicking the empty strip left of the popup closes it.
            let strip = r(0.0, BASE_CHROME_HEIGHT, w, body_h + 16.0);
            let strip_resp = ui.interact(strip, ui.scope_id().with("ext-popup-outside"), Sense::click());
            if strip_resp.clicked() && !pointer.map_or(false, |pos| card.contains(pos)) {
                self.extensions_open = false;
                actions.push(UiAction::FocusContent);
                ctx.request_repaint();
            }
            painter.rect_filled(
                card.translate(vec2(0.0, 3.0)).expand(1.0),
                CornerRadius::same(15),
                Color32::from_rgba_unmultiplied(0, 0, 0, 90),
            );
            painter.rect_filled(card, CornerRadius::same(14), Color32::from_rgb(17, 22, 32));
            painter.rect_stroke(card, CornerRadius::same(14), Stroke::new(1.0, C_BORDER), StrokeKind::Inside);

            let pad = 12.0;
            let inner_x = card.min.x + pad;
            let inner_w = EXT_MENU_WIDTH - pad * 2.0;
            let mut y = card.min.y + 10.0;

            // Header: title and close button.
            painter.text(
                pos2(inner_x, y + 17.0),
                Align2::LEFT_CENTER,
                lang.extensions_panel_title(),
                semibold(15.0),
                C_TEXT,
            );
            let close_rect = Rect::from_min_size(pos2(card.max.x - 38.0, y + 4.0), vec2(28.0, 28.0));
            let close_resp = ui.interact(close_rect, ui.scope_id().with("ext-popup-close"), Sense::click());
            if close_resp.hovered() {
                painter.rect_filled(close_rect, CornerRadius::same(8), C_HOVER);
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            draw_icon(
                &painter,
                close_rect.center(),
                11.0,
                Icon::Close,
                if close_resp.hovered() { C_TEXT } else { C_DIM },
                1.7,
            );
            if close_resp.clicked() {
                self.extensions_open = false;
                actions.push(UiAction::FocusContent);
                ctx.request_repaint();
            }
            y += 34.0;

            if let Some((is_error, message)) = browser.extension_notice() {
                let height = Self::notice_height(message);
                let color = if is_error { Color32::from_rgb(255, 180, 164) } else { Color32::from_rgb(167, 243, 208) };
                let notice_rect = r(inner_x, y, inner_w, height);
                painter.rect_filled(
                    notice_rect,
                    CornerRadius::same(9),
                    if is_error { Color32::from_rgba_unmultiplied(233, 101, 59, 26) } else { Color32::from_rgba_unmultiplied(62, 207, 142, 22) },
                );
                let galley = painter.layout(message.to_owned(), font(11.5), color, inner_w - 16.0);
                let clipped = painter.with_clip_rect(notice_rect);
                clipped.galley(pos2(inner_x + 8.0, y + 7.0), galley, color);
                y += height + 8.0;
            }

            if let Some(store) = browser.store_candidate() {
                let store_title = match store.store {
                    Store::Chrome => "Chrome Web Store",
                    Store::Edge => "Edge Add-ons",
                };
                let store_card = r(inner_x, y, inner_w, 54.0);
                painter.rect_filled(store_card, CornerRadius::same(11), C_CARD);
                painter.rect_stroke(
                    store_card,
                    CornerRadius::same(11),
                    Stroke::new(1.0, blend(C_CARD, C_RUST, 0.55)),
                    StrokeKind::Inside,
                );
                let icon_center = pos2(store_card.min.x + 26.0, store_card.center().y);
                painter.circle_filled(icon_center, 14.0, blend(C_CARD, C_RUST, 0.30));
                draw_icon(&painter, icon_center, 14.0, Icon::Puzzle, C_RUST_HOVER, 1.6);
                let button_w = 74.0;
                let text_right = store_card.max.x - button_w - 20.0;
                let text_w = (text_right - (store_card.min.x + 46.0)).max(40.0);
                painter.text(
                    pos2(store_card.min.x + 46.0, store_card.center().y - 8.0),
                    Align2::LEFT_CENTER,
                    truncate_to_width(&painter, store_title, semibold(12.5), text_w),
                    semibold(12.5),
                    C_TEXT,
                );
                painter.text(
                    pos2(store_card.min.x + 46.0, store_card.center().y + 9.0),
                    Align2::LEFT_CENTER,
                    truncate_to_width(&painter, &store.id, font(10.5), text_w),
                    font(10.5),
                    C_FAINT,
                );
                let button = Rect::from_min_size(
                    pos2(store_card.max.x - button_w - 10.0, store_card.center().y - 14.0),
                    vec2(button_w, 28.0),
                );
                let resp = ui.interact(
                    button,
                    ui.scope_id().with(("store-install", store.id.as_str())),
                    Sense::click(),
                );
                painter.rect_filled(
                    button,
                    CornerRadius::same(8),
                    if resp.hovered() { C_RUST_HOVER } else { C_RUST },
                );
                painter.text(
                    button.center() + vec2(0.0, -0.5),
                    Align2::CENTER_CENTER,
                    lang.extensions_install(),
                    semibold(11.5),
                    Color32::WHITE,
                );
                if resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    actions.push(UiAction::InstallStore {
                        store: store.store,
                        id: store.id.clone(),
                    });
                }
                y += 54.0 + 8.0;
            }

            let extensions_list = browser.extensions_snapshot();
            if extensions_list.is_empty() {
                let galley = painter.layout(
                    lang.extensions_panel_empty().to_owned(),
                    font(12.0),
                    C_DIM,
                    inner_w,
                );
                let clipped = painter.with_clip_rect(r(inner_x, y, inner_w, 44.0));
                clipped.galley(pos2(inner_x, y + 4.0), galley, C_DIM);
            } else {
                let visible = extensions_list.len().min(EXT_MENU_MAX_ROWS);
                for extension in extensions_list.iter().take(visible) {
                    let row = r(inner_x, y, inner_w, EXT_MENU_ROW_H);
                    let row_hover = pointer.map_or(false, |pos| row.contains(pos));
                    let row_body = Rect::from_min_max(row.min, pos2(row.max.x - 92.0, row.max.y));
                    let open_resp = ui.interact(
                        row_body,
                        ui.scope_id().with(("ext-popup-open", extension.id.as_str())),
                        Sense::click(),
                    );
                    painter.rect_filled(
                        row,
                        CornerRadius::same(9),
                        if row_hover { C_HOVER } else { C_CARD },
                    );
                    if !extension.enabled {
                        painter.rect_filled(
                            row,
                            CornerRadius::same(9),
                            Color32::from_rgba_unmultiplied(10, 13, 20, 110),
                        );
                    }
                    let icon_center = pos2(row.min.x + 21.0, row.center().y);
                    painter.circle_filled(
                        icon_center,
                        12.0,
                        if extension.enabled { blend(C_CARD, C_RUST, 0.62) } else { C_HOVER },
                    );
                    let initial = extension
                        .name
                        .chars()
                        .find(|ch| ch.is_alphanumeric())
                        .map(|ch| ch.to_ascii_uppercase().to_string())
                        .unwrap_or_else(|| "E".to_string());
                    painter.text(
                        icon_center + vec2(0.0, -0.5),
                        Align2::CENTER_CENTER,
                        initial,
                        bold(11.5),
                        Color32::WHITE,
                    );
                    let name_w = (row.max.x - 92.0 - (row.min.x + 40.0)).max(30.0);
                    painter.text(
                        pos2(row.min.x + 40.0, row.center().y - 0.5),
                        Align2::LEFT_CENTER,
                        truncate_to_width(&painter, &extension.name, semibold(12.5), name_w),
                        semibold(12.5),
                        if extension.enabled { C_TEXT } else { C_DIM },
                    );
                    if open_resp.hovered() || open_resp.clicked() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if open_resp.clicked() {
                        actions.push(UiAction::OpenExtension {
                            id: extension.id.clone(),
                            popup_only: true,
                        });
                    }

                    // Compact icon buttons: pin, configure, uninstall.
                    let button_y = row.center().y - 13.0;

                    let pin_rect = Rect::from_min_size(pos2(row.max.x - 82.0, button_y), vec2(26.0, 26.0));
                    let pin_resp = ui.interact(
                        pin_rect,
                        ui.scope_id().with(("ext-popup-pin", extension.id.as_str())),
                        Sense::click(),
                    );
                    let pin_active = extension.pinned;
                    if pin_active {
                        painter.rect_filled(pin_rect, CornerRadius::same(7), blend(C_CARD, C_RUST, 0.32));
                    } else if pin_resp.hovered() {
                        painter.rect_filled(pin_rect, CornerRadius::same(7), C_FIELD);
                    }
                    draw_icon(
                        &painter,
                        pin_rect.center(),
                        13.5,
                        Icon::Pin,
                        if pin_active { C_RUST_HOVER } else if pin_resp.hovered() { C_TEXT } else { C_DIM },
                        1.6,
                    );
                    if pin_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if pin_resp.clicked() {
                        actions.push(UiAction::PinExtension {
                            id: extension.id.clone(),
                            pinned: !pin_active,
                        });
                    }

                    let has_config = extension.configure_path().is_some();
                    let config_rect = Rect::from_min_size(pos2(row.max.x - 54.0, button_y), vec2(26.0, 26.0));
                    let config_resp = ui.interact(
                        config_rect,
                        ui.scope_id().with(("ext-popup-config", extension.id.as_str())),
                        if has_config { Sense::click() } else { Sense::hover() },
                    );
                    if has_config && config_resp.hovered() {
                        painter.rect_filled(config_rect, CornerRadius::same(7), C_FIELD);
                    }
                    draw_icon(
                        &painter,
                        config_rect.center(),
                        13.5,
                        Icon::Settings,
                        if !has_config {
                            Color32::from_rgba_unmultiplied(104, 118, 138, 100)
                        } else if config_resp.hovered() {
                            C_TEXT
                        } else {
                            C_DIM
                        },
                        1.6,
                    );
                    if has_config && config_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if has_config && config_resp.clicked() {
                        actions.push(UiAction::OpenExtension {
                            id: extension.id.clone(),
                            popup_only: false,
                        });
                    }

                    let remove_rect = Rect::from_min_size(pos2(row.max.x - 26.0, button_y), vec2(26.0, 26.0));
                    let remove_resp = ui.interact(
                        remove_rect,
                        ui.scope_id().with(("ext-popup-remove", extension.id.as_str())),
                        Sense::click(),
                    );
                    if remove_resp.hovered() {
                        painter.rect_filled(
                            remove_rect,
                            CornerRadius::same(7),
                            Color32::from_rgba_unmultiplied(233, 101, 59, 46),
                        );
                    }
                    draw_icon(
                        &painter,
                        remove_rect.center(),
                        13.5,
                        Icon::Trash,
                        if remove_resp.hovered() { Color32::from_rgb(255, 180, 164) } else { C_DIM },
                        1.6,
                    );
                    if remove_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if remove_resp.clicked() {
                        actions.push(UiAction::RemoveExtension {
                            id: extension.id.clone(),
                        });
                    }
                    y += EXT_MENU_ROW_H + 4.0;
                }
                if extensions_list.len() > visible {
                    painter.text(
                        pos2(inner_x + 4.0, y + 10.0),
                        Align2::LEFT_CENTER,
                        lang.extensions_more(extensions_list.len() - visible),
                        font(11.0),
                        C_FAINT,
                    );
                    y += 22.0;
                }
            }
            y += 4.0;
            painter.line_segment(
                [pos2(inner_x, y + 8.5), pos2(inner_x + inner_w, y + 8.5)],
                Stroke::new(1.0, C_BORDER_SOFT),
            );
            y += 17.0;

            // Footer: open the Extensions section in Settings.
            let manage_rect = r(inner_x, y, inner_w, 38.0);
            let manage_resp = ui.interact(
                manage_rect,
                ui.scope_id().with("ext-popup-manage"),
                Sense::click(),
            );
            if manage_resp.hovered() {
                painter.rect_filled(manage_rect, CornerRadius::same(10), C_HOVER);
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            draw_icon(
                &painter,
                pos2(manage_rect.min.x + 14.0, manage_rect.center().y),
                16.0,
                Icon::Settings,
                if manage_resp.hovered() { C_TEXT } else { C_DIM },
                1.7,
            );
            painter.text(
                pos2(manage_rect.min.x + 34.0, manage_rect.center().y - 0.5),
                Align2::LEFT_CENTER,
                lang.extensions_manage(),
                if manage_resp.hovered() { semibold(13.0) } else { font(13.0) },
                if manage_resp.hovered() { C_TEXT } else { Color32::from_rgb(222, 230, 241) },
            );
            if manage_resp.clicked() {
                self.extensions_open = false;
                actions.push(UiAction::OpenExtensionsSettings);
                ctx.request_repaint();
            }
        }

        // ── Account panel ────────────────────────────────────────────────────
        if self.account_open {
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
            let mut y = top + 20.0;
            let linked = browser.google_linked();
            let avatar = pos2(origin.x + inner_x + 24.0, origin.y + y + 22.0);
            painter.circle_filled(avatar, 24.0, if linked { Color32::from_rgb(66, 133, 244) } else { C_CARD });
            painter.circle_stroke(avatar, 24.0, Stroke::new(1.0, if linked { Color32::from_rgb(138, 180, 248) } else { C_BORDER }));
            painter.text(avatar + vec2(0.0, -1.0), Align2::CENTER_CENTER, "G", bold(22.0), if linked { Color32::WHITE } else { C_DIM });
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
                if linked { lang.account_linked() } else { lang.account_sign_in() },
                font(11.5),
                if linked { C_GREEN } else { C_DIM },
            );
            y += 66.0;
            let desc = if linked { lang.account_linked_desc() } else { lang.account_desc() };
            let galley = painter.layout(desc.to_owned(), font(12.5), C_DIM, inner_w);
            let desc_h = galley.size().y;
            painter.galley(origin + vec2(inner_x, y), galley, C_DIM);
            y += desc_h + 16.0;
            if linked {
                let open_rect = r(inner_x, y, inner_w, 40.0);
                let open_resp = ui.interact(open_rect, ui.scope_id().with("account-open"), Sense::click());
                painter.rect_filled(open_rect, CornerRadius::same(11), if open_resp.hovered() { C_HOVER } else { C_CARD });
                painter.rect_stroke(open_rect, CornerRadius::same(11), Stroke::new(1.0, C_BORDER), StrokeKind::Inside);
                painter.text(open_rect.center() + vec2(0.0, -0.5), Align2::CENTER_CENTER, lang.account_open(), semibold(12.5), C_TEXT);
                if open_resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                if open_resp.clicked() {
                    actions.push(UiAction::OpenAccountPage);
                }
                y += 50.0;
                let out_rect = r(inner_x, y, inner_w, 40.0);
                let out_resp = ui.interact(out_rect, ui.scope_id().with("account-signout"), Sense::click());
                painter.rect_filled(out_rect, CornerRadius::same(11), if out_resp.hovered() { Color32::from_rgba_unmultiplied(233, 101, 59, 40) } else { C_CARD });
                painter.rect_stroke(out_rect, CornerRadius::same(11), Stroke::new(1.0, if out_resp.hovered() { blend(C_CARD, C_RUST, 0.7) } else { C_BORDER_SOFT }), StrokeKind::Inside);
                painter.text(out_rect.center() + vec2(0.0, -0.5), Align2::CENTER_CENTER, lang.account_sign_out(), semibold(12.5), if out_resp.hovered() { Color32::from_rgb(255, 180, 164) } else { C_TEXT });
                if out_resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                if out_resp.clicked() {
                    actions.push(UiAction::GoogleLogout);
                }
                y += 54.0;
            } else {
                let in_rect = r(inner_x, y, inner_w, 42.0);
                let in_resp = ui.interact(in_rect, ui.scope_id().with("account-signin"), Sense::click());
                painter.rect_filled(in_rect, CornerRadius::same(11), if in_resp.hovered() { Color32::from_rgb(84, 148, 248) } else { Color32::from_rgb(66, 133, 244) });
                painter.text(in_rect.center() + vec2(0.0, -0.5), Align2::CENTER_CENTER, lang.account_sign_in(), semibold(13.0), Color32::WHITE);
                if in_resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                if in_resp.clicked() {
                    actions.push(UiAction::GoogleSignIn);
                }
                y += 56.0;
            }
            painter.line_segment(
                [origin + vec2(inner_x, y), origin + vec2(inner_x + inner_w, y)],
                Stroke::new(1.0, C_BORDER_SOFT),
            );
            y += 12.0;
            let note = painter.layout(lang.account_note().to_owned(), font(11.0), C_FAINT, inner_w);
            painter.galley(origin + vec2(inner_x, y), note, C_FAINT);
        }

        // ── Omnibox suggestions dropdown ─────────────────────────────────────
        {
            let suggestions = if self.editing {
                self.suggestion_list(browser)
            } else {
                Vec::new()
            };
            let panel_top = BASE_CHROME_HEIGHT
                + if self.engine_menu_open { ENGINE_ROW_HEIGHT } else { 0.0 }
                + SUGGESTION_GAP;
            let panel_x = 12.0;
            let panel_w = (w - 24.0).min(720.0);
            let panel_h = if suggestions.is_empty() {
                0.0
            } else {
                10.0 + suggestions.len() as f32 * SUGGESTION_ROW_H
            };
            let panel_rect = r(panel_x, panel_top, panel_w, panel_h);
            let pointer_pos = ctx.pointer_interact_pos();
            let clicked_outside = ctx.input(|i| i.pointer.any_click())
                && !pointer_pos.map_or(false, |pos| panel_rect.contains(pos));
            if self.editing
                && had_omni_focus
                && !text_resp.has_focus()
                && !want_focus
                && !clicked_bar
                && !clicked_text
                && !gained_focus
                && clicked_outside
            {
                // Focus left the address bar: close the suggestion list.
                self.suggest_dismissed = true;
                self.suggest_selected = None;
            }
            if let Some(index) = self.suggest_selected {
                if index >= suggestions.len() {
                    self.suggest_selected = None;
                }
            }
            let open = self.editing && !self.suggest_dismissed && !suggestions.is_empty();
            if open {
                painter.rect_filled(
                    panel_rect.translate(vec2(0.0, 3.0)).expand(1.0),
                    CornerRadius::same(13),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 90),
                );
                painter.rect_filled(panel_rect, CornerRadius::same(12), Color32::from_rgb(16, 21, 31));
                painter.rect_stroke(
                    panel_rect,
                    CornerRadius::same(12),
                    Stroke::new(1.0, C_BORDER),
                    StrokeKind::Inside,
                );
                for (index, item) in suggestions.iter().enumerate() {
                    let row = r(
                        panel_x + 4.0,
                        panel_top + 5.0 + index as f32 * SUGGESTION_ROW_H,
                        panel_w - 8.0,
                        SUGGESTION_ROW_H,
                    );
                    let resp = ui.interact(
                        row,
                        ui.scope_id().with(("suggestion", index)),
                        Sense::click(),
                    );
                    if resp.hovered() && self.suggest_selected != Some(index) {
                        self.suggest_selected = Some(index);
                        ctx.request_repaint();
                    }
                    let selected = self.suggest_selected == Some(index);
                    if selected {
                        painter.rect_filled(row, CornerRadius::same(8), C_HOVER);
                    }
                    let (icon, icon_color) = match item.kind {
                        SuggestionKind::History => (Icon::History, Color32::from_rgb(154, 166, 184)),
                        SuggestionKind::Bookmark => (Icon::Bookmark, Color32::from_rgb(127, 179, 255)),
                        SuggestionKind::Search => (Icon::SearchHistory, C_RUST_HOVER),
                        SuggestionKind::Google => (Icon::Search, Color32::from_rgb(138, 180, 248)),
                    };
                    draw_icon(
                        &painter,
                        pos2(row.min.x + 22.0, row.center().y),
                        16.0,
                        icon,
                        icon_color,
                        1.7,
                    );
                    let text_x = row.min.x + 42.0;
                    let max_text = (row.max.x - text_x - 12.0).max(20.0);
                    if item.kind == SuggestionKind::Google || item.subtitle.is_empty() {
                        painter.text(
                            pos2(text_x, row.center().y - 0.5),
                            Align2::LEFT_CENTER,
                            truncate_to_width(&painter, &item.title, font(13.5), max_text),
                            font(13.5),
                            C_TEXT,
                        );
                    } else {
                        painter.text(
                            pos2(text_x, row.center().y - 8.5),
                            Align2::LEFT_CENTER,
                            truncate_to_width(&painter, &item.title, semibold(13.0), max_text),
                            semibold(13.0),
                            if selected { C_TEXT } else { Color32::from_rgb(230, 236, 245) },
                        );
                        painter.text(
                            pos2(text_x, row.center().y + 9.0),
                            Align2::LEFT_CENTER,
                            truncate_to_width(&painter, &item.subtitle, font(11.5), max_text),
                            font(11.5),
                            C_FAINT,
                        );
                    }
                    if resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        self.suggest_selected = None;
                        self.suggest_dismissed = false;
                        self.suggest_pending = None;
                        self.editing = false;
                        ctx.memory_mut(|m| m.surrender_focus(omni_id));
                        actions.push(UiAction::Navigate(item.target.clone()));
                    }
                }
            }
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
    Home,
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
    Bookmark,
    SearchHistory,
    Pin,
    Trash,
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
        Icon::Home => {
            painter.add(Shape::line(
                vec![pt(-0.82, -0.02), pt(0.0, -0.78), pt(0.82, -0.02)],
                stroke,
            ));
            painter.add(Shape::line(
                vec![
                    pt(-0.58, -0.08),
                    pt(-0.58, 0.72),
                    pt(0.58, 0.72),
                    pt(0.58, -0.08),
                ],
                stroke,
            ));
            painter.add(Shape::line(
                vec![pt(-0.17, 0.72), pt(-0.17, 0.24), pt(0.17, 0.24), pt(0.17, 0.72)],
                stroke,
            ));
        }
        Icon::Plus => {
            painter.line_segment([pt(-0.68, 0.0), pt(0.68, 0.0)], stroke);
            painter.line_segment([pt(0.0, -0.68), pt(0.0, 0.68)], stroke);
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
        Icon::Bookmark => {
            painter.add(Shape::closed_line(
                vec![
                    pt(-0.58, -0.76),
                    pt(0.58, -0.76),
                    pt(0.58, 0.78),
                    pt(0.0, 0.38),
                    pt(-0.58, 0.78),
                ],
                stroke,
            ));
        }
        Icon::SearchHistory => {
            painter.circle_stroke(pt(-0.12, -0.12), 0.56 * s, stroke);
            painter.line_segment([pt(0.30, 0.30), pt(0.80, 0.80)], stroke);
            painter.add(Shape::line(
                vec![pt(-0.12, -0.40), pt(-0.12, -0.12), pt(0.14, 0.04)],
                stroke,
            ));
        }
        Icon::Pin => {
            painter.add(Shape::closed_line(
                vec![
                    pt(-0.36, -0.68),
                    pt(0.36, -0.68),
                    pt(0.22, -0.22),
                    pt(0.22, 0.02),
                    pt(0.46, 0.02),
                    pt(0.46, 0.20),
                    pt(-0.46, 0.20),
                    pt(-0.46, 0.02),
                    pt(-0.22, 0.02),
                    pt(-0.22, -0.22),
                ],
                stroke,
            ));
            painter.line_segment([pt(0.0, 0.20), pt(0.0, 0.80)], stroke);
        }
        Icon::Trash => {
            painter.line_segment([pt(-0.62, -0.48), pt(0.62, -0.48)], stroke);
            painter.add(Shape::line(
                vec![pt(-0.22, -0.48), pt(-0.22, -0.72), pt(0.22, -0.72), pt(0.22, -0.48)],
                stroke,
            ));
            painter.add(Shape::line(
                vec![pt(-0.48, -0.48), pt(-0.38, 0.72), pt(0.38, 0.72), pt(0.48, -0.48)],
                stroke,
            ));
            painter.line_segment([pt(-0.16, -0.20), pt(-0.12, 0.46)], stroke);
            painter.line_segment([pt(0.16, -0.20), pt(0.12, 0.46)], stroke);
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
