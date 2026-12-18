//! Local pages shown in a tab: History, Downloads and Settings.
//!
//! They are generated in Rust, loaded with `load_html` and talk to the browser
//! through the same IPC bridge as the start page. Dynamic data (page titles,
//! URLs, file names) is embedded as JSON and rendered with `textContent` so a
//! malicious page title can never inject markup or script.

use crate::downloads::{DownloadEntry, Downloads};
use crate::history::History;
use crate::i18n::Language;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InternalPage {
    History,
    Downloads,
    Settings,
}

impl InternalPage {
    pub fn title(self, language: Language) -> &'static str {
        match self {
            InternalPage::History => language.history(),
            InternalPage::Downloads => language.downloads(),
            InternalPage::Settings => language.settings(),
        }
    }

    pub fn url(self) -> &'static str {
        match self {
            InternalPage::History => "nucleo://history",
            InternalPage::Downloads => "nucleo://downloads",
            InternalPage::Settings => "nucleo://settings",
        }
    }

    /// Accept the address-bar aliases for the internal pages.
    pub fn from_input(input: &str) -> Option<Self> {
        match input.trim().to_ascii_lowercase().as_str() {
            "nucleo://history" | "nucleo://historial" | "about:history" => {
                Some(InternalPage::History)
            }
            "nucleo://downloads" | "nucleo://descargas" | "about:downloads" => {
                Some(InternalPage::Downloads)
            }
            "nucleo://settings" | "nucleo://ajustes" | "nucleo://configuracion"
            | "nucleo://configuración" | "about:settings" => Some(InternalPage::Settings),
            _ => None,
        }
    }
}

