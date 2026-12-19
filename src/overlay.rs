//! Floating in-browser menus drawn in their own transparent WebView2 layer.
//!
//! The address-bar suggestions and the extensions popup used to be drawn by
//! egui below the toolbar, which pushed the page down and left a black strip
//! over the window. They now live in a small overlay WebView placed on top of
//! the page, so the page keeps its full size and the card floats above it.

use crate::pages::json_string;

/// Width of the extensions popup card.
pub const EXTENSIONS_WIDTH: f32 = 376.0;

/// Shape of the menu currently shown in the overlay layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayKind {
    Suggestions,
    Extensions,
}

/// Everything the overlay needs to render one frame. `payload` is a JSON
/// object consumed by `window.__nucleoRender` in [`MENU_HTML`].
#[derive(Clone, Debug)]
pub struct MenuOverlaySpec {
    pub kind: OverlayKind,
    pub payload: String,
    /// Height used until the page reports the real one.
    pub estimate_height: f32,
}

#[derive(Clone, Debug)]
pub struct OverlaySuggestion {
    /// `history`, `bookmark`, `search` or `google`.
    pub kind: &'static str,
    pub title: String,
    pub subtitle: String,
}

#[derive(Clone, Debug)]
pub struct OverlayStrings {
    pub title: String,
    pub empty: String,
    pub manage: String,
    pub more: Option<String>,
    pub pin: String,
    pub unpin: String,
    pub configure: String,
    pub uninstall: String,
    pub install: String,
    pub installed: String,
    pub installing: String,
    pub confirm_title_template: String,
    pub confirm_text: String,
    pub confirm_yes: String,
    pub confirm_no: String,
    pub close: String,
}

#[derive(Clone, Debug)]
pub struct OverlayStore {
    pub title: String,
    pub id: String,
    pub installed: bool,
    pub installing: bool,
}

#[derive(Clone, Debug)]
pub struct OverlayExtension {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub pinned: bool,
    pub has_popup: bool,
    pub has_options: bool,
}

fn quoted_list(items: impl IntoIterator<Item = String>) -> String {
    let mut out = String::from("[");
    for (index, item) in items.into_iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&item);
    }
    out.push(']');
    out
}

/// JSON payload for the address-bar suggestions list.
pub fn suggestions_payload(items: &[OverlaySuggestion], selected: Option<usize>) -> String {
    let rows = quoted_list(items.iter().map(|item| {
        format!(
            "{{\"kind\":{},\"title\":{},\"subtitle\":{}}}",
            json_string(item.kind),
            json_string(&item.title),
            json_string(&item.subtitle)
        )
    }));
    let selected = match selected {
        Some(index) => index.to_string(),
        None => "null".to_string(),
    };
    format!("{{\"kind\":\"suggestions\",\"selected\":{selected},\"items\":{rows}}}")
}

