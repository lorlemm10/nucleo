use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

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
    FocusContent,
    FocusOmnibox,
}

// ── UI state ─────────────────────────────────────────────────────────────────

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
        }
    }

    pub fn chrome_height(&self) -> f32 {
        BASE_CHROME_HEIGHT
            + if self.engine_menu_open {
                ENGINE_ROW_HEIGHT
            } else {
                0.0
            }
    }

    /// Close the inline engine picker and the side menu.
    pub fn close_overlays(&mut self) {
        self.engine_menu_open = false;
        self.menu_open = false;
        self.extensions_open = false;
        self.account_open = false;
    }

    /// Width of the right-hand panel when one is open; the WebView is narrowed
    /// so the egui-drawn panel stays visible next to the page.
    pub fn side_panel_width(&self) -> f32 {
        if self.menu_open || self.extensions_open || self.account_open {
            MENU_PANEL_WIDTH
        } else {
            0.0
        }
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
        if escape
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
        } else if clicked_bar && !clicked_text {
            // Clicked the icon/padding of the bar while already editing.
            self.editing = true;
            want_focus = true;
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
            actions.push(UiAction::Navigate(self.omnibox.clone()));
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

        // ── Extensions panel ─────────────────────────────────────────────────
        if self.extensions_open {
            let panel_x = w - MENU_PANEL_WIDTH;
            let top = BASE_CHROME_HEIGHT;
            painter.rect_filled(r(panel_x, top, MENU_PANEL_WIDTH, (h - top).max(0.0)), 0.0, C_PANEL);
            painter.line_segment(
                [origin + vec2(panel_x + 0.5, top), origin + vec2(panel_x + 0.5, h)],
                Stroke::new(1.0, C_BORDER),
            );
            let pad = 12.0;
            let inner_x = panel_x + pad;
            let inner_w = MENU_PANEL_WIDTH - pad * 2.0;
            let mut y = top + 14.0;
            painter.text(
                origin + vec2(inner_x, y + 8.0),
                Align2::LEFT_CENTER,
                lang.extensions_panel_title(),
                semibold(15.0),
                C_TEXT,
            );
            y += 30.0;
            if let Some((is_error, message)) = browser.extension_notice() {
                let color = if is_error { Color32::from_rgb(255, 180, 164) } else { Color32::from_rgb(167, 243, 208) };
                let galley = painter.layout(message.to_owned(), font(11.5), color, inner_w);
                let height = galley.size().y + 14.0;
                let notice_rect = r(inner_x, y, inner_w, height);
                painter.rect_filled(
                    notice_rect,
                    CornerRadius::same(9),
                    if is_error { Color32::from_rgba_unmultiplied(233, 101, 59, 26) } else { Color32::from_rgba_unmultiplied(62, 207, 142, 22) },
                );
                painter.galley(origin + vec2(inner_x + 8.0, y + 7.0), galley, color);
                y += height + 10.0;
            }
            if let Some(store) = browser.store_candidate() {
                let card = r(inner_x, y, inner_w, 106.0);
                painter.rect_filled(card, CornerRadius::same(12), C_CARD);
                painter.rect_stroke(card, CornerRadius::same(12), Stroke::new(1.0, blend(C_CARD, C_RUST, 0.55)), StrokeKind::Inside);
                let store_title = match store.store {
                    Store::Chrome => "Chrome Web Store",
                    Store::Edge => "Edge Add-ons",
                };
                painter.text(
                    pos2(card.min.x + 12.0, card.min.y + 18.0),
                    Align2::LEFT_CENTER,
                    store_title,
                    semibold(12.5),
                    C_TEXT,
                );
                painter.text(
                    pos2(card.min.x + 12.0, card.min.y + 35.0),
                    Align2::LEFT_CENTER,
                    truncate_to_width(&painter, &store.id, font(10.5), inner_w - 24.0),
                    font(10.5),
                    C_FAINT,
                );
                let desc_galley = painter.layout(lang.extensions_store_desc().to_owned(), font(10.5), C_DIM, inner_w - 24.0);
                painter.galley(pos2(card.min.x + 12.0, card.min.y + 43.0), desc_galley, C_DIM);
                let button = r(card.min.x + 12.0, card.max.y - 34.0, inner_w - 24.0, 24.0);
                let resp = ui.interact(button, ui.scope_id().with(("store-install", store.id.as_str())), Sense::click());
                let hovered = resp.hovered();
                painter.rect_filled(button, CornerRadius::same(8), if hovered { C_RUST_HOVER } else { C_RUST });
                painter.text(
                    button.center() + vec2(0.0, -0.5),
                    Align2::CENTER_CENTER,
                    lang.extensions_install_store(store_title),
                    semibold(11.5),
                    Color32::WHITE,
                );
                if hovered {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    actions.push(UiAction::InstallStore {
                        store: store.store,
                        id: store.id.clone(),
                    });
                }
                y += 116.0;
            }
            let extensions_list = browser.extensions_snapshot();
            if extensions_list.is_empty() {
                let galley = painter.layout(lang.extensions_panel_empty().to_owned(), font(12.5), C_DIM, inner_w);
                painter.galley(origin + vec2(inner_x, y + 4.0), galley, C_DIM);
            } else {
                let row_height = 86.0;
                let room = ((h - y - 8.0) / row_height).floor().max(1.0) as usize;
                let visible = extensions_list.len().min(room);
                for extension in extensions_list.iter().take(visible) {
                    let row = r(inner_x, y, inner_w, 80.0);
                    painter.rect_filled(row, CornerRadius::same(12), C_CARD);
                    painter.rect_stroke(row, CornerRadius::same(12), Stroke::new(1.0, C_BORDER_SOFT), StrokeKind::Inside);
                    let icon_center = pos2(row.min.x + 24.0, row.min.y + 24.0);
                    let tile_color = if extension.enabled { blend(C_CARD, C_RUST, 0.65) } else { C_HOVER };
                    painter.circle_filled(icon_center, 14.0, tile_color);
                    let initial = extension
                        .name
                        .chars()
                        .find(|ch| ch.is_alphanumeric())
                        .map(|ch| ch.to_ascii_uppercase().to_string())
                        .unwrap_or_else(|| "E".to_string());
                    painter.text(icon_center + vec2(0.0, -0.5), Align2::CENTER_CENTER, initial, bold(12.0), Color32::WHITE);
                    painter.text(
                        pos2(row.min.x + 46.0, row.min.y + 17.0),
                        Align2::LEFT_CENTER,
                        truncate_to_width(&painter, &extension.name, semibold(12.5), inner_w - 58.0),
                        semibold(12.5),
                        C_TEXT,
                    );
                    let meta = if extension.version.trim().is_empty() {
                        if extension.enabled { lang.extensions_enabled().to_string() } else { lang.extensions_disabled().to_string() }
                    } else {
                        format!(
                            "v{} · {}",
                            extension.version,
                            if extension.enabled { lang.extensions_enabled() } else { lang.extensions_disabled() }
                        )
                    };
                    painter.text(
                        pos2(row.min.x + 46.0, row.min.y + 33.0),
                        Align2::LEFT_CENTER,
                        truncate_to_width(&painter, &meta, font(10.5), inner_w - 58.0),
                        font(10.5),
                        C_FAINT,
                    );
                    // Buttons: pin, configure, uninstall.
                    let button_y = row.min.y + 48.0;
                    let pin_label = if extension.pinned { lang.extensions_unpin() } else { lang.extensions_pin() };
                    let pin_rect = r(row.min.x + 10.0, button_y, 58.0, 24.0);
                    let pin_resp = ui.interact(pin_rect, ui.scope_id().with(("ext-pin", extension.id.as_str())), Sense::click());
                    let pin_active = extension.pinned;
                    painter.rect_filled(
                        pin_rect,
                        CornerRadius::same(7),
                        if pin_active { blend(C_CARD, C_RUST, 0.35) } else if pin_resp.hovered() { C_HOVER } else { C_FIELD },
                    );
                    painter.text(pin_rect.center() + vec2(0.0, -0.5), Align2::CENTER_CENTER, pin_label, semibold(10.5), if pin_active || pin_resp.hovered() { C_TEXT } else { C_DIM });
                    if pin_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if pin_resp.clicked() {
                        actions.push(UiAction::PinExtension { id: extension.id.clone(), pinned: !pin_active });
                    }
                    let configure_rect = r(row.min.x + 73.0, button_y, 92.0, 24.0);
                    let has_config = extension.configure_path().is_some();
                    let configure_resp = ui.interact(
                        configure_rect,
                        ui.scope_id().with(("ext-config", extension.id.as_str())),
                        if has_config { Sense::click() } else { Sense::hover() },
                    );
                    if has_config {
                        painter.rect_filled(configure_rect, CornerRadius::same(7), if configure_resp.hovered() { C_HOVER } else { C_FIELD });
                    }
                    painter.text(
                        configure_rect.center() + vec2(0.0, -0.5),
                        Align2::CENTER_CENTER,
                        lang.extensions_configure(),
                        semibold(10.5),
                        if !has_config { Color32::from_rgba_unmultiplied(104, 118, 138, 110) } else if configure_resp.hovered() { C_TEXT } else { C_DIM },
                    );
                    if has_config && configure_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if has_config && configure_resp.clicked() {
                        actions.push(UiAction::OpenExtension { id: extension.id.clone(), popup_only: false });
                    }
                    let remove_rect = r(row.min.x + 170.0, button_y, 90.0, 24.0);
                    let remove_resp = ui.interact(remove_rect, ui.scope_id().with(("ext-remove-panel", extension.id.as_str())), Sense::click());
                    painter.rect_filled(
                        remove_rect,
                        CornerRadius::same(7),
                        if remove_resp.hovered() { Color32::from_rgba_unmultiplied(233, 101, 59, 46) } else { C_FIELD },
                    );
                    painter.text(
                        remove_rect.center() + vec2(0.0, -0.5),
                        Align2::CENTER_CENTER,
                        lang.extensions_uninstall(),
                        semibold(10.5),
                        if remove_resp.hovered() { Color32::from_rgb(255, 180, 164) } else { C_DIM },
                    );
                    if remove_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if remove_resp.clicked() {
                        actions.push(UiAction::RemoveExtension { id: extension.id.clone() });
                    }
                    y += row_height;
                }
                if visible < extensions_list.len() {
                    painter.text(
                        origin + vec2(inner_x, y + 6.0),
                        Align2::LEFT_CENTER,
                        format!("+{} · {}", extensions_list.len() - visible, lang.settings()),
                        font(11.0),
                        C_FAINT,
                    );
                }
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