const BASE_CSS: &str = r#"
  :root {
    --accent: #e9653b;
    --accent-rgb: 233, 101, 59;
    --accent-soft: rgba(233, 101, 59, .12);
  }
  * { box-sizing: border-box; }
  html, body { min-height: 100%; margin: 0; }
  body {
    font-family: "Segoe UI Variable Display", "Segoe UI", system-ui, -apple-system, sans-serif;
    background: #080b11;
    color: #f2f5fa;
    overflow-x: hidden;
    overflow-y: auto;
    -webkit-font-smoothing: antialiased;
  }
  body::before {
    content: "";
    position: fixed; inset: 0; z-index: 0;
    background:
      radial-gradient(720px 380px at 12% -10%, rgba(233, 101, 59, 0.16), transparent 65%),
      radial-gradient(760px 460px at 92% -4%, rgba(88, 120, 255, 0.12), transparent 68%);
    pointer-events: none;
  }
  .page {
    position: relative; z-index: 1;
    max-width: 920px; margin: 0 auto;
    padding: 26px 36px 56px;
  }
  .top { display: flex; align-items: center; gap: 11px; margin-bottom: 26px; }
  .mark {
    width: 32px; height: 32px; border-radius: 9px;
    display: grid; place-items: center;
    background: linear-gradient(140deg, #f3946e, #e1542c 70%);
    color: #fff; font-weight: 800; font-size: 17px;
    box-shadow: 0 6px 18px rgba(var(--accent-rgb), .30), inset 0 1px 0 rgba(255,255,255,.28);
  }
  .brandname { font-size: 17px; font-weight: 650; letter-spacing: -0.3px; }
  .badge {
    margin-left: auto; font-size: 11px; font-weight: 600; letter-spacing: .08em;
    text-transform: uppercase; color: #93a0b4; padding: 6px 11px;
    border: 1px solid rgba(255,255,255,.08); border-radius: 999px;
    background: rgba(15, 20, 30, .55);
  }
  h1 { margin: 0 0 7px; font-size: 34px; line-height: 1.1; letter-spacing: -0.035em; font-weight: 700; }
  .subtitle { margin: 0 0 22px; color: #93a0b4; font-size: 14.5px; }
  .toolbar { display: flex; gap: 10px; align-items: center; margin-bottom: 6px; flex-wrap: wrap; }
  .searchBox {
    flex: 1; min-width: 210px; height: 42px; padding: 0 14px;
    display: flex; align-items: center; gap: 9px;
    background: rgba(10, 14, 21, .9); border: 1px solid #232c3d; border-radius: 12px;
    transition: border-color .15s ease, box-shadow .15s ease;
  }
  .searchBox:focus-within { border-color: var(--accent); box-shadow: 0 0 0 3px rgba(var(--accent-rgb), .12); }
  .searchBox svg { color: #6f7c91; flex: 0 0 auto; }
  .searchBox input {
    flex: 1; min-width: 0; height: 100%; background: transparent; border: 0; outline: 0;
    color: #f2f5fa; font: inherit; font-size: 14px;
  }
  .searchBox input::placeholder { color: #6f7c91; }
  .btn {
    height: 42px; padding: 0 14px; border-radius: 11px;
    border: 1px solid #263044; background: rgba(18, 24, 36, .82);
    color: #c7d2e3; font: inherit; font-size: 13px; font-weight: 600;
    cursor: pointer; display: inline-flex; align-items: center; justify-content: center; gap: 7px;
    text-decoration: none; transition: background .15s ease, border-color .15s ease, color .15s ease;
  }
  .btn:hover { border-color: #3a475e; color: #f4f7fb; background: #1a2232; }
  .btn.danger { color: #ff9f8e; border-color: rgba(233, 101, 59, .28); background: rgba(233, 101, 59, .07); }
  .btn.danger:hover { background: rgba(233, 101, 59, .15); border-color: rgba(233, 101, 59, .55); color: #ffc0b4; }
  .btn.small { height: 32px; padding: 0 11px; border-radius: 9px; font-size: 12px; }
  .btn:disabled { opacity: .45; cursor: default; pointer-events: none; }
  .btn:focus-visible, .iconBtn:focus-visible, .option:focus-visible {
    outline: 2px solid var(--accent); outline-offset: 2px;
  }
  .card {
    background: rgba(14, 19, 29, .74);
    border: 1px solid rgba(255, 255, 255, .07);
    border-radius: 16px;
    overflow: hidden;
    box-shadow: 0 18px 44px rgba(0, 0, 0, .28);
  }
  .groupTitle {
    margin: 22px 4px 8px; font-size: 11.5px; font-weight: 700;
    letter-spacing: .1em; text-transform: uppercase; color: #7c8aa0;
  }
  .row {
    display: flex; align-items: center; gap: 12px;
    padding: 11px 14px; border-bottom: 1px solid rgba(255, 255, 255, .05);
    min-width: 0;
  }
  .row:last-child { border-bottom: 0; }
  .row.clickable { cursor: pointer; transition: background .12s ease; }
  .row.clickable:hover { background: rgba(255, 255, 255, .04); }
  .fav {
    width: 32px; height: 32px; flex: 0 0 32px; border-radius: 9px;
    display: grid; place-items: center; color: #fff; font-weight: 700; font-size: 13px;
  }
  .rowMain { flex: 1; min-width: 0; }
  .rowTitle {
    font-size: 13.5px; font-weight: 600; color: #e8eef8;
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .rowSub {
    margin-top: 2px; font-size: 12px; color: #7d8ba1;
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .rowTime { font-size: 12px; color: #7d8ba1; white-space: nowrap; flex: 0 0 auto; }
  .iconBtn {
    width: 30px; height: 30px; flex: 0 0 30px; border: 0; border-radius: 9px;
    background: transparent; color: #6f7c91; cursor: pointer;
    display: grid; place-items: center; transition: background .12s ease, color .12s ease;
  }
  .iconBtn:hover { background: rgba(255, 255, 255, .08); color: #ffb4a4; }
  .empty { padding: 54px 24px; text-align: center; }
  .emptyIcon {
    width: 56px; height: 56px; border-radius: 16px; margin: 0 auto 14px;
    display: grid; place-items: center; color: var(--accent);
    background: rgba(var(--accent-rgb), .1); border: 1px solid rgba(var(--accent-rgb), .22);
  }
  .empty h2 { margin: 0 0 6px; font-size: 16px; font-weight: 650; }
  .empty p { margin: 0; color: #7d8ba1; font-size: 13.5px; }
  .hidden { display: none !important; }
  .pill {
    display: inline-flex; align-items: center; gap: 6px; padding: 4px 9px;
    border-radius: 999px; font-size: 11px; font-weight: 700; letter-spacing: .02em;
    white-space: nowrap;
  }
  .pill.done { color: #6ee7b7; background: rgba(62, 207, 142, .12); border: 1px solid rgba(62, 207, 142, .25); }
  .pill.failed { color: #ffb4a4; background: rgba(233, 101, 59, .12); border: 1px solid rgba(233, 101, 59, .28); }
  .pill.progress { color: #c4b5fd; background: rgba(166, 124, 255, .12); border: 1px solid rgba(166, 124, 255, .28); }
  .spinner {
    width: 11px; height: 11px; border-radius: 999px;
    border: 2px solid rgba(196, 181, 253, .35); border-top-color: #c4b5fd;
    animation: spin .8s linear infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }
  .dlRow { flex-wrap: wrap; }
  .dlIcon {
    width: 38px; height: 38px; flex: 0 0 38px; border-radius: 11px;
    display: grid; place-items: center; color: #b9c5d8;
    background: rgba(255, 255, 255, .05); border: 1px solid rgba(255, 255, 255, .07);
  }
  .dlActions { display: flex; align-items: center; gap: 7px; flex: 0 0 auto; margin-left: auto; }
  .note { margin: 12px 4px 0; font-size: 12.5px; color: #6f7c91; }
  .footNote { margin-top: 34px; text-align: center; font-size: 12px; color: #566175; }
  .settingRow { display: flex; align-items: flex-start; gap: 14px; padding: 16px 18px 14px; border-bottom: 1px solid rgba(255,255,255,.05); }
  .settingIcon {
    width: 36px; height: 36px; flex: 0 0 36px; border-radius: 10px;
    display: grid; place-items: center; color: var(--accent);
    background: rgba(var(--accent-rgb), .1); border: 1px solid rgba(var(--accent-rgb), .2);
  }
  .settingTitle { margin: 0 0 3px; font-size: 14.5px; font-weight: 650; }
  .settingDesc { margin: 0; font-size: 12.5px; color: #8a98ad; line-height: 1.45; }
  .option {
    width: 100%; display: flex; align-items: center; gap: 12px;
    padding: 13px 18px; background: transparent; border: 0;
    border-top: 1px solid rgba(255,255,255,.05);
    color: inherit; font: inherit; text-align: left; cursor: pointer;
    transition: background .12s ease;
  }
  .option:first-of-type { border-top: 0; }
  .option:hover { background: rgba(255, 255, 255, .04); }
  .option.active { background: rgba(var(--accent-rgb), .08); }
  .radio {
    width: 18px; height: 18px; flex: 0 0 18px; border-radius: 999px;
    border: 1.6px solid #3a475e; display: grid; place-items: center;
  }
  .option.active .radio { border-color: var(--accent); }
  .option.active .radio::after {
    content: ""; width: 9px; height: 9px; border-radius: 999px; background: var(--accent);
  }
  .optCode {
    width: 34px; height: 34px; flex: 0 0 34px; border-radius: 10px;
    display: grid; place-items: center; font-size: 11px; font-weight: 800;
    letter-spacing: .04em; color: #c7d2e3;
    background: rgba(255, 255, 255, .05); border: 1px solid rgba(255, 255, 255, .07);
  }
  .optName { font-size: 14px; font-weight: 600; }
  .optSub { margin-top: 1px; font-size: 12px; color: #7d8ba1; }
  .optCheck { margin-left: auto; color: var(--accent); opacity: 0; }
  .option.active .optCheck { opacity: 1; }
  .settingText { flex: 1; min-width: 0; }
  .switch {
    width: 46px; height: 26px; flex: 0 0 46px; margin-top: 3px; padding: 0;
    position: relative; border-radius: 999px; cursor: pointer;
    border: 1px solid #334055; background: #1a2232;
    transition: background .15s ease, border-color .15s ease;
  }
  .switch .knob {
    position: absolute; top: 2px; left: 2px; width: 20px; height: 20px;
    border-radius: 50%; background: #8a98ad;
    transition: transform .15s ease, background .15s ease;
  }
  .switch.on { background: rgba(var(--accent-rgb), .22); border-color: var(--accent); }
  .switch.on .knob { transform: translateX(20px); background: var(--accent); }
  .switch:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .card + .card { margin-top: 14px; }
  .inCard { margin: 0; padding: 0 18px 14px 68px; }
  .tabs {
    display: flex; gap: 6px; margin: 0 0 18px; padding: 5px; flex-wrap: wrap;
    border-radius: 13px; background: rgba(14, 19, 29, .74);
    border: 1px solid rgba(255, 255, 255, .07); width: fit-content; max-width: 100%;
  }
  .tabBtn {
    border: 0; background: transparent; color: #93a0b4; font: inherit; font-size: 13px;
    font-weight: 600; padding: 8px 14px; border-radius: 9px; cursor: pointer;
    transition: background .15s ease, color .15s ease, box-shadow .15s ease;
  }
  .tabBtn:hover { color: #f2f5fa; }
  .tabBtn.active {
    color: #fff; background: rgba(var(--accent-rgb), .18);
    box-shadow: inset 0 0 0 1px rgba(var(--accent-rgb), .5);
  }
  .tabBtn:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .tabPanel { animation: tabIn .18s ease; }
  @keyframes tabIn { from { opacity: 0; transform: translateY(3px); } to { opacity: 1; transform: none; } }
  .notice {
    margin: 0 0 12px; padding: 10px 14px; border-radius: 11px; font-size: 13px; line-height: 1.4;
    border: 1px solid rgba(62, 207, 142, .25); background: rgba(62, 207, 142, .08); color: #a7f3d0;
  }
  .notice.error { border-color: rgba(233, 101, 59, .35); background: rgba(233, 101, 59, .09); color: #ffb4a4; }
  .notice.warn { border-color: rgba(245, 190, 80, .32); background: rgba(245, 190, 80, .08); color: #ffe2a8; }
  .browserIcon {
    width: 36px; height: 36px; flex: 0 0 36px; border-radius: 10px;
    display: grid; place-items: center; font-weight: 800; font-size: 15px; color: #fff;
  }
  .extRow {
    display: flex; align-items: center; gap: 12px; padding: 13px 16px;
    border-bottom: 1px solid rgba(255, 255, 255, .05);
  }
  .extRow:last-child { border-bottom: 0; }
  .extName { font-size: 13.5px; font-weight: 600; color: #e8eef8; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .extId {
    margin-top: 2px; font-size: 11.5px; color: #7d8ba1; font-family: Consolas, monospace;
    overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  }
  .extActions { display: flex; align-items: center; gap: 8px; flex: 0 0 auto; }
  .empty.small { padding: 28px 20px; }
  .toolbar .btn { flex: 0 0 auto; }
  .row .btn { flex: 0 0 auto; }
  .switch.smallSwitch { margin-top: 0; }
  .themeRow { display: flex; gap: 8px; flex-wrap: wrap; padding: 0 18px 16px 68px; }
  .themeOpt {
    border: 1px solid rgba(255, 255, 255, .1); background: rgba(255, 255, 255, .03); color: #c7d2e2;
    font: inherit; font-size: 13px; font-weight: 600; padding: 8px 14px; border-radius: 10px; cursor: pointer;
  }
  .themeOpt:hover { color: #f2f5fa; background: rgba(255, 255, 255, .06); }
  .themeOpt.active { color: #fff; background: rgba(var(--accent-rgb), .18); border-color: rgba(var(--accent-rgb), .6); }
  .themeOpt:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .vaultRow {
    display: flex; align-items: center; gap: 12px; padding: 11px 16px;
    border-bottom: 1px solid rgba(255, 255, 255, .05);
  }
  .vaultRow:last-child { border-bottom: 0; }
  .vaultMain { flex: 1 1 auto; min-width: 0; }
  .vaultTitle { font-size: 13px; font-weight: 600; color: #e8eef8; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .vaultSub { margin-top: 2px; font-size: 11.5px; color: #8b9ab0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .vaultKind { display: inline-block; margin-right: 7px; padding: 1px 7px; border-radius: 999px; background: rgba(91, 141, 239, .16); border: 1px solid rgba(91, 141, 239, .35); color: #a9c6ff; font-size: 10.5px; font-weight: 600; letter-spacing: .02em; vertical-align: 1px; text-transform: uppercase; }
  .vaultPass { font-family: Consolas, monospace; font-size: 11.5px; color: #9fb0c8; }
  .vaultActions { display: flex; gap: 6px; flex: 0 0 auto; }
  .sectionTitle { margin: 18px 0 8px; font-size: 11px; font-weight: 700; letter-spacing: .08em; text-transform: uppercase; color: #7f8ea6; }
  .confirmBack {
    position: fixed; inset: 0; z-index: 40; display: flex; align-items: center; justify-content: center;
    padding: 20px; background: rgba(4, 7, 12, .68); backdrop-filter: blur(2px);
  }
  .confirmBack.hidden { display: none; }
  .confirmCard {
    width: min(420px, 100%); padding: 22px 22px 18px; border-radius: 16px;
    background: #101620; border: 1px solid #2a3446; box-shadow: 0 24px 60px rgba(0, 0, 0, .55);
  }
  .confirmTitle { margin: 0; font-size: 18px; font-weight: 700; color: #f2f5fa; line-height: 1.3; overflow-wrap: anywhere; }
  .confirmText { margin: 10px 0 0; font-size: 13.5px; line-height: 1.55; color: #9aa6b8; }
  .confirmActions { display: flex; justify-content: flex-end; gap: 10px; margin-top: 20px; }
  .confirmActions .btn { height: 36px; padding: 0 14px; border-radius: 10px; }
  @media (max-width: 680px) {
    .page { padding: 20px 18px 44px; }
    h1 { font-size: 28px; }
    .badge { display: none; }
    .rowTime { display: none; }
    .dlActions { width: 100%; margin-left: 0; }
  }
"#;

fn page_shell(language: Language, title: &str, body: &str, script: &str) -> String {
    format!(
        r#"<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<script>
  window.__nucleoIpc = function (message) {{
    try {{ window.ipc.postMessage("%%IPC_TOKEN%%|" + message); }} catch (_) {{}}
  }};
</script>
<style>{css}</style>
</head>
<body>
<main class="page">
  <header class="top">
    <div class="mark">N</div>
    <div class="brandname">Núcleo</div>
    <div class="badge">Rust · WebView2</div>
  </header>
  <h1>{heading}</h1>
  <p class="subtitle">{subtitle}</p>
  {body}
  <p class="footNote">Núcleo {version}</p>
</main>
<script>{script}</script>
</body>
</html>
"#,
        lang = language.html_lang(),
        title = escape_html(title),
        css = BASE_CSS,
        heading = escape_html(title),
        subtitle = escape_html(subtitle_for(language, title)),
        body = body,
        version = env!("CARGO_PKG_VERSION"),
        script = script,
    )
}

fn subtitle_for(language: Language, title: &str) -> &'static str {
    if title == language.history() {
        language.history_subtitle()
    } else if title == language.downloads() {
        language.downloads_subtitle()
    } else {
        language.settings_subtitle()
    }
}

// ── JSON helpers ─────────────────────────────────────────────────────────────

pub fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn translations_object(language: Language, clear_confirm: &str) -> String {
    format!(
        "{{locale:{locale},today:{today},yesterday:{yesterday},noResults:{no_results},deleteLabel:{delete_label},clearConfirm:{clear_confirm},openLabel:{open_label},showLabel:{show_label},removeLabel:{remove_label},progress:{progress},done:{done},failed:{failed},from:{from_label},unknownSize:{unknown_size}}}",
        locale = json_string(match language {
            Language::En => "en-US",
            Language::Es => "es-ES",
        }),
        today = json_string(language.today()),
        yesterday = json_string(language.yesterday()),
        no_results = json_string(language.history_no_results()),
        delete_label = json_string(language.history_delete()),
        clear_confirm = json_string(clear_confirm),
        open_label = json_string(language.downloads_open()),
        show_label = json_string(language.downloads_show()),
        remove_label = json_string(language.downloads_remove()),
        progress = json_string(language.downloads_in_progress()),
        done = json_string(language.downloads_completed()),
        failed = json_string(language.downloads_failed()),
        from_label = json_string(language.downloads_from()),
        unknown_size = json_string(language.downloads_unknown_size()),
    )
}

fn history_data_json(history: &History) -> String {
    let mut out = String::from("[");
    for (index, entry) in history.entries().iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"url\":");
        out.push_str(&json_string(&entry.url));
        out.push_str(",\"title\":");
        out.push_str(&json_string(&entry.title));
        out.push_str(",\"ts\":");
        out.push_str(&entry.visited_at.to_string());
        out.push('}');
    }
    out.push(']');
    out
}

fn download_entry_json(entry: &DownloadEntry) -> String {
    format!(
        "{{\"id\":{},\"url\":{},\"path\":{},\"name\":{},\"state\":{},\"ts\":{},\"size\":{}}}",
        entry.id,
        json_string(&entry.url),
        json_string(&entry.path),
        json_string(&entry.file_name()),
        json_string(entry.state.id()),
        entry.started_at,
        entry
            .size
            .map(|size| size.to_string())
            .unwrap_or_else(|| "null".to_string()),
    )
}

fn downloads_data_json(downloads: &Downloads) -> String {
    let mut out = String::from("[");
    for (index, entry) in downloads.entries().iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&download_entry_json(entry));
    }
    out.push(']');
    out
}

// ── History page ─────────────────────────────────────────────────────────────

const HISTORY_BODY: &str = r#"
  <div class="toolbar">
    <label class="searchBox">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
      <input id="search" type="text" placeholder="%%SEARCH%%" aria-label="%%SEARCH%%" spellcheck="false" autocomplete="off">
    </label>
    <button type="button" class="btn danger" id="clearBtn">%%CLEAR%%</button>
  </div>
  <div id="list"></div>
  <div class="card empty" id="empty">
    <div class="emptyIcon">
      <svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3.2 2"/></svg>
    </div>
    <h2>%%EMPTY_TITLE%%</h2>
    <p>%%EMPTY_BODY%%</p>
  </div>
  <div class="card empty hidden" id="noResults">
    <p>%%NO_RESULTS%%</p>
  </div>
"#;

const HISTORY_SCRIPT: &str = r#"
  const DATA = %%DATA%%;
  const T = %%TRANSLATIONS%%;
  const listEl = document.getElementById('list');
  const emptyEl = document.getElementById('empty');
  const noResultsEl = document.getElementById('noResults');
  const clearBtn = document.getElementById('clearBtn');
  const searchEl = document.getElementById('search');
  const PALETTE = ['#5696ff', '#9b6dff', '#3ec494', '#f09a48', '#ec647a', '#4abed6', '#b0845c', '#849eff'];
  const dayKey = (d) => d.getFullYear() + '-' + d.getMonth() + '-' + d.getDate();
  function dayLabel(d) {
    const now = new Date();
    const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
    const that = new Date(d.getFullYear(), d.getMonth(), d.getDate());
    const diff = Math.round((today - that) / 86400000);
    if (diff === 0) return T.today;
    if (diff === 1) return T.yesterday;
    return d.toLocaleDateString(T.locale, { weekday: 'long', year: 'numeric', month: 'long', day: 'numeric' });
  }
  function hostOf(url) {
    try { return new URL(url).hostname.replace(/^www\./, ''); } catch (_) { return url; }
  }
  function initialOf(url) {
    const host = hostOf(url).replace(/^[^a-z0-9]+/i, '');
    return (host[0] || '?').toUpperCase();
  }
  function colorOf(url) {
    let hash = 0;
    for (const ch of hostOf(url)) hash = (hash * 31 + ch.charCodeAt(0)) >>> 0;
    return PALETTE[hash % PALETTE.length];
  }
  function render() {
    const query = searchEl.value.trim().toLowerCase();
    listEl.textContent = '';
    let shown = 0;
    let lastKey = null;
    let currentCard = null;
    for (const entry of DATA) {
      if (query && !(entry.title.toLowerCase().includes(query) || entry.url.toLowerCase().includes(query))) continue;
      shown++;
      const date = new Date(entry.ts * 1000);
      const key = dayKey(date);
      if (key !== lastKey) {
        lastKey = key;
        const group = document.createElement('div');
        group.className = 'groupTitle';
        group.textContent = dayLabel(date);
        listEl.appendChild(group);
        currentCard = document.createElement('div');
        currentCard.className = 'card';
        listEl.appendChild(currentCard);
      }
      const row = document.createElement('div');
      row.className = 'row clickable';
      row.title = entry.url;
      row.addEventListener('click', () => { try { window.__nucleoIpc('open:' + entry.url); } catch (_) {} });

      const fav = document.createElement('div');
      fav.className = 'fav';
      fav.style.background = colorOf(entry.url);
      fav.textContent = initialOf(entry.url);
      row.appendChild(fav);

      const main = document.createElement('div');
      main.className = 'rowMain';
      const title = document.createElement('div');
      title.className = 'rowTitle';
      title.textContent = entry.title || hostOf(entry.url);
      const sub = document.createElement('div');
      sub.className = 'rowSub';
      sub.textContent = entry.url;
      main.appendChild(title);
      main.appendChild(sub);
      row.appendChild(main);

      const time = document.createElement('div');
      time.className = 'rowTime';
      time.textContent = date.toLocaleTimeString(T.locale, { hour: '2-digit', minute: '2-digit' });
      row.appendChild(time);

      const del = document.createElement('button');
      del.type = 'button';
      del.className = 'iconBtn';
      del.title = T.deleteLabel;
      del.setAttribute('aria-label', T.deleteLabel);
      del.innerHTML = '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M6 6l12 12M18 6 6 18"/></svg>';
      del.addEventListener('click', (event) => {
        event.stopPropagation();
        try { window.__nucleoIpc('history-delete:' + entry.url); } catch (_) {}
      });
      row.appendChild(del);

      currentCard.appendChild(row);
    }
    const hasData = DATA.length > 0;
    clearBtn.classList.toggle('hidden', !hasData);
    emptyEl.classList.toggle('hidden', hasData);
    noResultsEl.classList.toggle('hidden', !hasData || shown > 0);
  }
  searchEl.addEventListener('input', render);
  clearBtn.addEventListener('click', () => {
    if (confirm(T.clearConfirm)) {
      try { window.__nucleoIpc('history-clear'); } catch (_) {}
    }
  });
  render();
"#;

pub fn history_html(language: Language, history: &History) -> String {
    let body = HISTORY_BODY
        .replace("%%SEARCH%%", &escape_html(language.history_search()))
        .replace("%%CLEAR%%", &escape_html(language.history_clear()))
        .replace("%%EMPTY_TITLE%%", &escape_html(language.history_empty_title()))
        .replace("%%EMPTY_BODY%%", &escape_html(language.history_empty_body()))
        .replace("%%NO_RESULTS%%", &escape_html(language.history_no_results()));
    let translations = translations_object(language, language.history_clear_confirm());
    let script = HISTORY_SCRIPT
        .replace("%%DATA%%", &history_data_json(history))
        .replace("%%TRANSLATIONS%%", &translations);
    page_shell(language, language.history(), &body, &script)
}

// ── Downloads page ───────────────────────────────────────────────────────────

const DOWNLOADS_BODY: &str = r#"
  <div class="toolbar">
    <label class="searchBox">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
      <input id="search" type="text" placeholder="%%SEARCH%%" aria-label="%%SEARCH%%" spellcheck="false" autocomplete="off">
    </label>
    <button type="button" class="btn danger" id="clearBtn">%%CLEAR%%</button>
  </div>
  <div id="list"></div>
  <div class="card empty" id="empty">
    <div class="emptyIcon">
      <svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v11"/><path d="m7.5 10 4.5 4.5L16.5 10"/><path d="M4 19.5h16"/></svg>
    </div>
    <h2>%%EMPTY_TITLE%%</h2>
    <p>%%EMPTY_BODY%%</p>
  </div>
  <div class="card empty hidden" id="noResults">
    <p>%%NO_RESULTS%%</p>
  </div>
"#;

const DOWNLOADS_SCRIPT: &str = r#"
  const DATA = %%DATA%%;
  const T = %%TRANSLATIONS%%;
  const listEl = document.getElementById('list');
  const emptyEl = document.getElementById('empty');
  const noResultsEl = document.getElementById('noResults');
  const clearBtn = document.getElementById('clearBtn');
  const searchEl = document.getElementById('search');
  const dayKey = (d) => d.getFullYear() + '-' + d.getMonth() + '-' + d.getDate();
  function dayLabel(d) {
    const now = new Date();
    const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
    const that = new Date(d.getFullYear(), d.getMonth(), d.getDate());
    const diff = Math.round((today - that) / 86400000);
    if (diff === 0) return T.today;
    if (diff === 1) return T.yesterday;
    return d.toLocaleDateString(T.locale, { weekday: 'long', year: 'numeric', month: 'long', day: 'numeric' });
  }
  function hostOf(url) {
    try { return new URL(url).hostname.replace(/^www\./, ''); } catch (_) { return ''; }
  }
  function formatSize(bytes) {
    if (bytes === null || bytes === undefined) return T.unknownSize;
    if (bytes < 1024) return bytes + ' B';
    const units = ['KB', 'MB', 'GB'];
    let value = bytes / 1024;
    let unit = 0;
    while (value >= 1024 && unit < units.length - 1) { value /= 1024; unit++; }
    return value.toLocaleString(T.locale, { maximumFractionDigits: value >= 100 ? 0 : 1 }) + ' ' + units[unit];
  }
  function iconFor(name) {
    const ext = (name.split('.').pop() || '').toLowerCase();
    let color = '#93a0b4';
    if (['zip', 'rar', '7z', 'tar', 'gz'].includes(ext)) color = '#f0b05a';
    else if (['exe', 'msi', 'bat', 'cmd'].includes(ext)) color = '#7fb3ff';
    else if (['pdf'].includes(ext)) color = '#ff8a80';
    else if (['png', 'jpg', 'jpeg', 'gif', 'webp', 'svg', 'mp4', 'mkv', 'mp3', 'wav'].includes(ext)) color = '#c4a1ff';
    else if (['doc', 'docx', 'xls', 'xlsx', 'ppt', 'pptx', 'txt', 'csv'].includes(ext)) color = '#6ee7b7';
    return '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="' + color + '" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8Z"/><path d="M14 3v5h5"/></svg>';
  }
  function render() {
    const query = searchEl.value.trim().toLowerCase();
    listEl.textContent = '';
    let shown = 0;
    let lastKey = null;
    let currentCard = null;
    for (const entry of DATA) {
      if (query && !(entry.name.toLowerCase().includes(query) || entry.url.toLowerCase().includes(query))) continue;
      shown++;
      const date = new Date(entry.ts * 1000);
      const key = dayKey(date);
      if (key !== lastKey) {
        lastKey = key;
        const group = document.createElement('div');
        group.className = 'groupTitle';
        group.textContent = dayLabel(date);
        listEl.appendChild(group);
        currentCard = document.createElement('div');
        currentCard.className = 'card';
        listEl.appendChild(currentCard);
      }
      const row = document.createElement('div');
      row.className = 'row dlRow';

      const icon = document.createElement('div');
      icon.className = 'dlIcon';
      icon.innerHTML = iconFor(entry.name);
      row.appendChild(icon);

      const main = document.createElement('div');
      main.className = 'rowMain';
      const title = document.createElement('div');
      title.className = 'rowTitle';
      title.textContent = entry.name;
      title.title = entry.path;
      const sub = document.createElement('div');
      sub.className = 'rowSub';
      const host = hostOf(entry.url);
      const statusText = entry.state === 'done' ? T.done : (entry.state === 'failed' ? T.failed : T.progress);
      const parts = [statusText];
      if (entry.state === 'done') parts.push(formatSize(entry.size));
      if (host) parts.push(T.from + ' ' + host);
      sub.textContent = parts.join(' · ');
      sub.title = entry.url;
      main.appendChild(title);
      main.appendChild(sub);
      row.appendChild(main);

      const pill = document.createElement('span');
      pill.className = 'pill ' + entry.state;
      if (entry.state === 'progress') {
        const spinner = document.createElement('span');
        spinner.className = 'spinner';
        pill.appendChild(spinner);
      }
      pill.appendChild(document.createTextNode(statusText));
      row.appendChild(pill);

      const actions = document.createElement('div');
      actions.className = 'dlActions';
      if (entry.state === 'done') {
        const openBtn = document.createElement('button');
        openBtn.type = 'button';
        openBtn.className = 'btn small';
        openBtn.textContent = T.openLabel;
        openBtn.addEventListener('click', () => { try { window.__nucleoIpc('download-open:' + entry.id); } catch (_) {} });
        actions.appendChild(openBtn);

        const showBtn = document.createElement('button');
        showBtn.type = 'button';
        showBtn.className = 'btn small';
        showBtn.textContent = T.showLabel;
        showBtn.addEventListener('click', () => { try { window.__nucleoIpc('download-show:' + entry.id); } catch (_) {} });
        actions.appendChild(showBtn);
      }
      const removeBtn = document.createElement('button');
      removeBtn.type = 'button';
      removeBtn.className = 'iconBtn';
      removeBtn.title = T.removeLabel;
      removeBtn.setAttribute('aria-label', T.removeLabel);
      removeBtn.innerHTML = '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M6 6l12 12M18 6 6 18"/></svg>';
      removeBtn.addEventListener('click', () => { try { window.__nucleoIpc('download-remove:' + entry.id); } catch (_) {} });
      actions.appendChild(removeBtn);
      row.appendChild(actions);

      currentCard.appendChild(row);
    }
    const hasData = DATA.length > 0;
    clearBtn.classList.toggle('hidden', !hasData);
    emptyEl.classList.toggle('hidden', hasData);
    noResultsEl.classList.toggle('hidden', !hasData || shown > 0);
  }
  searchEl.addEventListener('input', render);
  clearBtn.addEventListener('click', () => {
    if (confirm(T.clearConfirm)) {
      try { window.__nucleoIpc('downloads-clear'); } catch (_) {}
    }
  });
  render();
"#;

pub fn downloads_html(language: Language, downloads: &Downloads) -> String {
    let body = DOWNLOADS_BODY
        .replace("%%SEARCH%%", &escape_html(language.downloads_search()))
        .replace("%%CLEAR%%", &escape_html(language.downloads_clear()))
        .replace("%%EMPTY_TITLE%%", &escape_html(language.downloads_empty_title()))
        .replace("%%EMPTY_BODY%%", &escape_html(language.downloads_empty_body()))
        .replace("%%NO_RESULTS%%", &escape_html(language.history_no_results()));
    let translations = translations_object(language, language.downloads_clear_confirm());
    let script = DOWNLOADS_SCRIPT
        .replace("%%DATA%%", &downloads_data_json(downloads))
        .replace("%%TRANSLATIONS%%", &translations);
    page_shell(language, language.downloads(), &body, &script)
}

// ── Settings page ────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Sync,
    Extensions,
    Vault,
}

impl SettingsTab {
    pub fn id(self) -> &'static str {
        match self {
            SettingsTab::General => "general",
            SettingsTab::Sync => "sync",
            SettingsTab::Extensions => "extensions",
            SettingsTab::Vault => "vault",
        }
    }

    pub fn from_id(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "general" | "ajustes" => Some(SettingsTab::General),
            "sync" | "sincronizar" | "sincronizacion" | "sincronización" => Some(SettingsTab::Sync),
            "extensions" | "extensiones" => Some(SettingsTab::Extensions),
            "vault" | "passwords" | "contrasenas" | "contraseñas" | "datos" => Some(SettingsTab::Vault),
            _ => None,
        }
    }
}

/// Snapshot of everything the Settings page shows. Built by the browser so
/// the page generator stays free of WebView2 calls.
pub struct SettingsData {
    pub language: Language,
    pub hardware_acceleration: bool,
    pub adblock_enabled: bool,
    pub page_theme: crate::config::PageTheme,
    pub tab: SettingsTab,
    pub sync_sources: Vec<crate::sync::SourceInfo>,
    pub sync_reports: Vec<crate::sync::SyncReport>,
    pub import_notice: Option<(bool, String)>,
    pub extensions: Vec<crate::extensions::ExtensionInfo>,
    pub extensions_error: Option<String>,
    pub extension_message: Option<String>,
    pub extension_message_is_error: bool,
    pub vault: crate::vault::Vault,
}

fn switch_html(id: &str, label: &str, on: bool, extra_class: &str, data: &str) -> String {
    let mut class = String::from("switch");
    if !extra_class.is_empty() {
        class.push(' ');
        class.push_str(extra_class);
    }
    if on {
        class.push_str(" on");
    }
    format!(
        r#"<button type="button" class="{class}" id="{id}" role="switch" aria-checked="{checked}" aria-label="{label}"{data}><span class="knob"></span></button>"#,
        class = class,
        id = escape_html(id),
        checked = if on { "true" } else { "false" },
        label = escape_html(label),
        data = data,
    )
}

pub fn settings_html(data: &SettingsData) -> String {
    let language = data.language;
    let mut options = String::new();
    for option in Language::ALL {
        let active = option == language;
        let check_color = if active { "currentColor" } else { "transparent" };
        options.push_str(&format!(
            r#"
    <button type="button" class="option {active_class}" data-lang="{id}" role="radio" aria-checked="{checked}">
      <span class="radio" aria-hidden="true"></span>
      <span class="optCode">{code}</span>
      <span class="optName" style="display:block">{name}</span>
      <span class="optCheck" aria-hidden="true">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="{check_color}" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5"/></svg>
      </span>
    </button>
"#,
            active_class = if active { "active" } else { "" },
            id = option.id(),
            checked = if active { "true" } else { "false" },
            code = option.id().to_ascii_uppercase(),
            name = escape_html(option.native_name()),
            check_color = check_color,
        ));
    }

    let current_theme = data.page_theme;
    let mut theme_options = String::new();
    for (theme, label) in [
        (crate::config::PageTheme::Auto, language.theme_auto()),
        (crate::config::PageTheme::Light, language.theme_light()),
        (crate::config::PageTheme::Dark, language.theme_dark()),
    ] {
        let active = theme == current_theme;
        theme_options.push_str(&format!(
            r#"<button type="button" class="themeOpt{active}" data-theme="{id}" role="radio" aria-checked="{checked}">{label}</button>"#,
            active = if active { " active" } else { "" },
            id = theme.id(),
            checked = if active { "true" } else { "false" },
            label = escape_html(label),
        ));
    }

    let general_panel = format!(
        r#"
  <div class="tabPanel{hidden}" data-panel="general">
    <section class="card" role="radiogroup" aria-label="{language_label}">
      <div class="settingRow">
        <div class="settingIcon">
          <svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M3.5 12h17M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/></svg>
        </div>
        <div class="settingText">
          <h3 class="settingTitle">{language_label}</h3>
          <p class="settingDesc">{language_desc}</p>
        </div>
      </div>
      {options}
    </section>
    <p class="note">{applied}</p>
    <section class="card">
      <div class="settingRow">
        <div class="settingIcon">
          <svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3 19 6v5c0 4.2-2.9 7.9-7 9.4C7.9 18.9 5 15.2 5 11V6Z"/><path d="m9 12 2.2 2.2L15.2 10"/></svg>
        </div>
        <div class="settingText">
          <h3 class="settingTitle">{adblock_label}</h3>
          <p class="settingDesc">{adblock_desc}</p>
        </div>
        {adblock_switch}
      </div>
    </section>
    <section class="card" role="radiogroup" aria-label="{theme_label}">
      <div class="settingRow">
        <div class="settingIcon">
          <svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4.2"/><path d="M12 2.5v2.2M12 19.3v2.2M2.5 12h2.2M19.3 12h2.2M5.2 5.2l1.6 1.6M17.2 17.2l1.6 1.6M18.8 5.2l-1.6 1.6M6.8 17.2l-1.6 1.6"/></svg>
        </div>
        <div class="settingText">
          <h3 class="settingTitle">{theme_label}</h3>
          <p class="settingDesc">{theme_desc}</p>
        </div>
      </div>
      <div class="themeRow">{theme_options}</div>
    </section>
    <section class="card">
      <div class="settingRow">
        <div class="settingIcon">
          <svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v3M15 2v3M9 19v3M15 19v3M2 9h3M2 15h3M19 9h3M19 15h3"/></svg>
        </div>
        <div class="settingText">
          <h3 class="settingTitle">{hardware_label}</h3>
          <p class="settingDesc">{hardware_desc}</p>
        </div>
        {hardware_switch}
      </div>
      <p class="note inCard">{hardware_restart}</p>
    </section>
  </div>
"#,
        hidden = if data.tab == SettingsTab::General { "" } else { " hidden" },
        language_label = escape_html(language.settings_language()),
        language_desc = escape_html(language.settings_language_desc()),
        options = options,
        applied = escape_html(language.settings_language_applied()),
        adblock_label = escape_html(language.settings_adblock()),
        adblock_desc = escape_html(language.settings_adblock_desc()),
        adblock_switch = switch_html("adblockToggle", language.settings_adblock(), data.adblock_enabled, "", ""),
        theme_label = escape_html(language.settings_page_theme()),
        theme_desc = escape_html(language.settings_page_theme_desc()),
        theme_options = theme_options,
        hardware_label = escape_html(language.settings_hardware()),
        hardware_desc = escape_html(language.settings_hardware_desc()),
        hardware_restart = escape_html(language.settings_hardware_restart()),
        hardware_switch = switch_html("hwToggle", language.settings_hardware(), data.hardware_acceleration, "", ""),
    );

    let mut sync_rows = String::new();
    let any_source = data.sync_sources.iter().any(|source| source.profile_count > 0);
    if data.sync_sources.is_empty() {
        sync_rows.push_str(&format!(
            "<div class=\"card empty small\"><p>{}</p></div>",
            escape_html(language.sync_none())
        ));
    } else {
        sync_rows.push_str("<div class=\"card\">");
        for source in &data.sync_sources {
            let (letter, color) = match source.kind {
                crate::sync::BrowserKind::Chrome => ("C", "#4285f4"),
                crate::sync::BrowserKind::Edge => ("E", "#0f8f8a"),
                crate::sync::BrowserKind::Brave => ("B", "#fb542b"),
                crate::sync::BrowserKind::Firefox => ("F", "#a855f7"),
            };
            let available = source.profile_count > 0;
            let status = if available {
                language.sync_profiles(source.profile_count)
            } else {
                language.sync_not_found().to_string()
            };
            sync_rows.push_str(&format!(
                r#"<div class="settingRow">
          <div class="browserIcon" style="background:{color}">{letter}</div>
          <div class="settingText">
            <h3 class="settingTitle">{name}</h3>
            <p class="settingDesc">{status}</p>
          </div>
          <button type="button" class="btn small" data-sync="{id}"{disabled}>{sync_label}</button>
        </div>"#,
                color = color,
                letter = letter,
                name = escape_html(source.kind.name()),
                status = escape_html(&status),
                id = source.kind.id(),
                disabled = if available { "" } else { " disabled" },
                sync_label = escape_html(language.sync_button()),
            ));
        }
        sync_rows.push_str("</div>");
    }
    let mut sync_notice = String::new();
    if let Some((is_error, message)) = &data.import_notice {
        sync_notice.push_str(&format!(
            "<div class=\"notice{}\">{}</div>",
            if *is_error { " error" } else { "" },
            escape_html(message)
        ));
    }
    for report in &data.sync_reports {
        let browser_name = report.kind.name();
        let did_add = report.history_added > 0
            || report.bookmarks_added > 0
            || report.searches_added > 0
            || report.cookies_imported > 0
            || report.logins_added > 0
            || report.personal_added > 0;
        if did_add || report.errors.is_empty() {
            let message = language.sync_result(
                browser_name,
                report.history_added,
                report.bookmarks_added,
                report.searches_added,
                report.cookies_imported,
                report.logins_added,
                report.personal_added,
                report.cookies_skipped,
                report.logins_skipped,
            );
            sync_notice.push_str(&format!(
                "<div class=\"notice\">{}</div>",
                escape_html(&message)
            ));
            for error in &report.errors {
                sync_notice.push_str(&format!(
                    "<div class=\"notice warn\">{}</div>",
                    escape_html(&language.sync_warning(error))
                ));
            }
        } else {
            let error = report.errors.first().map(String::as_str).unwrap_or_default();
            sync_notice.push_str(&format!(
                "<div class=\"notice error\">{}</div>",
                escape_html(&language.sync_failed(browser_name, error))
            ));
        }
    }
    let sync_panel = format!(
        r#"
  <div class="tabPanel{hidden}" data-panel="sync">
    {sync_notice}
    <div class="toolbar">
      <button type="button" class="btn" id="syncAll"{disabled}>{sync_all}</button>
      <button type="button" class="btn" id="importCsv">{import_csv}</button>
      <button type="button" class="btn" id="importJson">{import_json}</button>
    </div>
    {sync_rows}
    <p class="note">{sync_note}</p>
    <p class="note">{cookies_note}</p>
  </div>
"#,
        hidden = if data.tab == SettingsTab::Sync { "" } else { " hidden" },
        sync_notice = sync_notice,
        disabled = if any_source { "" } else { " disabled" },
        sync_all = escape_html(language.sync_button_all()),
        import_csv = escape_html(language.sync_import_csv()),
        import_json = escape_html(language.sync_import_sessions()),
        sync_rows = sync_rows,
        sync_note = escape_html(language.sync_note()),
        cookies_note = escape_html(language.sync_cookies_note()),
    );

    let mut ext_notice = String::new();
    if let Some(error) = &data.extensions_error {
        ext_notice = format!("<div class=\"notice error\">{}</div>", escape_html(error));
    } else if let Some(message) = &data.extension_message {
        ext_notice = format!(
            "<div class=\"notice{}\">{}</div>",
            if data.extension_message_is_error { " error" } else { "" },
            escape_html(message)
        );
    }
    let mut ext_list = String::new();
    if data.extensions.is_empty() {
        ext_list.push_str(&format!(
            "<div class=\"card empty small\"><p>{}</p></div>",
            escape_html(language.extensions_empty())
        ));
    } else {
        ext_list.push_str("<div class=\"card\">");
        for extension in &data.extensions {
            let display_name = if extension.version.trim().is_empty() {
                extension.name.clone()
            } else {
                format!("{} {}", extension.name, extension.version)
            };
            ext_list.push_str(&format!(
                r#"<div class="extRow">
          <div class="rowMain">
            <div class="extName">{name}</div>
            <div class="extId">{id}</div>
          </div>
          <div class="extActions">
            {switch}
            <button type="button" class="btn small danger" data-ext-remove="{id}" data-ext-name="{ext_name}">{remove}</button>
          </div>
        </div>"#,
                name = escape_html(&display_name),
                id = escape_html(&extension.id),
                switch = switch_html(
                    &format!("ext-{}", extension.id),
                    &language.extensions_toggle_aria(&extension.name),
                    extension.enabled,
                    " smallSwitch extToggle",
                    &format!(" data-ext=\"{}\"", escape_html(&extension.id)),
                ),
                remove = escape_html(language.extensions_remove()),
                ext_name = escape_html(&extension.name),
            ));
        }
        ext_list.push_str("</div>");
    }
    let extensions_panel = format!(
        r#"
  <div class="tabPanel{hidden}" data-panel="extensions">
    {ext_notice}
    <div class="toolbar">
      <button type="button" class="btn" id="extAddFolder">{add_folder}</button>
      <button type="button" class="btn" id="extAddCrx">{add_crx}</button>
    </div>
    {ext_list}
    <p class="note">{note}</p>
    <div class="confirmBack hidden" id="extRemoveConfirm" role="dialog" aria-modal="true" aria-labelledby="extRemoveTitle" data-title-template="{confirm_title}">
      <div class="confirmCard">
        <h2 class="confirmTitle" id="extRemoveTitle"></h2>
        <p class="confirmText">{confirm_text}</p>
        <div class="confirmActions">
          <button type="button" class="btn" id="extRemoveCancel">{confirm_no}</button>
          <button type="button" class="btn danger" id="extRemoveYes">{confirm_yes}</button>
        </div>
      </div>
    </div>
  </div>
"#,
        hidden = if data.tab == SettingsTab::Extensions { "" } else { " hidden" },
        ext_notice = ext_notice,
        add_folder = escape_html(language.extensions_add_folder()),
        add_crx = escape_html(language.extensions_add_crx()),
        ext_list = ext_list,
        note = escape_html(language.extensions_note()),
        confirm_title = escape_html(language.extensions_confirm_title_template()),
        confirm_text = escape_html(language.extensions_confirm_text()),
        confirm_no = escape_html(language.extensions_confirm_no()),
        confirm_yes = escape_html(language.extensions_confirm_yes()),
    );

    let vault = &data.vault;
    let mut vault_rows = String::new();
    if vault.logins.is_empty() && vault.personal.is_empty() {
        vault_rows.push_str(&format!(
            "<div class=\"card empty small\"><p>{}</p></div>",
            escape_html(language.vault_empty())
        ));
    } else {
        if !vault.logins.is_empty() {
            vault_rows.push_str(&format!("<div class=\"sectionTitle\">{}</div><div class=\"card\">", escape_html(language.vault_logins())));
            for login in &vault.logins {
                let username = if login.username.trim().is_empty() {
                    language.vault_no_username().to_string()
                } else {
                    login.username.clone()
                };
                let host = vault_host(&login.url);
                let title = if login.page_name.trim().is_empty() {
                    host.clone()
                } else {
                    login.page_name.trim().to_string()
                };
                vault_rows.push_str(&format!(
                    r#"<div class="vaultRow">
          <div class="vaultMain">
            <div class="vaultTitle" title="{title_title} {url}"><span class="vaultKind">{kind}</span>{title}</div>
            <div class="vaultSub" title="{url}">{url_label}: {url}</div>
            <div class="vaultSub">{user_label}: {username} · {origin_label}: {source}</div>
          </div>
          <div class="vaultActions">
            <span class="vaultPass" data-pass="{password}">••••••••</span>
            <button type="button" class="btn small" data-vault-show>{show}</button>
            <button type="button" class="btn small danger" data-vault-del-login="{id}">{delete}</button>
          </div>
        </div>"#,
                    title_title = escape_html(&title),
                    url = escape_html(&login.url),
                    kind = escape_html(language.vault_type_password()),
                    title = escape_html(&title),
                    url_label = escape_html(language.vault_url_label()),
                    user_label = escape_html(language.vault_user_label()),
                    origin_label = escape_html(language.vault_origin_label()),
                    username = escape_html(&username),
                    source = escape_html(&login.source),
                    password = escape_html(&login.password),
                    show = escape_html(language.vault_show()),
                    delete = escape_html(language.vault_delete()),
                    id = login.id,
                ));
            }
            vault_rows.push_str("</div>");
        }
        if !vault.personal.is_empty() {
            vault_rows.push_str(&format!("<div class=\"sectionTitle\">{}</div><div class=\"card\">", escape_html(language.vault_personal())));
            for entry in &vault.personal {
                let kind = language.vault_kind(&entry.label, &entry.value);
                vault_rows.push_str(&format!(
                    r#"<div class="vaultRow">
          <div class="vaultMain">
            <div class="vaultTitle"><span class="vaultKind">{kind}</span>{label}</div>
            <div class="vaultSub" title="{value}">{value}</div>
            <div class="vaultSub">{url_label}: {no_url} · {origin_label}: {source}</div>
          </div>
          <div class="vaultActions">
            <button type="button" class="btn small danger" data-vault-del-personal="{id}">{delete}</button>
          </div>
        </div>"#,
                    kind = escape_html(&kind),
                    label = escape_html(&entry.label),
                    value = escape_html(&entry.value),
                    url_label = escape_html(language.vault_url_label()),
                    no_url = escape_html(language.vault_no_url()),
                    origin_label = escape_html(language.vault_origin_label()),
                    source = escape_html(&entry.source),
                    delete = escape_html(language.vault_delete()),
                    id = entry.id,
                ));
            }
            vault_rows.push_str("</div>");
        }
        vault_rows.push_str(&format!(
            "<div class=\"toolbar\" style=\"margin-top:14px\"><button type=\"button\" class=\"btn small danger\" id=\"vaultClear\">{}</button></div>",
            escape_html(language.vault_clear())
        ));
    }
    let vault_panel = format!(
        r#"
  <div class="tabPanel{hidden}" data-panel="vault">
    <p class="note">{desc}</p>
    {vault_rows}
    <p class="note">{fill_note}</p>
  </div>
"#,
        hidden = if data.tab == SettingsTab::Vault { "" } else { " hidden" },
        desc = escape_html(language.vault_desc()),
        vault_rows = vault_rows,
        fill_note = escape_html(language.vault_fill_note()),
    );

    let body = format!(
        r#"
  <div class="tabs" role="tablist">
    <button type="button" class="tabBtn{general_active}" data-tab="general" role="tab" aria-selected="{general_selected}">{general_label}</button>
    <button type="button" class="tabBtn{sync_active}" data-tab="sync" role="tab" aria-selected="{sync_selected}">{sync_label}</button>
    <button type="button" class="tabBtn{vault_active}" data-tab="vault" role="tab" aria-selected="{vault_selected}">{vault_label}</button>
    <button type="button" class="tabBtn{ext_active}" data-tab="extensions" role="tab" aria-selected="{ext_selected}">{ext_label}</button>
  </div>
  {general_panel}
  {sync_panel}
  {vault_panel}
  {extensions_panel}
"#,
        general_active = if data.tab == SettingsTab::General { " active" } else { "" },
        general_selected = if data.tab == SettingsTab::General { "true" } else { "false" },
        general_label = escape_html(language.settings_tab_general()),
        sync_active = if data.tab == SettingsTab::Sync { " active" } else { "" },
        sync_selected = if data.tab == SettingsTab::Sync { "true" } else { "false" },
        sync_label = escape_html(language.settings_tab_sync()),
        vault_active = if data.tab == SettingsTab::Vault { " active" } else { "" },
        vault_selected = if data.tab == SettingsTab::Vault { "true" } else { "false" },
        vault_label = escape_html(language.settings_tab_vault()),
        ext_active = if data.tab == SettingsTab::Extensions { " active" } else { "" },
        ext_selected = if data.tab == SettingsTab::Extensions { "true" } else { "false" },
        ext_label = escape_html(language.settings_tab_extensions()),
        general_panel = general_panel,
        sync_panel = sync_panel,
        vault_panel = vault_panel,
        extensions_panel = extensions_panel,
    );

    let script = r#"
  document.querySelectorAll('.tabBtn').forEach((tab) => {
    tab.addEventListener('click', () => {
      document.querySelectorAll('.tabBtn').forEach((other) => {
        const active = other === tab;
        other.classList.toggle('active', active);
        other.setAttribute('aria-selected', active ? 'true' : 'false');
      });
      document.querySelectorAll('.tabPanel').forEach((panel) => {
        panel.classList.toggle('hidden', panel.dataset.panel !== tab.dataset.tab);
      });
      try { window.__nucleoIpc('settings-tab:' + tab.dataset.tab); } catch (_) {}
    });
  });
  document.querySelectorAll('.option[data-lang]').forEach((option) => {
    option.addEventListener('click', () => {
      if (option.classList.contains('active')) return;
      try { window.__nucleoIpc('lang:' + option.dataset.lang); } catch (_) {}
    });
  });
  function bindSwitch(id, message) {
    const control = document.getElementById(id);
    if (!control) return;
    control.addEventListener('click', () => {
      const next = !control.classList.contains('on');
      control.classList.toggle('on', next);
      control.setAttribute('aria-checked', next ? 'true' : 'false');
      try { window.__nucleoIpc(message(next)); } catch (_) {}
    });
  }
  bindSwitch('hwToggle', (next) => 'hwaccel:' + (next ? 'on' : 'off'));
  bindSwitch('adblockToggle', (next) => 'adblock:' + (next ? 'on' : 'off'));
  document.querySelectorAll('.extToggle').forEach((control) => {
    control.addEventListener('click', () => {
      const next = !control.classList.contains('on');
      control.classList.toggle('on', next);
      control.setAttribute('aria-checked', next ? 'true' : 'false');
      try { window.__nucleoIpc('ext-toggle:' + control.dataset.ext + ':' + (next ? 'on' : 'off')); } catch (_) {}
    });
  });
  const extRemoveDialog = document.getElementById('extRemoveConfirm');
  const extRemoveTitle = document.getElementById('extRemoveTitle');
  const extRemoveYes = document.getElementById('extRemoveYes');
  const extRemoveCancel = document.getElementById('extRemoveCancel');
  let pendingExtRemove = null;
  function closeExtRemoveConfirm() {
    pendingExtRemove = null;
    if (extRemoveDialog) extRemoveDialog.classList.add('hidden');
  }
  document.querySelectorAll('[data-ext-remove]').forEach((button) => {
    button.addEventListener('click', () => {
      if (!extRemoveDialog) {
        try { window.__nucleoIpc('ext-remove:' + button.dataset.extRemove); } catch (_) {}
        return;
      }
      pendingExtRemove = button.dataset.extRemove;
      const template = extRemoveDialog.dataset.titleTemplate || '{name}';
      const name = button.dataset.extName || '';
      if (extRemoveTitle) extRemoveTitle.textContent = template.replace('{name}', name);
      extRemoveDialog.classList.remove('hidden');
      if (extRemoveCancel) extRemoveCancel.focus();
    });
  });
  if (extRemoveCancel) extRemoveCancel.addEventListener('click', closeExtRemoveConfirm);
  if (extRemoveYes) extRemoveYes.addEventListener('click', () => {
    if (!pendingExtRemove) return;
    const id = pendingExtRemove;
    closeExtRemoveConfirm();
    try { window.__nucleoIpc('ext-remove:' + id); } catch (_) {}
  });
  if (extRemoveDialog) extRemoveDialog.addEventListener('click', (event) => {
    if (event.target === extRemoveDialog) closeExtRemoveConfirm();
  });
  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && extRemoveDialog && !extRemoveDialog.classList.contains('hidden')) {
      event.stopPropagation();
      closeExtRemoveConfirm();
    }
  }, true);
  const extAddFolder = document.getElementById('extAddFolder');
  if (extAddFolder) extAddFolder.addEventListener('click', () => {
    try { window.__nucleoIpc('ext-add-folder'); } catch (_) {}
  });
  const extAddCrx = document.getElementById('extAddCrx');
  if (extAddCrx) extAddCrx.addEventListener('click', () => {
    try { window.__nucleoIpc('ext-add-crx'); } catch (_) {}
  });
  const syncAll = document.getElementById('syncAll');
  if (syncAll) syncAll.addEventListener('click', () => {
    try { window.__nucleoIpc('sync:all'); } catch (_) {}
  });
  const importCsv = document.getElementById('importCsv');
  if (importCsv) importCsv.addEventListener('click', () => {
    try { window.__nucleoIpc('import-passwords-csv'); } catch (_) {}
  });
  const importJson = document.getElementById('importJson');
  if (importJson) importJson.addEventListener('click', () => {
    try { window.__nucleoIpc('import-sessions-json'); } catch (_) {}
  });
  document.querySelectorAll('[data-sync]').forEach((button) => {
    button.addEventListener('click', () => {
      try { window.__nucleoIpc('sync:' + button.dataset.sync); } catch (_) {}
    });
  });
  document.querySelectorAll('.themeOpt').forEach((button) => {
    button.addEventListener('click', () => {
      if (button.classList.contains('active')) return;
      try { window.__nucleoIpc('theme:' + button.dataset.theme); } catch (_) {}
    });
  });
  document.querySelectorAll('[data-vault-show]').forEach((button) => {
    button.addEventListener('click', () => {
      const row = button.closest('.vaultRow');
      const pass = row ? row.querySelector('[data-pass]') : null;
      if (!pass) return;
      const shown = pass.dataset.shown === '1';
      pass.textContent = shown ? '••••••••' : (pass.dataset.pass || '');
      pass.dataset.shown = shown ? '0' : '1';
      button.textContent = shown ? BUTTON_HIDE : BUTTON_SHOW;
    });
  });
  document.querySelectorAll('[data-vault-del-login]').forEach((button) => {
    button.addEventListener('click', () => {
      try { window.__nucleoIpc('vault-delete-login:' + button.dataset.vaultDelLogin); } catch (_) {}
    });
  });
  document.querySelectorAll('[data-vault-del-personal]').forEach((button) => {
    button.addEventListener('click', () => {
      try { window.__nucleoIpc('vault-delete-personal:' + button.dataset.vaultDelPersonal); } catch (_) {}
    });
  });
  const vaultClear = document.getElementById('vaultClear');
  if (vaultClear) vaultClear.addEventListener('click', () => {
    if (vaultClear.dataset.confirm !== '1') { vaultClear.dataset.confirm = '1'; vaultClear.textContent = BUTTON_CLEAR_CONFIRM; return; }
    try { window.__nucleoIpc('vault-clear'); } catch (_) {}
  });
"#
    .replace("BUTTON_SHOW", &json_string(language.vault_show()))
    .replace("BUTTON_HIDE", &json_string(language.vault_hide()))
    .replace("BUTTON_CLEAR_CONFIRM", &json_string(if language == Language::Es { "¿Seguro? Pulsa otra vez" } else { "Are you sure? Press again" }));
    page_shell(language, language.settings(), &body, &script)
}

fn vault_host(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(|host| host.to_string()))
        .unwrap_or_else(|| url.to_string())
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads::DownloadState;
    use crate::history::HistoryEntry;

    #[test]
    fn internal_page_aliases() {
        assert_eq!(
            InternalPage::from_input("nucleo://history"),
            Some(InternalPage::History)
        );
        assert_eq!(
            InternalPage::from_input("NUCLEO://DESCARGAS"),
            Some(InternalPage::Downloads)
        );
        assert_eq!(
            InternalPage::from_input("about:settings"),
            Some(InternalPage::Settings)
        );
        assert_eq!(InternalPage::from_input("https://example.com"), None);
        assert_eq!(InternalPage::History.url(), "nucleo://history");
    }

    #[test]
    fn json_string_escapes_script_breakers() {
        let encoded = json_string("</script><img src=x onerror=alert(1)>\n\"x\"");
        assert!(!encoded.contains("</script>"));
        assert!(!encoded.contains('<'));
        assert!(encoded.contains("\\u003c/script\\u003e"));
        assert!(encoded.contains("\\n"));
        assert!(encoded.contains("\\\"x\\\""));
    }

    #[test]
    fn history_page_embeds_entries_safely() {
        let history = History::from_test_entries(vec![
            HistoryEntry {
                url: "https://example.com/?a=1&b=2".to_string(),
                title: "Evil </script><script>alert(1)</script>".to_string(),
                visited_at: 1_700_000_000,
            },
            HistoryEntry {
                url: "https://rust-lang.org/".to_string(),
                title: "Rust Programming Language".to_string(),
                visited_at: 1_700_000_100,
            },
        ]);
        let html = history_html(Language::En, &history);
        assert!(html.contains("<h1>History</h1>"));
        assert!(html.contains("Search history"));
        assert!(html.contains("https://example.com/?a=1\\u0026b=2"));
        assert!(!html.contains("</script><script>alert(1)"));
        assert!(html.contains("\\u003c/script\\u003e"));
        assert!(html.contains("Rust Programming Language"));
    }

    #[test]
    fn downloads_page_lists_entries_in_both_languages() {
        let downloads = Downloads::from_test_entries(vec![DownloadEntry {
            id: 7,
            url: "https://example.com/Nucleo-0.4.0.zip".to_string(),
            path: "C:\\Users\\Test User\\Downloads\\Nucleo-0.4.0.zip".to_string(),
            state: DownloadState::Completed,
            started_at: 1_700_000_000,
            size: Some(2_727_943),
        }]);
        let en = downloads_html(Language::En, &downloads);
        assert!(en.contains("<h1>Downloads</h1>"));
        assert!(en.contains("Search downloads"));
        assert!(en.contains("\"state\":\"done\""));
        assert!(en.contains("Nucleo-0.4.0.zip"));
        let es = downloads_html(Language::Es, &downloads);
        assert!(es.contains("<h1>Descargas</h1>"));
        assert!(es.contains("Buscar en descargas"));

        let empty = downloads_html(Language::En, &Downloads::from_test_entries(Vec::new()));
        assert!(empty.contains("No downloads yet"));
    }

    fn test_settings(language: Language) -> SettingsData {
        SettingsData {
            language,
            hardware_acceleration: true,
            adblock_enabled: true,
            page_theme: crate::config::PageTheme::Auto,
            tab: SettingsTab::General,
            sync_sources: Vec::new(),
            sync_reports: Vec::new(),
            import_notice: None,
            extensions: Vec::new(),
            extensions_error: None,
            extension_message: None,
            extension_message_is_error: false,
            vault: crate::vault::Vault::default(),
        }
    }

    #[test]
    fn settings_page_marks_active_language() {
        let en = settings_html(&test_settings(Language::En));
        assert!(en.contains("<h1>Settings</h1>"));
        assert!(en.contains("Choose the language for Núcleo."));
        assert!(en.contains("data-lang=\"en\" role=\"radio\" aria-checked=\"true\""));
        assert!(en.contains("data-lang=\"es\" role=\"radio\" aria-checked=\"false\""));
        assert!(en.contains("data-tab=\"general\" role=\"tab\" aria-selected=\"true\""));
        assert!(en.contains("data-tab=\"sync\""));
        assert!(en.contains("data-tab=\"extensions\""));
        let es = settings_html(&test_settings(Language::Es));
        assert!(es.contains("<h1>Configuración</h1>"));
        assert!(es.contains("Elige el idioma de Núcleo."));
        assert!(es.contains("data-lang=\"es\" role=\"radio\" aria-checked=\"true\""));
        assert!(es.contains("Sincronizar datos"));
        assert!(es.contains("Extensiones"));
    }

    #[test]
    fn settings_page_shows_hardware_and_adblock_switches() {
        let on = settings_html(&test_settings(Language::En));
        assert!(on.contains("Hardware acceleration"));
        assert!(on.contains("class=\"switch on\" id=\"hwToggle\" role=\"switch\" aria-checked=\"true\""));
        assert!(on.contains("Restart Núcleo to apply this change."));
        assert!(on.contains("class=\"switch on\" id=\"adblockToggle\" role=\"switch\" aria-checked=\"true\""));
        let mut off_data = test_settings(Language::En);
        off_data.hardware_acceleration = false;
        off_data.adblock_enabled = false;
        let off = settings_html(&off_data);
        assert!(off.contains("class=\"switch\" id=\"hwToggle\" role=\"switch\" aria-checked=\"false\""));
        assert!(off.contains("class=\"switch\" id=\"adblockToggle\" role=\"switch\" aria-checked=\"false\""));
        let es = settings_html(&off_data);
        // Language is still English in off_data; build a Spanish variant.
        assert!(es.contains("Hardware acceleration"));
        let mut es_data = test_settings(Language::Es);
        es_data.hardware_acceleration = false;
        let es = settings_html(&es_data);
        assert!(es.contains("Aceleración de hardware"));
        assert!(es.contains("Reinicia Núcleo para aplicar este cambio."));
        assert!(es.contains("Bloqueador de anuncios"));
    }

    #[test]
    fn settings_sync_and_extensions_tabs_render_state() {
        let mut data = test_settings(Language::Es);
        data.tab = SettingsTab::Extensions;
        data.sync_sources = crate::sync::BrowserKind::ALL
            .iter()
            .map(|kind| crate::sync::SourceInfo {
                kind: *kind,
                profile_count: if *kind == crate::sync::BrowserKind::Chrome { 2 } else { 0 },
            })
            .collect();
        data.extensions = vec![crate::extensions::ExtensionInfo {
            id: "abcdefghijklmnopabcdefghijklmnop".to_string(),
            name: "Mi extensión".to_string(),
            version: "1.2.3".to_string(),
            enabled: true,
            pinned: true,
            options_page: Some("options.html".to_string()),
            popup: None,
        }];
        let html = settings_html(&data);
        assert!(html.contains("data-panel=\"extensions\""));
        assert!(html.contains("Mi extensión"));
        assert!(html.contains("data-ext=\"abcdefghijklmnopabcdefghijklmnop\""));
        assert!(html.contains("data-ext-remove=\"abcdefghijklmnopabcdefghijklmnop\""));
        assert!(html.contains("Añadir carpeta…"));
        assert!(html.contains("2 perfiles encontrados"));
        assert!(html.contains("No encontrado"));
        data.tab = SettingsTab::Sync;
        data.sync_reports = vec![crate::sync::SyncReport {
            kind: crate::sync::BrowserKind::Chrome,
            history_added: 12,
            bookmarks_added: 6,
            searches_added: 2,
            cookies_imported: 4,
            cookies_skipped: 1,
            logins_added: 3,
            logins_skipped: 2,
            personal_added: 5,
            errors: Vec::new(),
        }];
        let html = settings_html(&data);
        assert!(html.contains("Sincronizado Google Chrome: +12 historial, +6 marcadores, +2 búsquedas, 4 cookies, +3 contraseñas, +5 datos personales. Omitidos: 1 cookies, 2 contraseñas (protegidos o ilegibles)."));
        assert!(html.contains("data-sync=\"chrome\""));
        assert!(html.contains("Mi extensión 1.2.3"));
        assert!(html.contains("Importar contraseñas (.csv)"));
        assert!(html.contains("Importar sesiones (.json)"));
        assert!(html.contains("id=\"importCsv\""));
        assert!(html.contains("id=\"importJson\""));
        data.import_notice = Some((false, "Contraseñas importadas desde CSV: 3 añadidas o actualizadas, 1 omitidas (duplicadas o no válidas).".to_string()));
        let html = settings_html(&data);
        assert!(html.contains("Contraseñas importadas desde CSV: 3 añadidas o actualizadas"));
    }

    #[test]
    fn settings_tab_roundtrip() {
        for tab in [SettingsTab::General, SettingsTab::Sync, SettingsTab::Extensions, SettingsTab::Vault] {
            assert_eq!(SettingsTab::from_id(tab.id()), Some(tab));
        }
        assert_eq!(SettingsTab::from_id("extensiones"), Some(SettingsTab::Extensions));
        assert_eq!(SettingsTab::from_id("nope"), None);
    }
}