/// JSON payload for the extensions popup (list, uninstall confirmation and
/// store install card states).
pub fn extensions_payload(
    strings: &OverlayStrings,
    notice: Option<(&str, bool)>,
    store: Option<&OverlayStore>,
    extensions: &[OverlayExtension],
    confirm: Option<(&str, &str)>,
) -> String {
    let notice = match notice {
        Some((text, error)) => format!(
            "{{\"text\":{},\"error\":{}}}",
            json_string(text),
            if error { "true" } else { "false" }
        ),
        None => "null".to_string(),
    };
    let store = match store {
        Some(store) => format!(
            "{{\"title\":{},\"id\":{},\"installed\":{},\"installing\":{}}}",
            json_string(&store.title),
            json_string(&store.id),
            if store.installed { "true" } else { "false" },
            if store.installing { "true" } else { "false" }
        ),
        None => "null".to_string(),
    };
    let list = quoted_list(extensions.iter().map(|extension| {
        format!(
            "{{\"id\":{},\"name\":{},\"enabled\":{},\"pinned\":{},\"hasPopup\":{},\"hasOptions\":{}}}",
            json_string(&extension.id),
            json_string(&extension.name),
            if extension.enabled { "true" } else { "false" },
            if extension.pinned { "true" } else { "false" },
            if extension.has_popup { "true" } else { "false" },
            if extension.has_options { "true" } else { "false" }
        )
    }));
    let confirm = match confirm {
        Some((id, name)) => format!(
            "{{\"id\":{},\"name\":{}}}",
            json_string(id),
            json_string(name)
        ),
        None => "null".to_string(),
    };
    let more = match &strings.more {
        Some(text) => json_string(text),
        None => "null".to_string(),
    };
    format!(
        "{{\"kind\":\"extensions\",\"strings\":{{\"title\":{},\"empty\":{},\"manage\":{},\"more\":{},\"pin\":{},\"unpin\":{},\"configure\":{},\"uninstall\":{},\"install\":{},\"installed\":{},\"installing\":{},\"confirmTitle\":{},\"confirmText\":{},\"confirmYes\":{},\"confirmNo\":{},\"close\":{}}},\"notice\":{},\"store\":{},\"extensions\":{},\"confirm\":{}}}",
        json_string(&strings.title),
        json_string(&strings.empty),
        json_string(&strings.manage),
        more,
        json_string(&strings.pin),
        json_string(&strings.unpin),
        json_string(&strings.configure),
        json_string(&strings.uninstall),
        json_string(&strings.install),
        json_string(&strings.installed),
        json_string(&strings.installing),
        json_string(&strings.confirm_title_template),
        json_string(&strings.confirm_text),
        json_string(&strings.confirm_yes),
        json_string(&strings.confirm_no),
        json_string(&strings.close),
        notice,
        store,
        list,
        confirm
    )
}

/// Script sent to the overlay WebView to draw a new state.
pub fn render_script(payload: &str) -> String {
    format!("window.__nucleoRender && window.__nucleoRender({payload});")
}

