use crate::base64;
use crate::config;
use crate::engines::EngineId;
use crate::i18n::Language;

/// Preset solid colors offered by the start page background panel.
const BG_COLORS: [&str; 10] = [
    "#0f172a", "#1e293b", "#172554", "#3b0764", "#500724", "#7c2d12", "#064e3b", "#155e75",
    "#111827", "#0a0a0a",
];

fn background_mime(name: &str) -> Option<&'static str> {
    let extension = name.rsplit('.').next()?.to_ascii_lowercase();
    match extension.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        "bmp" => Some("image/bmp"),
        _ => None,
    }
}

/// Read a background photo from Núcleo's data folder and return it as a data
/// URL content pair (MIME type and Base64 bytes).
pub fn load_background_image(name: &str) -> Option<(String, String)> {
    let mime = background_mime(name)?;
    let path = config::data_file("backgrounds")?.join(name);
    let metadata = std::fs::metadata(&path).ok()?;
    if metadata.len() > 25 * 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes.is_empty() {
        return None;
    }
    Some((mime.to_string(), base64::encode(&bytes)))
}

fn engine_icon_svg(engine: EngineId) -> &'static str {
    match engine {
        EngineId::Tor => {
            r#"<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.9"><circle cx="12" cy="12" r="8.6"/><circle cx="12" cy="12" r="5"/><circle cx="12" cy="12" r="1.7" fill="currentColor" stroke="none"/></svg>"#
        }
        EngineId::Chrononium => {
            r#"<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M12 2.6 15.4 8.6 21.4 12 15.4 15.4 12 21.4 8.6 15.4 2.6 12 8.6 8.6Z" fill="currentColor" fill-opacity=".2"/><circle cx="12" cy="12" r="2.1" fill="currentColor" stroke="none"/></svg>"#
        }
    }
}