/// HTML shell loaded once into the overlay WebView. It has no page scripts
/// and no external resources; all page data is inserted with `textContent`.
pub const MENU_HTML: &str = r##"<!doctype html>
<html><head><meta charset="utf-8"><style>
  * { box-sizing: border-box; }
  html, body {
    margin: 0; padding: 0; background: transparent; overflow: hidden;
    font-family: "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif;
    color: #E8EAED; -webkit-font-smoothing: antialiased;
    user-select: none; cursor: default;
  }
  #root { width: 100%; padding: 0 0 6px; }
  .card {
    width: 100%; background: #292A2D; border: 1px solid #3C4043;
    border-radius: 14px; padding: 6px; overflow: hidden;
    box-shadow: 0 14px 34px rgba(0, 0, 0, .55), 0 1px 3px rgba(0, 0, 0, .35);
  }
  .card.ext { padding: 10px 12px 10px; }
  .row {
    display: flex; align-items: center; gap: 12px; height: 46px;
    padding: 0 12px; border-radius: 10px; cursor: pointer;
  }
  .row:hover { background: #35363A; }
  .row.sel { background: #3C4043; }
  .row .ico { flex: 0 0 18px; width: 18px; height: 18px; display: grid; place-items: center; }
  .row .ico svg { width: 17px; height: 17px; }
  .row .txt { min-width: 0; flex: 1 1 auto; }
  .row .t {
    font-size: 13px; font-weight: 600; color: #E8EAED;
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .row .s {
    margin-top: 1px; font-size: 11.5px; color: #9AA0A6;
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .row.one .t { font-size: 13.5px; font-weight: 400; }

  .head { display: flex; align-items: center; height: 32px; margin-bottom: 2px; }
  .head .title { flex: 1; font-size: 15px; font-weight: 600; color: #E8EAED; }
  .iconbtn {
    width: 26px; height: 26px; border: 0; border-radius: 8px; padding: 0;
    background: transparent; color: #9AA0A6; display: grid; place-items: center;
    cursor: pointer; flex: 0 0 auto;
  }
  .iconbtn svg { width: 15px; height: 15px; }
  .iconbtn:hover { background: #35363A; color: #E8EAED; }
  .iconbtn.active { background: rgba(138, 180, 248, .16); color: #8AB4F8; }
  .iconbtn.danger:hover { background: rgba(242, 139, 130, .14); color: #F28B82; }
  .iconbtn:disabled { opacity: .35; cursor: default; background: transparent; }
  .xbtn { margin-left: auto; }

  .notice {
    margin: 4px 0 8px; padding: 8px 10px; border-radius: 9px; font-size: 11.5px;
    line-height: 1.4; word-break: break-word;
    background: rgba(129, 201, 149, .14); color: #81C995; border: 1px solid rgba(129, 201, 149, .30);
  }
  .notice.error { background: rgba(242, 139, 130, .14); color: #F28B82; border-color: rgba(242, 139, 130, .35); }

  .store {
    display: flex; align-items: center; gap: 10px; height: 54px; padding: 0 10px;
    border-radius: 12px; background: #202124; border: 1px solid rgba(138, 180, 248, .28);
    margin-bottom: 8px;
  }
  .store .ic {
    flex: 0 0 28px; width: 28px; height: 28px; border-radius: 50%;
    display: grid; place-items: center;
    background: rgba(138, 180, 248, .14); color: #8AB4F8;
  }
  .store .ic svg { width: 15px; height: 15px; }
  .store .meta { flex: 1 1 auto; min-width: 0; }
  .store .name {
    font-size: 12.5px; font-weight: 600; color: #E8EAED;
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .store .id {
    margin-top: 1px; font-size: 10.5px; color: #9AA0A6;
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .pillbtn {
    height: 28px; padding: 0 12px; border: 0; border-radius: 9px;
    background: #8AB4F8; color: #202124; font: inherit; font-size: 11.5px;
    font-weight: 600; cursor: pointer; flex: 0 0 auto;
  }
  .pillbtn:hover { background: #A8C7FA; }
  .pillbtn:disabled { opacity: .6; cursor: default; }
  .installed {
    height: 28px; padding: 0 10px; border-radius: 9px; display: inline-flex;
    align-items: center; font-size: 11.5px; font-weight: 600; flex: 0 0 auto;
    background: rgba(129, 201, 149, .14); color: #81C995;
    border: 1px solid rgba(129, 201, 149, .30);
  }

  .extrow {
    display: flex; align-items: center; gap: 9px; height: 40px; padding: 0 6px 0 8px;
    margin-bottom: 4px; border-radius: 10px; background: #35363A; cursor: pointer;
    border: 1px solid #3C4043;
  }
  .extrow:hover { background: #3C4043; }
  .extrow.off .name { color: #9AA0A6; }
  .extrow .avatar {
    flex: 0 0 24px; width: 24px; height: 24px; border-radius: 50%;
    display: grid; place-items: center; font-size: 11.5px; font-weight: 700;
    color: #202124; background: #8AB4F8;
  }
  .extrow.off .avatar { background: #5F6368; color: #9AA0A6; }
  .extrow .name {
    flex: 1 1 auto; min-width: 0; font-size: 12.5px; font-weight: 600; color: #E8EAED;
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .extrow .acts { display: flex; align-items: center; gap: 2px; flex: 0 0 auto; }

  .empty { height: 44px; display: flex; align-items: center; padding: 0 2px; font-size: 12px; color: #9AA0A6; }
  .more { margin: 2px 0 2px 4px; font-size: 11px; color: #80868B; }
  .divider { height: 1px; margin: 8px 0 6px; background: #3C4043; }
  .manage {
    display: flex; align-items: center; gap: 8px; width: 100%; height: 38px;
    padding: 0 8px; border: 0; border-radius: 10px; background: transparent;
    color: #BDC1C6; font: inherit; font-size: 13px; cursor: pointer; text-align: left;
  }
  .manage:hover { background: #35363A; color: #E8EAED; }
  .manage svg { width: 16px; height: 16px; color: #9AA0A6; flex: 0 0 auto; }
  .manage:hover svg { color: #8AB4F8; }

  .confirm { padding: 2px 4px 4px; }
  .confirm .ctitle { font-size: 14.5px; font-weight: 600; color: #E8EAED; line-height: 1.35; }
  .confirm .ctext { margin-top: 7px; font-size: 12.5px; line-height: 1.5; color: #9AA0A6; }
  .confirm .cactions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 14px; }
  .cbtn {
    height: 32px; padding: 0 13px; border-radius: 9px; font: inherit;
    font-size: 12.5px; font-weight: 600; cursor: pointer;
    border: 1px solid #3C4043; background: #292A2D; color: #BDC1C6;
  }
  .cbtn:hover { background: #35363A; border-color: #5F6368; color: #E8EAED; }
  .cbtn.danger { border-color: rgba(242, 139, 130, .40); background: rgba(242, 139, 130, .12); color: #F28B82; }
  .cbtn.danger:hover { background: rgba(242, 139, 130, .20); color: #F28B82; }
</style></head>
<body><div id="root"></div><script>
(function () {
  'use strict';
  var root = document.getElementById('root');
  var lastHover = -1;
  function ipc(message) { try { window.ipc.postMessage(message); } catch (_) {} }
  var ICONS = {
    history: '<svg viewBox="0 0 24 24" fill="none" stroke="#9AA0A6" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3.2 2"/></svg>',
    bookmark: '<svg viewBox="0 0 24 24" fill="none" stroke="#8AB4F8" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M6.5 3.5h11a1 1 0 0 1 1 1v16l-6.5-4.2L5.5 20.5v-16a1 1 0 0 1 1-1Z"/></svg>',
    search: '<svg viewBox="0 0 24 24" fill="none" stroke="#F28B82" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 12a8.5 8.5 0 1 0 2.6-6.1"/><path d="M3.5 4.5v4h4"/><path d="M12 8v4.2l2.8 1.7"/></svg>',
    google: '<svg viewBox="0 0 24 24" fill="none" stroke="#8AB4F8" stroke-width="1.9" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.6-3.6"/></svg>',
    puzzle: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M9.5 4.5a2 2 0 0 1 4 0v1h3a1.5 1.5 0 0 1 1.5 1.5v3h1a2 2 0 0 1 0 4h-1v3a1.5 1.5 0 0 1-1.5 1.5h-3.2v-1a2 2 0 0 0-4 0v1H6A1.5 1.5 0 0 1 4.5 17v-3h1a2 2 0 0 0 0-4h-1V7A1.5 1.5 0 0 1 6 5.5h3.5v-1Z"/></svg>',
    pin: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M9 4.5h6l-.8 5 2.8 2.8v1.7h-10v-1.7L9.8 9.5 9 4.5Z"/><path d="M12 14v5.5"/></svg>',
    gear: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3.1"/><path d="M19.4 15a1.7 1.7 0 0 0 .34 1.87l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.7 1.7 0 0 0-1.87-.34 1.7 1.7 0 0 0-1.03 1.56V21a2 2 0 1 1-4 0v-.09A1.7 1.7 0 0 0 8.9 19.3a1.7 1.7 0 0 0-1.87.34l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.7 1.7 0 0 0 4.7 15a1.7 1.7 0 0 0-1.56-1.03H3a2 2 0 1 1 0-4h.09A1.7 1.7 0 0 0 4.7 8.9a1.7 1.7 0 0 0-.34-1.87l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.7 1.7 0 0 0 9 4.7h.01A1.7 1.7 0 0 0 10.04 3.14V3a2 2 0 1 1 4 0v.09a1.7 1.7 0 0 0 1.03 1.56 1.7 1.7 0 0 0 1.87-.34l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.7 1.7 0 0 0-.34 1.87v.01c.25.6.82 1.01 1.47 1.02H21a2 2 0 1 1 0 4h-.09a1.7 1.7 0 0 0-1.51 1.03Z"/></svg>',
    trash: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 7h15"/><path d="M9.5 7V4.8h5V7"/><path d="M6.5 7l.8 12.2h9.4L17.5 7"/><path d="M10 11v4.5M14 11v4.5"/></svg>',
    close: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6 6 18"/></svg>'
  };
  function el(tag, cls, text) {
    var node = document.createElement(tag);
    if (cls) node.className = cls;
    if (text !== undefined) node.textContent = text;
    return node;
  }
  function icon(name, cls) {
    var span = document.createElement('span');
    if (cls) span.className = cls;
    span.innerHTML = ICONS[name] || '';
    return span;
  }
  function iconButton(iconName, title, extraClass, disabled) {
    var button = document.createElement('button');
    button.type = 'button';
    button.className = 'iconbtn' + (extraClass ? ' ' + extraClass : '');
    button.title = title;
    button.setAttribute('aria-label', title);
    button.innerHTML = ICONS[iconName] || '';
    if (disabled) button.disabled = true;
    return button;
  }
  var lastHeight = -1;
  function reportHeight() {
    var h = Math.ceil(root.getBoundingClientRect().height);
    if (h > 0 && h !== lastHeight) {
      lastHeight = h;
      ipc('overlay:height:' + h);
    }
  }
  var pendingHeight = false;
  function scheduleHeight() {
    if (pendingHeight) return;
    pendingHeight = true;
    requestAnimationFrame(function () {
      pendingHeight = false;
      reportHeight();
      setTimeout(reportHeight, 60);
    });
  }
  function renderSuggestions(data) {
    var card = el('div', 'card');
    (data.items || []).forEach(function (item, index) {
      var row = el('div', 'row' + (item.subtitle ? '' : ' one') + (data.selected === index ? ' sel' : ''));
      row.dataset.index = String(index);
      row.appendChild(icon(item.kind === 'bookmark' ? 'bookmark' : item.kind === 'google' ? 'google' : item.kind === 'search' ? 'search' : 'history', 'ico'));
      var txt = el('div', 'txt');
      txt.appendChild(el('div', 't', item.title || ''));
      if (item.subtitle) txt.appendChild(el('div', 's', item.subtitle));
      row.appendChild(txt);
      row.addEventListener('mouseenter', function () {
        if (lastHover !== index) {
          lastHover = index;
          ipc('overlay:hover:' + index);
        }
      });
      row.addEventListener('click', function () { ipc('overlay:pick:' + index); });
      card.appendChild(row);
    });
    root.replaceChildren(card);
  }
  function renderExtensions(data) {
    var T = data.strings || {};
    var card = el('div', 'card ext');
    var head = el('div', 'head');
    head.appendChild(el('div', 'title', T.title || ''));
    var close = iconButton('close', T.close || 'Close', 'xbtn');
    close.dataset.act = 'close';
    head.appendChild(close);
    card.appendChild(head);

    if (data.notice) {
      card.appendChild(el('div', 'notice' + (data.notice.error ? ' error' : ''), data.notice.text || ''));
    }

    if (data.confirm) {
      var confirm = el('div', 'confirm');
      confirm.appendChild(el('div', 'ctitle', String(T.confirmTitle || '').replace('{name}', data.confirm.name || '')));
      confirm.appendChild(el('div', 'ctext', T.confirmText || ''));
      var actions = el('div', 'cactions');
      var cancel = el('button', 'cbtn', T.confirmNo || '');
      cancel.type = 'button';
      cancel.dataset.act = 'cancel-remove';
      actions.appendChild(cancel);
      var yes = el('button', 'cbtn danger', T.confirmYes || '');
      yes.type = 'button';
      yes.dataset.act = 'confirm-remove';
      yes.dataset.id = data.confirm.id;
      actions.appendChild(yes);
      confirm.appendChild(actions);
      card.appendChild(confirm);
      root.replaceChildren(card);
      return;
    }

    if (data.store) {
      var store = el('div', 'store');
      store.appendChild(icon('puzzle', 'ic'));
      var meta = el('div', 'meta');
      meta.appendChild(el('div', 'name', data.store.title || ''));
      meta.appendChild(el('div', 'id', data.store.id || ''));
      store.appendChild(meta);
      if (data.store.installed) {
        store.appendChild(el('span', 'installed', T.installed || ''));
      } else {
        var install = el('button', 'pillbtn', data.store.installing ? T.installing : T.install);
        install.type = 'button';
        install.disabled = !!data.store.installing;
        install.dataset.act = 'install';
        install.dataset.id = data.store.id;
        store.appendChild(install);
      }
      card.appendChild(store);
    }

    var list = data.extensions || [];
    if (!list.length) {
      card.appendChild(el('div', 'empty', T.empty || ''));
    } else {
      list.forEach(function (extension) {
        var row = el('div', 'extrow' + (extension.enabled ? '' : ' off'));
        row.dataset.open = extension.id;
        var avatar = el('span', 'avatar');
        var match = String(extension.name || '').match(/[A-Za-z0-9]/);
        avatar.textContent = match ? match[0].toUpperCase() : 'E';
        row.appendChild(avatar);
        row.appendChild(el('span', 'name', extension.name || ''));
        var acts = el('div', 'acts');
        var pin = iconButton('pin', extension.pinned ? T.unpin : T.pin, extension.pinned ? 'active' : '');
        pin.dataset.act = 'pin';
        pin.dataset.id = extension.id;
        pin.dataset.pinned = extension.pinned ? '0' : '1';
        acts.appendChild(pin);
        var config = iconButton('gear', T.configure, '', !(extension.hasOptions || extension.hasPopup));
        config.dataset.act = 'config';
        config.dataset.id = extension.id;
        acts.appendChild(config);
        var remove = iconButton('trash', T.uninstall, 'danger');
        remove.dataset.act = 'remove';
        remove.dataset.id = extension.id;
        remove.dataset.name = extension.name || '';
        acts.appendChild(remove);
        row.appendChild(acts);
        card.appendChild(row);
      });
      if (T.more) card.appendChild(el('div', 'more', T.more));
    }
    card.appendChild(el('div', 'divider'));
    var manage = el('button', 'manage');
    manage.type = 'button';
    manage.dataset.act = 'manage';
    manage.appendChild(icon('gear'));
    manage.appendChild(el('span', '', T.manage || ''));
    card.appendChild(manage);
    root.replaceChildren(card);
  }
  window.__nucleoRender = function (data) {
    lastHover = -1;
    try {
      if (!data) { root.replaceChildren(); scheduleHeight(); return; }
      if (data.kind === 'suggestions') renderSuggestions(data);
      else renderExtensions(data);
    } catch (_) {}
    scheduleHeight();
  };
  root.addEventListener('click', function (event) {
    var target = event.target;
    while (target && target !== root && !(target.dataset && (target.dataset.act || target.dataset.open))) {
      target = target.parentElement;
    }
    if (!target || target === root) return;
    var act = target.dataset ? target.dataset.act : '';
    var id = target.dataset ? (target.dataset.id || target.dataset.open || '') : '';
    if (act) event.stopPropagation();
    if (act === 'close') ipc('overlay:ext-close');
    else if (act === 'install') ipc('overlay:ext-install:' + id);
    else if (act === 'pin') ipc('overlay:ext-pin:' + id + ':' + target.dataset.pinned);
    else if (act === 'config') ipc('overlay:ext-config:' + id);
    else if (act === 'remove') ipc('overlay:ext-remove:' + id);
    else if (act === 'cancel-remove') ipc('overlay:ext-remove-cancel');
    else if (act === 'confirm-remove') ipc('overlay:ext-remove-confirm:' + id);
    else if (act === 'manage') ipc('overlay:ext-manage');
    else if (target.dataset && target.dataset.open) ipc('overlay:ext-open:' + target.dataset.open);
  });
  window.addEventListener('keydown', function (event) {
    if (event.key === 'Escape') {
      event.preventDefault();
      ipc('overlay:escape');
    }
  }, true);
  try {
    new ResizeObserver(scheduleHeight).observe(root);
  } catch (_) {}
  ipc('overlay:ready');
})();
</script></body></html>"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions_payload_marks_selection_and_escapes_text() {
        let items = vec![
            OverlaySuggestion {
                kind: "history",
                title: "A \"quoted\" <b>title</b>".into(),
                subtitle: "https://example.com/?a=1&b=2".into(),
            },
            OverlaySuggestion {
                kind: "google",
                title: "plain query".into(),
                subtitle: String::new(),
            },
        ];
        let payload = suggestions_payload(&items, Some(1));
        let parsed = crate::json::parse(&payload).expect("suggestions payload is valid JSON");
        assert_eq!(parsed.get("kind").and_then(|value| value.as_str()), Some("suggestions"));
        assert_eq!(parsed.get("selected").and_then(|value| value.as_i64()), Some(1));
        let parsed_items = parsed
            .get("items")
            .and_then(|value| value.as_array())
            .expect("items array");
        assert_eq!(parsed_items.len(), 2);
        assert_eq!(
            parsed_items[0].get("title").and_then(|value| value.as_str()),
            Some("A \"quoted\" <b>title</b>")
        );
        assert_eq!(
            parsed_items[0].get("subtitle").and_then(|value| value.as_str()),
            Some("https://example.com/?a=1&b=2")
        );
        assert_eq!(
            parsed_items[1].get("kind").and_then(|value| value.as_str()),
            Some("google")
        );
        assert!(payload.starts_with("{\"kind\":\"suggestions\",\"selected\":1,\"items\":["));
        assert!(payload.contains("A \\\"quoted\\\" \\u003cb\\u003etitle\\u003c/b\\u003e"));
        assert!(payload.contains("https://example.com/?a=1\\u0026b=2"));
        assert!(payload.contains("\"kind\":\"google\""));
        assert!(suggestions_payload(&items, None).contains("\"selected\":null"));
    }

    #[test]
    fn extensions_payload_reflects_store_and_confirm_states() {
        let strings = OverlayStrings {
            title: "Extensions".into(),
            empty: "None".into(),
            manage: "Manage extensions".into(),
            more: Some("+2 more in Settings".into()),
            pin: "Pin".into(),
            unpin: "Unpin".into(),
            configure: "Configure".into(),
            uninstall: "Uninstall".into(),
            install: "Install".into(),
            installed: "Installed".into(),
            installing: "Installing…".into(),
            confirm_title_template: "Remove {name}?".into(),
            confirm_text: "This removes it.".into(),
            confirm_yes: "Remove".into(),
            confirm_no: "Cancel".into(),
            close: "Close".into(),
        };
        let store = OverlayStore {
            title: "Chrome Web Store".into(),
            id: "abcdefghijklmnopabcdefghijklmnop".into(),
            installed: true,
            installing: false,
        };
        let extensions = vec![OverlayExtension {
            id: "abcdefghijklmnopabcdefghijklmnop".into(),
            name: "Test \"Ext\"".into(),
            enabled: true,
            pinned: true,
            has_popup: true,
            has_options: false,
        }];
        let payload = extensions_payload(
            &strings,
            Some(("Done", false)),
            Some(&store),
            &extensions,
            None,
        );
        let parsed = crate::json::parse(&payload).expect("extensions payload is valid JSON");
        assert_eq!(
            parsed.get("kind").and_then(|value| value.as_str()),
            Some("extensions")
        );
        let parsed_store = parsed.get("store").expect("store object");
        assert_eq!(
            parsed_store.get("installed").and_then(|value| value.as_bool()),
            Some(true)
        );
        assert_eq!(
            parsed_store.get("installing").and_then(|value| value.as_bool()),
            Some(false)
        );
        let parsed_list = parsed
            .get("extensions")
            .and_then(|value| value.as_array())
            .expect("extensions array");
        assert_eq!(parsed_list.len(), 1);
        assert_eq!(
            parsed_list[0].get("name").and_then(|value| value.as_str()),
            Some("Test \"Ext\"")
        );
        assert_eq!(
            parsed_list[0].get("pinned").and_then(|value| value.as_bool()),
            Some(true)
        );
        assert!(payload.contains("\"kind\":\"extensions\""));
        assert!(payload.contains("\"installed\":true"));
        assert!(payload.contains("\"installing\":false"));
        assert!(payload.contains("\"pinned\":true"));
        assert!(payload.contains("\"confirmTitle\":\"Remove {name}?\""));
        assert!(payload.contains("\"notice\":{\"text\":\"Done\",\"error\":false}"));
        assert!(payload.contains("\"confirm\":null"));

        let confirm = extensions_payload(&strings, None, None, &[], Some(("id", "Name")));
        let parsed_confirm = crate::json::parse(&confirm).expect("confirm payload is valid JSON");
        assert_eq!(
            parsed_confirm
                .get("confirm")
                .and_then(|value| value.get("name"))
                .and_then(|value| value.as_str()),
            Some("Name")
        );
        assert!(confirm.contains("\"confirm\":{\"id\":\"id\",\"name\":\"Name\"}"));
        assert!(confirm.contains("\"notice\":null"));
        assert!(confirm.contains("\"store\":null"));
    }

    #[test]
    fn html_shell_exposes_renderer_and_ipc_messages() {
        assert!(MENU_HTML.contains("window.__nucleoRender"));
        assert!(MENU_HTML.contains("overlay:ext-remove-confirm:"));
        assert!(MENU_HTML.contains("overlay:height:"));
        assert!(render_script("{\"kind\":\"suggestions\"}").starts_with("window.__nucleoRender"));
    }
}