/// Most used apps. All icons are inline SVG or letters, so the local start
/// page never makes a network request to draw them.
const APPS_HTML: &str = r#"
      <a class="app" href="https://www.google.com/" aria-label="Google">
        <span class="appIcon" style="background:#ffffff;color:#4285f4;font-size:21px">G</span>
        <span class="appName">Google</span>
      </a>
      <a class="app" href="https://www.youtube.com/" aria-label="YouTube">
        <span class="appIcon" style="background:#ff0033;color:#ffffff">
          <svg viewBox="0 0 24 24" width="21" height="21" fill="currentColor"><path d="M8 5v14l11-7z"/></svg>
        </span>
        <span class="appName">YouTube</span>
      </a>
      <a class="app" href="https://mail.google.com/" aria-label="Gmail">
        <span class="appIcon" style="background:#ffffff;color:#ea4335">
          <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="2.5"/><path d="m3.5 7.5 8.5 6 8.5-6"/></svg>
        </span>
        <span class="appName">Gmail</span>
      </a>
      <a class="app" href="https://web.whatsapp.com/" aria-label="WhatsApp">
        <span class="appIcon" style="background:#25d366;color:#ffffff">
          <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M20.5 11.6a8.3 8.3 0 0 1-12.2 7.3L3.5 20.5l1.6-4.6A8.3 8.3 0 1 1 20.5 11.6Z"/><path d="M9 8.8c.3 2.9 2.3 4.9 5.2 5.2l.8-1.4-1.9-.9-.8.7a5.2 5.2 0 0 1-1.7-1.7l.7-.8-.9-1.9L9 8.8Z" fill="currentColor" stroke="none"/></svg>
        </span>
        <span class="appName">WhatsApp</span>
      </a>
      <a class="app" href="https://github.com/" aria-label="GitHub">
        <span class="appIcon" style="background:#161b22;color:#ffffff;border:1px solid rgba(255,255,255,.14)">
          <svg viewBox="0 0 16 16" width="22" height="22" fill="currentColor"><path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82a7.6 7.6 0 0 1 2-.27c.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.01 8.01 0 0 0 16 8c0-4.42-3.58-8-8-8z"/></svg>
        </span>
        <span class="appName">GitHub</span>
      </a>
      <a class="app" href="https://www.wikipedia.org/" aria-label="Wikipedia">
        <span class="appIcon" style="background:#ffffff;color:#111111;font-family:Georgia,'Times New Roman',serif;font-size:20px">W</span>
        <span class="appName">Wikipedia</span>
      </a>
      <a class="app" href="https://x.com/" aria-label="X">
        <span class="appIcon" style="background:#000000;color:#ffffff;font-size:20px;border:1px solid rgba(255,255,255,.14)">X</span>
        <span class="appName">X</span>
      </a>
      <a class="app" href="https://www.instagram.com/" aria-label="Instagram">
        <span class="appIcon" style="background:linear-gradient(45deg,#feda75,#fa7e1e 30%,#d62976 60%,#962fbf 80%,#4f5bd5);color:#ffffff">
          <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><rect x="3.5" y="3.5" width="17" height="17" rx="5"/><circle cx="12" cy="12" r="4"/><circle cx="17.2" cy="6.8" r="1.1" fill="currentColor" stroke="none"/></svg>
        </span>
        <span class="appName">Instagram</span>
      </a>
      <a class="app" href="https://www.netflix.com/" aria-label="Netflix">
        <span class="appIcon" style="background:#000000;color:#e50914;font-size:21px;letter-spacing:-1px;border:1px solid rgba(255,255,255,.14)">N</span>
        <span class="appName">Netflix</span>
      </a>
      <a class="app" href="https://open.spotify.com/" aria-label="Spotify">
        <span class="appIcon" style="background:#1db954;color:#ffffff">
          <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M7.2 9.3c3.4-1 7-.7 9.8 1"/><path d="M7.8 12.4c2.8-.8 5.8-.5 8.1.8"/><path d="M8.3 15.3c2.2-.6 4.6-.4 6.4.6"/></svg>
        </span>
        <span class="appName">Spotify</span>
      </a>
      <a class="app" href="https://discord.com/app" aria-label="Discord">
        <span class="appIcon" style="background:#5865f2;color:#ffffff">
          <svg viewBox="0 0 24 24" width="22" height="22" fill="currentColor"><path d="M19.6 5.2A16 16 0 0 0 15.6 4l-.5 1a12 12 0 0 0-6.2 0L8.4 4a16 16 0 0 0-4 1.2C1.9 9 1.3 12.8 1.6 16.5A16 16 0 0 0 6.5 19l1-1.6a10 10 0 0 1-1.6-.8l.4-.3a11.5 11.5 0 0 0 9.4 0l.4.3a10 10 0 0 1-1.6.8l1 1.6a16 16 0 0 0 4.9-2.5c.4-4.3-.7-8-2.8-11.3ZM8.8 14.5c-1 0-1.8-.9-1.8-2s.8-2 1.8-2 1.9.9 1.8 2c0 1.1-.8 2-1.8 2Zm6.4 0c-1 0-1.8-.9-1.8-2s.8-2 1.8-2 1.9.9 1.8 2c0 1.1-.8 2-1.8 2Z"/></svg>
        </span>
        <span class="appName">Discord</span>
      </a>
      <a class="app" href="https://www.facebook.com/" aria-label="Facebook">
        <span class="appIcon" style="background:#1877f2;color:#ffffff;font-size:22px">f</span>
        <span class="appName">Facebook</span>
      </a>
"#;

const TEMPLATE: &str = r#"<!doctype html>
<html lang="%%LANG%%">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>%%TITLE%%</title>
<style>
  :root {
    --accent: %%ACCENT%%;
    --accent-rgb: %%ACCENT_RGB%%;
    --rust-rgb: 233, 101, 59;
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
  body.custom-color::before { opacity: .5; }
  body.custom-photo::before {
    background: linear-gradient(180deg, rgba(5, 8, 14, .48), rgba(5, 8, 14, .74)) !important;
  }
  body.custom-photo::after { opacity: .3; }
  %%EXTRA_CSS%%
  body::before {
    content: "";
    position: fixed; inset: 0; z-index: 0;
    background:
      radial-gradient(720px 420px at 14% -8%, rgba(var(--rust-rgb), 0.20), transparent 65%),
      radial-gradient(820px 520px at 88% 0%, rgba(var(--accent-rgb), 0.22), transparent 68%),
      radial-gradient(700px 500px at 50% 112%, rgba(var(--accent-rgb), 0.10), transparent 70%);
    pointer-events: none;
  }
  body::after {
    content: "";
    position: fixed; inset: 0; z-index: 0;
    background-image: radial-gradient(rgba(255,255,255,0.05) 1px, transparent 1px);
    background-size: 28px 28px;
    -webkit-mask-image: linear-gradient(to bottom, rgba(0,0,0,0.85), transparent 70%);
    mask-image: linear-gradient(to bottom, rgba(0,0,0,0.85), transparent 70%);
    pointer-events: none;
  }
  .wrap {
    position: relative; z-index: 1;
    min-height: 100vh;
    max-width: 1120px; margin: 0 auto;
    padding: 22px 44px 18px;
    display: flex; flex-direction: column;
  }
  .top { display:flex; align-items:center; justify-content:space-between; }
  .topActions { display:flex; align-items:center; gap: 10px; }
  .brand { display:flex; align-items:center; gap:11px; }
  .gear {
    width: 34px; height: 34px; border-radius: 10px; border: 1px solid rgba(255,255,255,.10);
    background: rgba(14,19,29,.62); color: #b3bfd1; display: grid; place-items: center;
    cursor: pointer; transition: color .16s ease, border-color .16s ease, background .16s ease, transform .16s ease;
  }
  .gear:hover { color: #fff; border-color: rgba(var(--accent-rgb), .6); background: rgba(20,27,40,.9); transform: rotate(22deg); }
  .gear:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .bgPanel {
    position: fixed; top: 64px; right: 24px; z-index: 20; width: 292px;
    padding: 16px; border-radius: 16px;
    background: rgba(10, 14, 21, .97); border: 1px solid rgba(255,255,255,.10);
    box-shadow: 0 22px 60px rgba(0,0,0,.55);
    backdrop-filter: blur(16px);
    display: none;
  }
  .bgPanel.open { display: block; }
  .bgPanel h3 { margin: 0 0 12px; font-size: 14px; font-weight: 650; display: flex; align-items: center; justify-content: space-between; }
  .bgPanel h3 button { width: 26px; height: 26px; border: 0; border-radius: 8px; background: transparent; color: #8a98ad; cursor: pointer; display: grid; place-items: center; }
  .bgPanel h3 button:hover { background: rgba(255,255,255,.08); color: #fff; }
  .bgLabel { margin: 12px 0 8px; font-size: 11px; font-weight: 700; letter-spacing: .1em; text-transform: uppercase; color: #7c8aa0; }
  .swatches { display: grid; grid-template-columns: repeat(5, 1fr); gap: 8px; }
  .swatch { width: 100%; aspect-ratio: 1; border-radius: 10px; cursor: pointer; border: 2px solid rgba(255,255,255,.14); padding: 0; transition: transform .12s ease, border-color .12s ease; }
  .swatch:hover { transform: scale(1.07); border-color: rgba(255,255,255,.5); }
  .swatch.active { border-color: #fff; box-shadow: 0 0 0 2px rgba(var(--accent-rgb), .55); }
  .bgCustom { display: flex; align-items: center; gap: 8px; margin-top: 10px; }
  .bgCustom input[type=color] { width: 40px; height: 32px; padding: 0; border: 1px solid #2a3447; border-radius: 8px; background: transparent; cursor: pointer; }
  .bgCustom span { font-size: 12.5px; color: #9ba8bc; }
  .bgRow { display: flex; gap: 8px; margin-top: 10px; }
  .bgBtn {
    flex: 1; height: 38px; border-radius: 10px; cursor: pointer;
    border: 1px solid #2a3447; background: rgba(18, 24, 36, .85); color: #dbe4f0;
    font: inherit; font-size: 12.5px; font-weight: 600;
    display: inline-flex; align-items: center; justify-content: center; gap: 7px;
    transition: border-color .15s ease, background .15s ease, color .15s ease;
  }
  .bgBtn:hover { border-color: rgba(var(--accent-rgb), .6); background: rgba(26, 34, 50, .95); color: #fff; }
  .bgBtn:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .toast {
    position: fixed; left: 50%; bottom: 26px; transform: translateX(-50%); z-index: 30;
    padding: 10px 16px; border-radius: 12px; background: rgba(20, 27, 40, .96);
    border: 1px solid rgba(233, 101, 59, .45); color: #ffe1d6; font-size: 13px;
    box-shadow: 0 16px 40px rgba(0,0,0,.5);
  }
  .mark {
    width: 34px; height: 34px; border-radius: 10px;
    display:grid; place-items:center;
    background: linear-gradient(140deg, #f3946e, #e1542c 70%);
    color: white; font-weight: 800; font-size: 18px;
    box-shadow: 0 6px 18px rgba(var(--rust-rgb), .35), inset 0 1px 0 rgba(255,255,255,.28);
    letter-spacing: -0.5px;
  }
  .brandname { font-size: 18px; font-weight: 650; letter-spacing: -0.3px; }
  .badge {
    font-size: 11.5px; font-weight: 600; letter-spacing: .08em; text-transform: uppercase;
    color: #93a0b4; padding: 7px 12px; border: 1px solid rgba(255,255,255,.08);
    border-radius: 999px; background: rgba(15, 20, 30, .55);
  }
  .hero {
    display: flex; flex-direction: column; align-items: center; justify-content: center;
    padding: 16px 0 4px; text-align: center;
  }
  .eyebrow {
    margin: 0 0 14px; font-size: 12px; font-weight: 700; letter-spacing: .2em;
    color: var(--accent); text-transform: uppercase;
    display:inline-flex; align-items:center; gap:10px;
  }
  .eyebrow::before, .eyebrow::after { content:""; width: 26px; height: 1px; background: rgba(var(--accent-rgb), .5); }
  h1 {
    margin: 0; font-size: clamp(38px, 5vw, 60px); line-height: 1.02; letter-spacing: -0.045em;
    font-weight: 700; color: #f4f7fb;
  }
  h1 span {
    background: linear-gradient(100deg, #f4f7fb 8%, var(--accent) 88%);
    -webkit-background-clip: text; background-clip: text; color: transparent;
  }
  .sub { margin: 14px 0 0; max-width: 580px; color: #9ba8bc; font-size: 16px; line-height: 1.5; }
  form.search {
    width: min(740px, 100%); height: 60px; margin-top: 24px;
    display:flex; align-items:center; gap: 12px;
    padding: 0 9px 0 18px;
    background: rgba(14, 19, 29, .88);
    border: 1px solid #2a3447; border-radius: 21px;
    box-shadow: 0 22px 60px rgba(0,0,0,.42), inset 0 1px 0 rgba(255,255,255,.04);
    transition: border-color .18s ease, box-shadow .18s ease, transform .18s ease;
  }
  form.search:focus-within {
    border-color: var(--accent);
    box-shadow: 0 0 0 4px rgba(var(--accent-rgb), .16), 0 26px 70px rgba(0,0,0,.5);
    transform: translateY(-1px);
  }
  .engineIcon {
    width: 36px; height: 36px; flex: 0 0 36px; border-radius: 11px;
    display:grid; place-items:center; color: var(--accent);
    background: rgba(var(--accent-rgb), .13); border: 1px solid rgba(var(--accent-rgb), .22);
  }
  #q {
    flex: 1; min-width: 0; height: 100%; border: 0; outline: 0; background: transparent;
    color: #f2f5fa; font: inherit; font-size: 18px; letter-spacing: -0.01em;
  }
  #q::placeholder { color: #76849a; }
  form.search button[type=submit] {
    width: 42px; height: 42px; flex: 0 0 42px; border: 0; border-radius: 14px;
    display:grid; place-items:center; cursor: pointer; color: #0b0e14;
    background: linear-gradient(140deg, #fdfdff, #dfe6f2);
    box-shadow: 0 6px 16px rgba(0,0,0,.35), inset 0 1px 0 rgba(255,255,255,.8);
    transition: transform .15s ease, background .15s ease, color .15s ease;
  }
  form.search button[type=submit]:hover { background: var(--accent); color: #ffffff; transform: translateY(-1px); }
  form.search button[type=submit]:active { transform: translateY(0) scale(.97); }
  .engines { display:flex; gap: 10px; margin-top: 16px; flex-wrap: wrap; justify-content: center; }
  .chip {
    display:inline-flex; align-items:center; gap: 9px; cursor: pointer;
    padding: 8px 14px 8px 11px; border-radius: 999px;
    border: 1px solid #232c3d; background: rgba(14,19,29,.55); color: #b3bfd1;
    font: inherit; font-size: 13px; font-weight: 600; letter-spacing: -0.01em;
    transition: all .16s ease;
  }
  .chip .dot { width: 18px; height: 18px; display:grid; place-items:center; }
  .chip small { font-size: 11.5px; font-weight: 500; color: #78869b; margin-left: 2px; }
  .chip:hover { border-color: #3a475e; color: #e7edf6; background: rgba(20,27,40,.8); }
  .chip.active {
    color: #f5f8fc; border-color: rgba(var(--accent-rgb), .65);
    background: rgba(var(--accent-rgb), .12);
    box-shadow: 0 0 0 3px rgba(var(--accent-rgb), .08);
  }
  .chip.active small { color: #c5cfdf; }
  .hint { margin: 12px 0 0; font-size: 12.5px; color: #6f7c91; }
  .hint strong { color: #b7c3d6; font-weight: 600; }
  .apps {
    width: min(760px, 100%); margin: 16px auto 0;
  }
  .appsTitle {
    margin: 0 0 10px; text-align: center; font-size: 11px; font-weight: 700;
    letter-spacing: .16em; text-transform: uppercase; color: #7c8aa0;
  }
  .appsGrid {
    display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 9px;
  }
  .app {
    display: flex; flex-direction: column; align-items: center; gap: 7px;
    padding: 11px 6px 9px; border-radius: 15px;
    border: 1px solid rgba(255,255,255,.06);
    background: rgba(14,19,29,.55);
    color: #b9c5d8; text-decoration: none;
    font-size: 12px; font-weight: 600; letter-spacing: -0.01em;
    transition: transform .15s ease, border-color .15s ease, background .15s ease, color .15s ease;
  }
  .app:hover {
    transform: translateY(-2px); color: #f4f7fb;
    border-color: rgba(var(--accent-rgb), .55);
    background: rgba(20,27,40,.9);
  }
  .app:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .appIcon {
    width: 36px; height: 36px; border-radius: 11px;
    display: grid; place-items: center; font-weight: 800; line-height: 1;
    box-shadow: inset 0 1px 0 rgba(255,255,255,.18), 0 6px 14px rgba(0,0,0,.32);
  }
  .appName { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .foot {
    display:flex; align-items:center; justify-content:space-between; gap: 16px;
    color: #6d7a8f; font-size: 12px; margin-top: auto; padding-top: 12px;
  }
  .keys { display:flex; align-items:center; gap: 18px; flex-wrap: wrap; }
  .keys span { display:inline-flex; align-items:center; gap: 7px; }
  kbd {
    font: inherit; font-size: 10.5px; font-weight: 600; color: #aebacd;
    padding: 3px 6px; border-radius: 6px; border: 1px solid #263044;
    background: rgba(17,23,34,.9); box-shadow: 0 1px 0 rgba(0,0,0,.4);
  }
  .status { display:inline-flex; align-items:center; gap: 8px; white-space: nowrap; }
  .pulse { width: 7px; height: 7px; border-radius: 999px; background: #3ecf8e; box-shadow: 0 0 0 4px rgba(62,207,142,.12); }
  @media (max-width: 760px) {
    .wrap { padding: 20px 20px 16px; }
    .badge { display:none; }
    .hero { padding-top: 20px; }
    .foot { flex-direction: column; align-items:center; gap: 10px; }
    .keys { justify-content:center; gap: 12px; }
    h1 { font-size: clamp(34px, 9vw, 52px); }
    .sub { font-size: 14.5px; }
    form.search { height: 56px; border-radius: 18px; padding-left: 13px; }
    #q { font-size: 16px; }
    .chip small { display: none; }
    .appsGrid { grid-template-columns: repeat(4, minmax(0, 1fr)); }
  }
  @media (max-width: 460px) {
    .appsGrid { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  }
  @media (max-height: 640px) and (min-width: 761px) {
    .hero { padding-top: 14px; }
    h1 { font-size: clamp(32px, 4.6vw, 50px); }
    .sub { margin-top: 10px; font-size: 14px; }
    form.search { margin-top: 16px; height: 54px; }
    .engines { margin-top: 12px; }
    .hint { margin-top: 8px; }
    .apps { margin-top: 14px; }
    .app { padding: 8px 6px 7px; gap: 5px; }
    .appIcon { width: 30px; height: 30px; border-radius: 9px; }
  }
</style>
<script>
  window.__nucleoIpc = function (message) {
    try { window.ipc.postMessage("%%IPC_TOKEN%%|" + message); } catch (_) {}
  };
</script>
</head>
<body class="%%BODY_CLASS%%">
%%TOAST%%
<main class="wrap">
  <header class="top">
    <div class="brand"><div class="mark">N</div><div class="brandname">Núcleo</div></div>
    <div class="topActions">
      <div class="badge">Rust · WebView2</div>
      <button type="button" class="gear" id="bgGear" aria-label="%%BG_GEAR%%" title="%%BG_GEAR%%">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3.2"/><path d="M19.4 15a1.7 1.7 0 0 0 .34 1.87l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.7 1.7 0 0 0-1.87-.34 1.7 1.7 0 0 0-1.03 1.56V21a2 2 0 1 1-4 0v-.09A1.7 1.7 0 0 0 8.9 19.35a1.7 1.7 0 0 0-1.87.34l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.7 1.7 0 0 0 .34-1.87 1.7 1.7 0 0 0-1.56-1.03H3a2 2 0 1 1 0-4h.09A1.7 1.7 0 0 0 4.65 8.9a1.7 1.7 0 0 0-.34-1.87l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.7 1.7 0 0 0 1.87.34H9.1a1.7 1.7 0 0 0 1.03-1.56V3a2 2 0 1 1 4 0v.09a1.7 1.7 0 0 0 1.03 1.56 1.7 1.7 0 0 0 1.87-.34l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.7 1.7 0 0 0-.34 1.87v.01a1.7 1.7 0 0 0 1.56 1.03H21a2 2 0 1 1 0 4h-.09a1.7 1.7 0 0 0-1.56 1.03Z"/></svg>
      </button>
    </div>
  </header>

  <aside class="bgPanel" id="bgPanel" role="dialog" aria-label="%%BG_TITLE%%">
    <h3>%%BG_TITLE%%
      <button type="button" id="bgClose" aria-label="%%BG_CLOSE%%" title="%%BG_CLOSE%%">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M6 6l12 12M18 6 6 18"/></svg>
      </button>
    </h3>
    <div class="bgLabel">%%BG_COLORS%%</div>
    <div class="swatches">%%SWATCHES%%</div>
    <div class="bgCustom">
      <input type="color" id="bgCustomColor" value="%%BG_CUSTOM_VALUE%%" aria-label="%%BG_CUSTOM%%">
      <span>%%BG_CUSTOM%%</span>
    </div>
    <div class="bgRow">
      <button type="button" class="bgBtn" id="bgPhoto">
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="2.5"/><circle cx="8.5" cy="9.5" r="1.6"/><path d="m4 17 5-5 4 4 2.5-2.5L20 17"/></svg>
        %%BG_PHOTO%%
      </button>
    </div>
    <div class="bgRow">
      <button type="button" class="bgBtn" id="bgReset">%%BG_RESET%%</button>
    </div>
  </aside>

  <section class="hero">
    <p class="eyebrow">%%EYEBROW%%</p>
    <h1>%%HEADLINE_1%%<br><span>%%HEADLINE_2%%</span></h1>
    <p class="sub">%%SUB%%</p>

    <form id="search" class="search" autocomplete="off">
      <span class="engineIcon" id="engineIcon">%%ICON_LARGE%%</span>
      <input id="q" type="text" placeholder="%%PLACEHOLDER%%" spellcheck="false" autocapitalize="off" aria-label="%%SEARCH%%">
      <button type="submit" aria-label="%%SEARCH%%" title="%%SEARCH%%">
        <svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14M13 6l6 6-6 6"/></svg>
      </button>
    </form>

    <div class="engines" role="group" aria-label="%%ENGINE_GROUP%%">
      <button type="button" class="chip %%TOR_ACTIVE%%" data-engine="tor">
        <span class="dot">%%TOR_ICON%%</span> Tor <small>DuckDuckGo</small>
      </button>
      <button type="button" class="chip %%CHRONO_ACTIVE%%" data-engine="chrononium">
        <span class="dot">%%CHRONO_ICON%%</span> Chrononium <small>Google</small>
      </button>
    </div>
    <p class="hint">%%SEARCHING_WITH%% <strong>%%ENGINE_NAME%%</strong> · %%ENGINE_PROVIDER%% · %%CHANGE_HINT%%</p>

    <section class="apps" aria-label="%%APPS_TITLE%%">
      <h2 class="appsTitle">%%APPS_TITLE%%</h2>
      <div class="appsGrid">%%APPS%%      </div>
    </section>
  </section>

  <footer class="foot">
    <div class="keys">
      <span><kbd>Ctrl</kbd><kbd>L</kbd> %%KEY_BAR%%</span>
      <span><kbd>Ctrl</kbd><kbd>T</kbd> %%KEY_NEW_TAB%%</span>
      <span><kbd>Ctrl</kbd><kbd>W</kbd> %%KEY_CLOSE%%</span>
      <span><kbd>Ctrl</kbd><kbd>R</kbd> %%KEY_RELOAD%%</span>
    </div>
    <div class="status"><span class="pulse"></span> %%READY%%</div>
  </footer>
</main>

<script>
  const ENGINE = {
    template: "%%TEMPLATE%%",
    name: "%%ENGINE_NAME%%",
    provider: "%%ENGINE_PROVIDER%%"
  };
  const bgPanel = document.getElementById("bgPanel");
  const bgGear = document.getElementById("bgGear");
  if (bgPanel && bgGear) {
    bgGear.addEventListener("click", (event) => {
      event.stopPropagation();
      bgPanel.classList.toggle("open");
    });
    bgPanel.addEventListener("click", (event) => event.stopPropagation());
    document.addEventListener("click", () => bgPanel.classList.remove("open"));
    document.addEventListener("keydown", (event) => { if (event.key === "Escape") bgPanel.classList.remove("open"); });
    const bgClose = document.getElementById("bgClose");
    if (bgClose) bgClose.addEventListener("click", () => bgPanel.classList.remove("open"));
    document.querySelectorAll(".swatch").forEach((swatch) => {
      swatch.addEventListener("click", () => {
        try { window.__nucleoIpc("bg-color:" + swatch.dataset.color); } catch (_) {}
      });
    });
    const customColor = document.getElementById("bgCustomColor");
    if (customColor) customColor.addEventListener("change", () => {
      try { window.__nucleoIpc("bg-color:" + customColor.value); } catch (_) {}
    });
    const bgPhoto = document.getElementById("bgPhoto");
    if (bgPhoto) bgPhoto.addEventListener("click", () => {
      try { window.__nucleoIpc("bg-photo"); } catch (_) {}
    });
    const bgReset = document.getElementById("bgReset");
    if (bgReset) bgReset.addEventListener("click", () => {
      try { window.__nucleoIpc("bg-reset"); } catch (_) {}
    });
  }
  const toast = document.getElementById("bgToast");
  if (toast) setTimeout(() => toast.remove(), 5200);
  const form = document.getElementById("search");
  const input = document.getElementById("q");
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const query = input.value.trim();
    if (!query) { input.focus(); return; }
    window.location.href = ENGINE.template.replace("{query}", encodeURIComponent(query));
  });
  document.querySelectorAll(".chip[data-engine]").forEach((chip) => {
    chip.addEventListener("click", () => {
      try { window.__nucleoIpc("engine:" + chip.dataset.engine); } catch (_) {}
    });
  });
  window.addEventListener("keydown", (event) => {
    if (event.key === "/" && document.activeElement !== input) {
      event.preventDefault();
      input.focus();
    }
  });
</script>
</body>
</html>
"#;

/// Local, zero-network start page. It is generated in Rust and embedded with
/// `WebViewBuilder::with_html`, so a new tab paints immediately even offline.
pub fn start_page_html(
    engine: EngineId,
    language: Language,
    background: &str,
    notice: Option<&str>,
) -> String {
    let (r, g, b) = engine.accent_rgb();
    let tor_icon = engine_icon_svg(EngineId::Tor).replace("width=\"16\" height=\"16\"", "width=\"19\" height=\"19\"");
    let chrono_icon = engine_icon_svg(EngineId::Chrononium).replace("width=\"16\" height=\"16\"", "width=\"19\" height=\"19\"");
    let large_icon = engine_icon_svg(engine).replace("width=\"16\" height=\"16\"", "width=\"20\" height=\"20\"");

    let mut body_class = String::new();
    let mut extra_css = String::new();
    let mut custom_value = "#0f172a".to_string();
    if let Some(color) = background.strip_prefix("color:") {
        body_class = "custom-color".to_string();
        extra_css = format!("body {{ background: {color} !important; }}");
        custom_value = color.to_string();
    } else if let Some(name) = background.strip_prefix("image:") {
        if let Some((mime, encoded)) = load_background_image(name) {
            body_class = "custom-photo".to_string();
            extra_css = format!(
                "body {{ background-color: #080b11 !important; background-image: url(data:{mime};base64,{encoded}) !important; background-size: cover !important; background-position: center center !important; background-repeat: no-repeat !important; background-attachment: fixed !important; }}"
            );
        }
    }
    let mut swatches = String::new();
    for color in BG_COLORS {
        let active = background == format!("color:{color}");
        swatches.push_str(&format!(
            "<button type=\"button\" class=\"swatch{}\" data-color=\"{color}\" style=\"background:{color}\" aria-label=\"{color}\" title=\"{color}\"></button>",
            if active { " active" } else { "" }
        ));
    }
    let toast = match notice {
        Some(message) if !message.trim().is_empty() => format!(
            "<div class=\"toast\" id=\"bgToast\" role=\"status\">{}</div>",
            escape_html(message)
        ),
        _ => String::new(),
    };

    TEMPLATE
        .replace("%%EXTRA_CSS%%", &extra_css)
        .replace("%%BODY_CLASS%%", &body_class)
        .replace("%%TOAST%%", &toast)
        .replace("%%BG_GEAR%%", &escape_html(language.start_gear()))
        .replace("%%BG_TITLE%%", &escape_html(language.start_bg_title()))
        .replace("%%BG_CLOSE%%", &escape_html(language.start_bg_close()))
        .replace("%%BG_COLORS%%", &escape_html(language.start_bg_colors()))
        .replace("%%BG_CUSTOM%%", &escape_html(language.start_bg_custom()))
        .replace("%%BG_CUSTOM_VALUE%%", &custom_value)
        .replace("%%BG_PHOTO%%", &escape_html(language.start_bg_photo()))
        .replace("%%BG_RESET%%", &escape_html(language.start_bg_reset()))
        .replace("%%SWATCHES%%", &swatches)
        .replace("%%LANG%%", language.html_lang())
        .replace("%%TITLE%%", &escape_html(language.new_tab()))
        .replace("%%ACCENT%%", engine.accent_hex())
        .replace("%%ACCENT_RGB%%", &format!("{r}, {g}, {b}"))
        .replace("%%EYEBROW%%", &escape_html(language.start_eyebrow()))
        .replace("%%HEADLINE_1%%", &escape_html(language.start_headline_first()))
        .replace("%%HEADLINE_2%%", &escape_html(language.start_headline_second()))
        .replace("%%SUB%%", &escape_html(language.start_sub()))
        .replace("%%PLACEHOLDER%%", &escape_html(&engine.placeholder(language)))
        .replace("%%SEARCH%%", &escape_html(language.start_search()))
        .replace("%%ICON_LARGE%%", &large_icon)
        .replace("%%ENGINE_GROUP%%", &escape_html(language.start_engine_group()))
        .replace("%%TOR_ICON%%", &tor_icon)
        .replace("%%CHRONO_ICON%%", &chrono_icon)
        .replace(
            "%%TOR_ACTIVE%%",
            if engine == EngineId::Tor { "active" } else { "" },
        )
        .replace(
            "%%CHRONO_ACTIVE%%",
            if engine == EngineId::Chrononium { "active" } else { "" },
        )
        .replace("%%SEARCHING_WITH%%", &escape_html(language.start_searching_with()))
        .replace("%%ENGINE_NAME%%", engine.name())
        .replace("%%ENGINE_PROVIDER%%", engine.provider())
        .replace("%%CHANGE_HINT%%", &escape_html(language.start_change_hint()))
        .replace("%%APPS_TITLE%%", &escape_html(language.start_apps_title()))
        .replace("%%APPS%%", APPS_HTML)
        .replace("%%KEY_BAR%%", &escape_html(language.start_key_bar()))
        .replace("%%KEY_NEW_TAB%%", &escape_html(language.start_key_new_tab()))
        .replace("%%KEY_CLOSE%%", &escape_html(language.start_key_close()))
        .replace("%%KEY_RELOAD%%", &escape_html(language.start_key_reload()))
        .replace("%%READY%%", &escape_html(language.start_ready()))
        .replace("%%TEMPLATE%%", engine.template())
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

    #[test]
    fn start_page_uses_selected_language() {
        let english = start_page_html(EngineId::Tor, Language::En, "", None);
        assert!(english.contains("Arrive first."));
        assert!(english.contains("Most used apps"));
        assert!(english.contains("https://www.youtube.com/"));
        assert!(!english.contains("Llega antes."));
        let spanish = start_page_html(EngineId::Chrononium, Language::Es, "", None);
        assert!(spanish.contains("Llega antes."));
        assert!(spanish.contains("Apps más usadas"));
    }

    #[test]
    fn start_page_has_background_gear_and_applies_colors() {
        let plain = start_page_html(EngineId::Tor, Language::En, "", None);
        assert!(plain.contains("id=\"bgGear\""));
        assert!(plain.contains("id=\"bgPanel\""));
        assert!(plain.contains("bg-photo"));
        let color = start_page_html(EngineId::Tor, Language::Es, "color:#123abc", Some("Aviso"));
        assert!(color.contains("custom-color"));
        assert!(color.contains("background: #123abc !important"));
        assert!(color.contains("class=\"swatch active\" data-color=\"#123abc\"") == false);
        assert!(color.contains("class=\"toast\""));
        assert!(color.contains("Aviso"));
        assert!(color.contains("Elegir foto…"));
        // A missing image falls back to the default look without breaking.
        let missing = start_page_html(EngineId::Tor, Language::En, "image:does-not-exist.png", None);
        assert!(!missing.contains("<body class=\"custom-photo\""));
        assert!(!missing.contains("url(data:image/"));
    }
}
