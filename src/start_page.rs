use crate::base64;
use crate::config;
use crate::engines::EngineId;
use crate::i18n::Language;

/// Preset solid colors offered by the start page background panel (soft
/// pastels first, plus a few deep tones for dark setups).
const BG_COLORS: [&str; 10] = [
    "#e0f2fe", "#dbeafe", "#ede9fe", "#fce7f3", "#dcfce7", "#fef9c3", "#ffedd5", "#f8fafc",
    "#0f172a", "#1e293b",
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

/// True when a `#rrggbb` color is dark enough to need light text on top.
fn is_dark_color(color: &str) -> bool {
    let hex = color.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return false;
    }
    let channel = |range: std::ops::Range<usize>| {
        u8::from_str_radix(&hex[range], 16).unwrap_or(0) as f32 / 255.0
    };
    let r = channel(0..2);
    let g = channel(2..4);
    let b = channel(4..6);
    0.2126 * r + 0.7152 * g + 0.0722 * b < 0.45
}

/// A Bento widget is visible unless it was explicitly turned off. An empty
/// preference string means "all on"; `none` means "all off".
fn widget_on(prefs: &str, name: &str) -> bool {
    let prefs = prefs.trim();
    if prefs.is_empty() {
        return true;
    }
    if prefs.eq_ignore_ascii_case("none") {
        return false;
    }
    prefs.split(',').any(|part| part.trim().eq_ignore_ascii_case(name))
}

fn widget_attr(on: bool) -> &'static str {
    if on {
        ""
    } else {
        " hidden"
    }
}

fn widget_check(on: bool) -> &'static str {
    if on {
        " checked"
    } else {
        ""
    }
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
        <span class="appIcon" style="background:#ffffff;color:#4285f4;font-size:17px">G</span>
        <span class="appName">Google</span>
      </a>
      <a class="app" href="https://www.youtube.com/" aria-label="YouTube">
        <span class="appIcon" style="background:#ff0033;color:#ffffff">
          <svg viewBox="0 0 24 24" width="17" height="17" fill="currentColor"><path d="M8 5v14l11-7z"/></svg>
        </span>
        <span class="appName">YouTube</span>
      </a>
      <a class="app" href="https://mail.google.com/" aria-label="Gmail">
        <span class="appIcon" style="background:#ffffff;color:#ea4335">
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="2.5"/><path d="m3.5 7.5 8.5 6 8.5-6"/></svg>
        </span>
        <span class="appName">Gmail</span>
      </a>
      <a class="app" href="https://web.whatsapp.com/" aria-label="WhatsApp">
        <span class="appIcon" style="background:#25d366;color:#ffffff">
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M20.5 11.6a8.3 8.3 0 0 1-12.2 7.3L3.5 20.5l1.6-4.6A8.3 8.3 0 1 1 20.5 11.6Z"/><path d="M9 8.8c.3 2.9 2.3 4.9 5.2 5.2l.8-1.4-1.9-.9-.8.7a5.2 5.2 0 0 1-1.7-1.7l.7-.8-.9-1.9L9 8.8Z" fill="currentColor" stroke="none"/></svg>
        </span>
        <span class="appName">WhatsApp</span>
      </a>
      <a class="app" href="https://github.com/" aria-label="GitHub">
        <span class="appIcon" style="background:#161b22;color:#ffffff;border:1px solid rgba(15,23,42,.1)">
          <svg viewBox="0 0 16 16" width="17" height="17" fill="currentColor"><path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82a7.6 7.6 0 0 1 2-.27c.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.01 8.01 0 0 0 16 8c0-4.42-3.58-8-8-8z"/></svg>
        </span>
        <span class="appName">GitHub</span>
      </a>
      <a class="app" href="https://www.wikipedia.org/" aria-label="Wikipedia">
        <span class="appIcon" style="background:#ffffff;color:#111111;font-family:Georgia,'Times New Roman',serif;font-size:16px">W</span>
        <span class="appName">Wikipedia</span>
      </a>
      <a class="app" href="https://x.com/" aria-label="X">
        <span class="appIcon" style="background:#000000;color:#ffffff;font-size:16px">X</span>
        <span class="appName">X</span>
      </a>
      <a class="app" href="https://www.instagram.com/" aria-label="Instagram">
        <span class="appIcon" style="background:linear-gradient(45deg,#feda75,#fa7e1e 30%,#d62976 60%,#962fbf 80%,#4f5bd5);color:#ffffff">
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><rect x="3.5" y="3.5" width="17" height="17" rx="5"/><circle cx="12" cy="12" r="4"/><circle cx="17.2" cy="6.8" r="1.1" fill="currentColor" stroke="none"/></svg>
        </span>
        <span class="appName">Instagram</span>
      </a>
      <a class="app" href="https://www.netflix.com/" aria-label="Netflix">
        <span class="appIcon" style="background:#000000;color:#e50914;font-size:17px;letter-spacing:-1px">N</span>
        <span class="appName">Netflix</span>
      </a>
      <a class="app" href="https://open.spotify.com/" aria-label="Spotify">
        <span class="appIcon" style="background:#1db954;color:#ffffff">
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M7.2 9.3c3.4-1 7-.7 9.8 1"/><path d="M7.8 12.4c2.8-.8 5.8-.5 8.1.8"/><path d="M8.3 15.3c2.2-.6 4.6-.4 6.4.6"/></svg>
        </span>
        <span class="appName">Spotify</span>
      </a>
      <a class="app" href="https://discord.com/app" aria-label="Discord">
        <span class="appIcon" style="background:#5865f2;color:#ffffff">
          <svg viewBox="0 0 24 24" width="18" height="18" fill="currentColor"><path d="M19.6 5.2A16 16 0 0 0 15.6 4l-.5 1a12 12 0 0 0-6.2 0L8.4 4a16 16 0 0 0-4 1.2C1.9 9 1.3 12.8 1.6 16.5A16 16 0 0 0 6.5 19l1-1.6a10 10 0 0 1-1.6-.8l.4-.3a11.5 11.5 0 0 0 9.4 0l.4.3a10 10 0 0 1-1.6.8l1 1.6a16 16 0 0 0 4.9-2.5c.4-4.3-.7-8-2.8-11.3ZM8.8 14.5c-1 0-1.8-.9-1.8-2s.8-2 1.8-2 1.9.9 1.8 2c0 1.1-.8 2-1.8 2Zm6.4 0c-1 0-1.8-.9-1.8-2s.8-2 1.8-2 1.9.9 1.8 2c0 1.1-.8 2-1.8 2Z"/></svg>
        </span>
        <span class="appName">Discord</span>
      </a>
      <a class="app" href="https://www.facebook.com/" aria-label="Facebook">
        <span class="appIcon" style="background:#1877f2;color:#ffffff;font-size:18px">f</span>
        <span class="appName">Facebook</span>
      </a>
"#;

const TEMPLATE: &str = r##"<!doctype html>
<html lang="%%LANG%%">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>%%TITLE%%</title>
<style>
  :root {
    --ink: #E8EAED;
    --muted: #9AA0A6;
    --soft: #80868B;
    --line: rgba(232, 234, 237, .12);
    --glass: rgba(41, 42, 45, .72);
    --glass-strong: rgba(41, 42, 45, .94);
    --blue: #8AB4F8;
    --sky: #8AB4F8;
    --violet: #A8C7FA;
    --green: #81C995;
    --red: #F28B82;
    --accent: %%ACCENT%%;
    --accent-rgb: %%ACCENT_RGB%%;
    --shadow: 0 18px 40px -22px rgba(0, 0, 0, .65), 0 2px 10px rgba(0, 0, 0, .28);
    --shadow-strong: 0 26px 56px -24px rgba(0, 0, 0, .75), 0 4px 14px rgba(0, 0, 0, .35);
  }
  * { box-sizing: border-box; }
  html, body { min-height: 100%; margin: 0; }
  body {
    font-family: "Segoe UI Variable Display", "Segoe UI Variable Text", "Inter", "Segoe UI", system-ui, -apple-system, sans-serif;
    color: var(--ink);
    background-color: #202124;
    background-image:
      radial-gradient(1000px 640px at 50% 34%, rgba(41, 42, 45, .92) 0%, rgba(32, 33, 36, .65) 42%, rgba(32, 33, 36, 0) 76%),
      radial-gradient(900px 620px at 8% 8%, rgba(138, 180, 248, .10), transparent 65%),
      radial-gradient(900px 620px at 94% 12%, rgba(168, 199, 250, .08), transparent 65%),
      radial-gradient(820px 520px at 50% 108%, rgba(26, 115, 232, .10), transparent 72%),
      linear-gradient(180deg, #202124 0%, #1F2023 55%, #202124 100%);
    background-attachment: fixed;
    overflow-x: hidden;
    overflow-y: auto;
    -webkit-font-smoothing: antialiased;
  }
  body::before {
    content: ""; position: fixed; inset: 0; z-index: 0; pointer-events: none;
    background:
      radial-gradient(360px 360px at 18% 78%, rgba(138, 180, 248, .08), transparent 70%),
      radial-gradient(420px 420px at 84% 70%, rgba(168, 199, 250, .06), transparent 72%),
      radial-gradient(300px 300px at 62% 12%, rgba(138, 180, 248, .07), transparent 70%);
    filter: blur(6px);
  }
  body::after {
    content: ""; position: fixed; inset: 0; z-index: 0; pointer-events: none;
    background-image: radial-gradient(rgba(232, 234, 237, .07) 1px, transparent 1px);
    background-size: 30px 30px;
    -webkit-mask-image: radial-gradient(ellipse at 50% 35%, rgba(0, 0, 0, .5), transparent 70%);
    mask-image: radial-gradient(ellipse at 50% 35%, rgba(0, 0, 0, .5), transparent 70%);
  }
  %%EXTRA_CSS%%
  body.custom-color { background-image: none !important; }
  body.custom-color::before { opacity: .25; }
  body.custom-color::after { opacity: .06; }
  body.custom-photo {
    background-color: #0b0d10 !important;
    background-size: cover !important;
    background-position: center center !important;
    background-repeat: no-repeat !important;
    background-attachment: fixed !important;
  }
  body.custom-photo::before {
    background: linear-gradient(180deg, rgba(8, 10, 14, .50), rgba(8, 10, 14, .78));
    filter: none;
  }
  body.custom-photo::after { display: none; }

  /* Light custom backgrounds keep dark text on the page header. Cards stay dark. */
  body.custom-color:not(.dark-bg):not(.custom-photo) .hero h1 { color: #202124; }
  body.custom-color:not(.dark-bg):not(.custom-photo) .sub,
  body.custom-color:not(.dark-bg):not(.custom-photo) .hint,
  body.custom-color:not(.dark-bg):not(.custom-photo) .foot { color: #3C4043; }
  body.custom-color:not(.dark-bg):not(.custom-photo) .hint strong { color: #202124; }
  body.custom-color:not(.dark-bg):not(.custom-photo) kbd { color: #3C4043; border-color: rgba(32, 33, 36, .22); background: rgba(255, 255, 255, .55); }
  body.dark-bg, body.custom-photo { color: #E8EAED; }
  body.dark-bg .hero h1, body.custom-photo .hero h1 { color: #FFFFFF; }
  body.dark-bg .hero h1 span, body.custom-photo .hero h1 span {
    background: linear-gradient(100deg, #8AB4F8 0%, #A8C7FA 50%, #D7AEFB 100%);
    -webkit-background-clip: text; background-clip: text; color: transparent;
  }
  body.dark-bg .sub, body.custom-photo .sub { color: #BDC1C6; }
  body.dark-bg .hint, body.custom-photo .hint { color: #BDC1C6; }
  body.dark-bg .hint strong, body.custom-photo .hint strong { color: #FFFFFF; }

  .wrap {
    position: relative; z-index: 2;
    min-height: 100vh; max-width: 1320px; margin: 0 auto;
    padding: 14px 84px 10px;
    display: flex; flex-direction: column; gap: 8px;
  }
  .hero {
    flex: 1 1 auto;
    display: flex; flex-direction: column; align-items: center; justify-content: center;
    text-align: center; padding: 2px 0 0;
  }
  .eyebrow {
    margin: 0 0 10px; padding: 5px 12px 5px 9px;
    display: inline-flex; align-items: center; gap: 6px;
    white-space: nowrap; flex: 0 0 auto;
    font-size: 11px; font-weight: 700; letter-spacing: .03em;
    color: #8AB4F8; background: rgba(41, 42, 45, .85);
    border: 1px solid #3C4043; border-radius: 999px;
    box-shadow: 0 8px 20px -12px rgba(0, 0, 0, .7), inset 0 1px 0 rgba(255, 255, 255, .05);
    backdrop-filter: blur(16px); -webkit-backdrop-filter: blur(16px);
  }
  .eyebrow .spark { color: #8AB4F8; display: grid; place-items: center; }
  h1 {
    margin: 0; font-size: clamp(32px, 3.6vw, 50px); line-height: 1.03; letter-spacing: -0.045em;
    font-weight: 700; color: var(--ink);
  }
  h1 span {
    background: linear-gradient(100deg, #8AB4F8 0%, #A8C7FA 46%, #D7AEFB 100%);
    -webkit-background-clip: text; background-clip: text; color: transparent;
  }
  .sub {
    margin: 8px 0 0; max-width: 680px; color: var(--muted);
    font-size: 14px; line-height: 1.45;
  }
  form.ask {
    width: min(690px, 100%); height: 54px; margin-top: 15px;
    display: flex; align-items: center; gap: 10px;
    padding: 0 9px 0 12px;
    background: #292A2D;
    border: 1px solid #3C4043;
    border-radius: 30px;
    box-shadow: var(--shadow-strong), inset 0 1px 0 rgba(255, 255, 255, .04);
    backdrop-filter: blur(24px) saturate(1.2); -webkit-backdrop-filter: blur(24px) saturate(1.2);
    transition: border-color .18s ease, box-shadow .18s ease, transform .18s ease;
  }
  form.ask:focus-within {
    border-color: rgba(138, 180, 248, .78);
    box-shadow: 0 0 0 4px rgba(138, 180, 248, .14), var(--shadow-strong);
    transform: translateY(-1px);
  }
  .engineIcon {
    width: 34px; height: 34px; flex: 0 0 34px; border-radius: 50%;
    display: grid; place-items: center; color: var(--blue);
    background: #202124;
    border: 1px solid #3C4043;
  }
  #q {
    flex: 1; min-width: 0; height: 100%; border: 0; outline: 0; background: transparent;
    color: var(--ink); font: inherit; font-size: 16px; letter-spacing: -0.01em;
  }
  #q::placeholder { color: var(--soft); }
  form.ask button[type=submit] {
    width: 38px; height: 38px; flex: 0 0 38px; border: 0; border-radius: 50%;
    display: grid; place-items: center; cursor: pointer; color: #202124;
    background: #8AB4F8;
    box-shadow: 0 8px 18px -8px rgba(0, 0, 0, .7), inset 0 1px 0 rgba(255, 255, 255, .25);
    transition: transform .15s ease, background .15s ease;
  }
  form.ask button[type=submit]:hover { background: #A8C7FA; transform: translateY(-1px); }
  form.ask button[type=submit]:active { transform: scale(.96); }

  .engines { display: flex; gap: 8px; margin-top: 10px; flex-wrap: wrap; justify-content: center; }
  .chip {
    display: inline-flex; align-items: center; gap: 7px; cursor: pointer;
    padding: 6px 12px 6px 9px; border-radius: 999px;
    border: 1px solid #3C4043; background: rgba(41, 42, 45, .82);
    color: #BDC1C6; font: inherit; font-size: 12px; font-weight: 600; letter-spacing: -0.01em;
    box-shadow: 0 8px 18px -14px rgba(0, 0, 0, .7);
    backdrop-filter: blur(14px); -webkit-backdrop-filter: blur(14px);
    transition: all .16s ease;
  }
  .chip .dot { width: 15px; height: 15px; display: grid; place-items: center; color: var(--accent); }
  .chip small { font-size: 11px; font-weight: 500; color: var(--soft); margin-left: 1px; }
  .chip:hover { background: #35363A; color: var(--ink); transform: translateY(-1px); }
  .chip.active {
    color: #E8EAED; border-color: rgba(var(--accent-rgb), .62);
    background: #35363A;
    box-shadow: 0 10px 22px -14px rgba(0, 0, 0, .8), inset 0 0 0 1px rgba(var(--accent-rgb), .14);
  }
  .chip.active small { color: #BDC1C6; }
  .hint { margin: 7px 0 0; font-size: 11.5px; color: var(--muted); }
  .hint strong { color: #BDC1C6; font-weight: 600; }
  .hint .sep { opacity: .5; margin: 0 4px; }

  /* Bento widgets: quick access, quick note and privacy. */
  .bentoArea { width: 100%; max-width: 980px; margin: 0 auto; }
  .bento {
    display: grid; grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px; align-items: stretch;
  }
  .card {
    position: relative; display: flex; flex-direction: column;
    min-height: 170px; padding: 13px 14px 12px;
    border-radius: 16px;
    background: var(--glass-strong);
    border: 1px solid #3C4043;
    box-shadow: var(--shadow);
    backdrop-filter: blur(22px) saturate(1.15); -webkit-backdrop-filter: blur(22px) saturate(1.15);
    text-align: left; color: var(--ink);
    transition: transform .18s ease, box-shadow .18s ease, border-color .18s ease;
  }
  .card:hover {
    transform: translateY(-2px);
    border-color: #5F6368;
    box-shadow: 0 24px 46px -22px rgba(0, 0, 0, .8), 0 3px 12px rgba(0, 0, 0, .35);
  }
  .card[hidden] { display: none; }
  .cardHead {
    display: flex; align-items: center; justify-content: space-between; gap: 8px;
    margin-bottom: 9px; min-height: 22px;
  }
  .cardTitle {
    display: inline-flex; align-items: center; gap: 6px;
    font-size: 11px; font-weight: 700; letter-spacing: .085em; text-transform: uppercase;
    color: var(--muted); white-space: nowrap;
  }
  .cardTitle svg { flex: 0 0 auto; color: #BDC1C6; }
  .cardMeta { font-size: 10.5px; font-weight: 600; color: var(--soft); }

  .appsCard { background: rgba(41, 42, 45, .94); }
  .appsGrid { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 3px 4px; flex: 1; align-content: start; }
  .app {
    display: flex; flex-direction: column; align-items: center; gap: 3px;
    padding: 4px 2px 3px; border-radius: 10px;
    color: #BDC1C6; text-decoration: none;
    font-size: 9.5px; font-weight: 600; letter-spacing: -0.01em;
    transition: background .15s ease, transform .15s ease, color .15s ease;
  }
  .app:hover { background: #35363A; color: var(--ink); transform: translateY(-1px); box-shadow: 0 8px 16px -12px rgba(0, 0, 0, .7); }
  .app:focus-visible { outline: 2px solid var(--blue); outline-offset: 1px; }
  .appIcon {
    width: 27px; height: 27px; border-radius: 8px;
    display: grid; place-items: center; font-weight: 800; line-height: 1;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, .18), 0 4px 10px -5px rgba(0, 0, 0, .65);
  }
  .appName { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  /* Quick note: warm dark card. */
  .noteCard {
    background: #3A3323;
    border-color: rgba(250, 204, 21, .28);
    box-shadow: 0 18px 36px -22px rgba(0, 0, 0, .75), 0 2px 10px rgba(0, 0, 0, .28);
  }
  .noteCard:hover {
    border-color: rgba(250, 204, 21, .45);
    box-shadow: 0 24px 44px -22px rgba(0, 0, 0, .8), 0 3px 12px rgba(0, 0, 0, .32);
  }
  .noteCard .cardTitle { color: #E8C56A; }
  .noteCard .cardTitle svg { color: #E8C56A; }
  .noteState { font-size: 10.5px; font-weight: 600; color: #E8C56A; min-height: 14px; }
  #noteInput {
    flex: 1; width: 100%; min-height: 78px; resize: none;
    border: 0; outline: 0; background: transparent;
    color: #F5E7C2; font: inherit; font-size: 13.5px; line-height: 1.5;
    padding: 0; margin: 0;
  }
  #noteInput::placeholder { color: #C9B47A; opacity: .72; }
  #noteInput:focus-visible { outline: none; }
  .noteCard:focus-within { box-shadow: 0 0 0 3px rgba(250, 204, 21, .20), 0 20px 38px -22px rgba(0, 0, 0, .75); }

  .privacyCard { overflow: hidden; }
  .logoMini {
    width: 26px; height: 26px; border-radius: 8px; display: grid; place-items: center;
    background: linear-gradient(140deg, #F59E0B 0%, #EA580C 55%, #DC2626 100%);
    color: #fff; font-weight: 800; font-size: 13px; letter-spacing: -0.02em;
    box-shadow: 0 6px 14px -6px rgba(0, 0, 0, .7), inset 0 1px 0 rgba(255, 255, 255, .3);
  }
  .blockedRow { display: flex; align-items: center; gap: 10px; margin-top: 2px; }
  .blockedNum {
    font-size: 42px; font-weight: 700; letter-spacing: -0.055em; line-height: 1;
    font-variant-numeric: tabular-nums;
    background: linear-gradient(120deg, #E8EAED 15%, #8AB4F8 95%);
    -webkit-background-clip: text; background-clip: text; color: transparent;
  }
  .blockedLabel { font-size: 11.5px; line-height: 1.3; color: var(--muted); font-weight: 600; max-width: 120px; }
  .shieldPill {
    margin-top: auto; align-self: flex-start;
    display: inline-flex; align-items: center; gap: 6px;
    height: 24px; padding: 0 9px; border-radius: 999px;
    font-size: 10.5px; font-weight: 700; letter-spacing: .01em;
    background: rgba(129, 201, 149, .14); color: #81C995; border: 1px solid rgba(129, 201, 149, .28);
  }
  .shieldPill.off { background: #35363A; color: #9AA0A6; border-color: #3C4043; }

  /* Edit widgets */
  .widgetBar { position: relative; display: flex; justify-content: center; margin-top: 8px; }
  .editWidgets {
    display: inline-flex; align-items: center; gap: 6px;
    height: 32px; padding: 0 15px; border-radius: 999px;
    border: 1px solid #3C4043;
    background: rgba(41, 42, 45, .84); color: #BDC1C6;
    font: inherit; font-size: 12px; font-weight: 600; cursor: pointer;
    box-shadow: 0 10px 24px -16px rgba(0, 0, 0, .7);
    backdrop-filter: blur(16px); -webkit-backdrop-filter: blur(16px);
    transition: all .16s ease;
  }
  .editWidgets:hover, .editWidgets[aria-expanded="true"] {
    background: #35363A; color: var(--ink);
    border-color: rgba(138, 180, 248, .55); box-shadow: 0 12px 26px -14px rgba(0, 0, 0, .8);
  }
  .editWidgets:focus-visible { outline: 2px solid var(--blue); outline-offset: 2px; }
  .widgetMenu {
    position: absolute; bottom: 44px; left: 50%; transform: translateX(-50%) translateY(4px);
    width: 240px; padding: 12px; border-radius: 16px; z-index: 30;
    background: #292A2D; border: 1px solid #3C4043;
    box-shadow: 0 24px 56px -20px rgba(0, 0, 0, .8), 0 4px 14px rgba(0, 0, 0, .35);
    backdrop-filter: blur(24px); -webkit-backdrop-filter: blur(24px);
    opacity: 0; pointer-events: none; transition: opacity .16s ease, transform .16s ease;
  }
  .widgetMenu.open { opacity: 1; pointer-events: auto; transform: translateX(-50%) translateY(0); }
  .wmTitle { font-size: 11px; font-weight: 700; letter-spacing: .08em; text-transform: uppercase; color: var(--muted); margin: 2px 4px 8px; }
  .widgetMenu label {
    display: flex; align-items: center; gap: 9px; padding: 8px 8px; border-radius: 10px;
    font-size: 13px; font-weight: 600; color: #BDC1C6; cursor: pointer;
  }
  .widgetMenu label:hover { background: #35363A; color: var(--ink); }
  .widgetMenu input[type=checkbox] { width: 16px; height: 16px; accent-color: #8AB4F8; cursor: pointer; }
  .wmReset {
    width: 100%; height: 32px; margin-top: 8px; border-radius: 10px; cursor: pointer;
    border: 1px solid var(--line); background: #202124; color: #BDC1C6;
    font: inherit; font-size: 12px; font-weight: 600;
  }
  .wmReset:hover { background: #35363A; color: var(--ink); border-color: rgba(138, 180, 248, .55); }

  /* Footer shortcuts */
  .foot {
    display: flex; align-items: center; justify-content: space-between; gap: 14px;
    color: var(--muted); font-size: 10.5px; padding-top: 0; min-height: 16px;
  }
  .keys { display: flex; align-items: center; gap: 14px; flex-wrap: wrap; }
  .keys span { display: inline-flex; align-items: center; gap: 5px; }
  kbd {
    font: inherit; font-size: 9.5px; font-weight: 700; color: #BDC1C6;
    padding: 2px 5px; border-radius: 5px; border: 1px solid #3C4043;
    background: #292A2D; box-shadow: 0 1px 0 rgba(0, 0, 0, .35);
  }
  .status { display: inline-flex; align-items: center; gap: 6px; white-space: nowrap; }
  .pulse { width: 6px; height: 6px; border-radius: 999px; background: #81C995; box-shadow: 0 0 0 3px rgba(129, 201, 149, .16); }

  /* Floating settings rail (bottom-left) */
  .rail {
    position: fixed; left: 18px; bottom: 22px; z-index: 35;
    display: flex; flex-direction: column; align-items: center; gap: 6px;
    padding: 7px; border-radius: 24px;
    background: rgba(41, 42, 45, .88);
    border: 1px solid #3C4043;
    box-shadow: 0 18px 36px -18px rgba(0, 0, 0, .8), 0 2px 10px rgba(0, 0, 0, .35);
    backdrop-filter: blur(22px) saturate(1.15); -webkit-backdrop-filter: blur(22px) saturate(1.15);
  }
  .railBtn {
    position: relative; width: 38px; height: 38px; border-radius: 50%;
    border: 0; background: transparent; color: #BDC1C6;
    display: grid; place-items: center; cursor: pointer;
    transition: background .15s ease, color .15s ease, box-shadow .15s ease, transform .15s ease;
  }
  .railBtn:hover { background: #35363A; color: var(--ink); box-shadow: 0 6px 14px -8px rgba(0, 0, 0, .7); transform: translateY(-1px); }
  .railBtn:focus-visible { outline: 2px solid var(--blue); outline-offset: 2px; }

  /* Background panel and toast */
  .bgPanel {
    position: fixed; top: 18px; right: 18px; z-index: 40; width: 292px;
    padding: 16px; border-radius: 18px;
    background: #292A2D; border: 1px solid #3C4043;
    box-shadow: 0 26px 60px -24px rgba(0, 0, 0, .85), 0 4px 14px rgba(0, 0, 0, .35);
    backdrop-filter: blur(24px); -webkit-backdrop-filter: blur(24px);
    display: none; color: var(--ink); text-align: left;
  }
  .bgPanel.open { display: block; }
  .bgPanel h3 { margin: 0 0 12px; font-size: 14px; font-weight: 700; display: flex; align-items: center; justify-content: space-between; color: var(--ink); }
  .bgPanel h3 button {
    width: 26px; height: 26px; border: 0; border-radius: 8px; background: transparent;
    color: #9AA0A6; cursor: pointer; display: grid; place-items: center;
  }
  .bgPanel h3 button:hover { background: #35363A; color: var(--ink); }
  .bgLabel { margin: 12px 0 8px; font-size: 10.5px; font-weight: 700; letter-spacing: .09em; text-transform: uppercase; color: var(--muted); }
  .swatches { display: grid; grid-template-columns: repeat(5, 1fr); gap: 8px; }
  .swatch {
    width: 100%; aspect-ratio: 1; border-radius: 10px; cursor: pointer;
    border: 2px solid rgba(232, 234, 237, .16); padding: 0;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, .25);
    transition: transform .12s ease, border-color .12s ease;
  }
  .swatch:hover { transform: scale(1.07); border-color: rgba(138, 180, 248, .8); }
  .swatch.active { border-color: #8AB4F8; box-shadow: 0 0 0 2px rgba(138, 180, 248, .25); }
  .bgCustom { display: flex; align-items: center; gap: 8px; margin-top: 10px; }
  .bgCustom input[type=color] {
    width: 40px; height: 32px; padding: 0; border: 1px solid #3C4043;
    border-radius: 8px; background: #202124; cursor: pointer;
  }
  .bgCustom span { font-size: 12.5px; color: var(--muted); }
  .bgRow { display: flex; gap: 8px; margin-top: 10px; }
  .bgBtn {
    flex: 1; height: 38px; border-radius: 11px; cursor: pointer;
    border: 1px solid #3C4043; background: #202124; color: #BDC1C6;
    font: inherit; font-size: 12.5px; font-weight: 600;
    display: inline-flex; align-items: center; justify-content: center; gap: 7px;
    transition: border-color .15s ease, background .15s ease, color .15s ease;
  }
  .bgBtn:hover { border-color: rgba(138, 180, 248, .55); background: #35363A; color: var(--ink); }
  .bgBtn:focus-visible { outline: 2px solid var(--blue); outline-offset: 2px; }
  .toast {
    position: fixed; left: 50%; bottom: 26px; transform: translateX(-50%); z-index: 50;
    padding: 10px 16px; border-radius: 999px;
    background: #3C4043; border: 1px solid #5F6368;
    color: #E8EAED; font-size: 12.5px; font-weight: 600;
    box-shadow: 0 18px 40px -16px rgba(0, 0, 0, .8);
    backdrop-filter: blur(18px); -webkit-backdrop-filter: blur(18px);
  }

  @media (max-width: 1080px) {
    .wrap { padding: 18px 72px 10px; }
    .bento { gap: 10px; }
    .card { padding: 13px 12px 12px; min-height: 168px; }
    .blockedNum { font-size: 36px; }
    .appsGrid { gap: 3px 2px; }
    .app { padding: 5px 1px 4px; }
    .appIcon { width: 26px; height: 26px; border-radius: 8px; }
    .keys span:nth-child(n+3) { display: none; }
  }
  @media (max-width: 760px) {
    .wrap { padding: 18px 18px 14px 70px; }
    .bento { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .foot { display: none; }
    .sub { font-size: 14px; }
    form.ask { height: 54px; border-radius: 27px; }
    #q { font-size: 15px; }
    .chip small { display: none; }
  }
  @media (max-width: 460px) {
    .wrap { padding: 14px 12px 12px; }
    .rail { left: 8px; bottom: 12px; }
    .bento { grid-template-columns: 1fr; }
    .bgPanel { left: 10px; right: 10px; width: auto; }
  }
  @media (max-height: 660px) and (min-width: 761px) {
    .wrap { padding-top: 12px; gap: 8px; }
    .eyebrow { margin-bottom: 8px; padding: 5px 12px; }
    h1 { font-size: clamp(30px, 3.8vw, 44px); }
    .sub { margin-top: 8px; font-size: 13.5px; }
    form.ask { margin-top: 14px; height: 52px; }
    .engines { margin-top: 10px; }
    .hint { display: none; }
    .card { min-height: 158px; padding: 11px 11px 10px; }
    .app { padding: 3px 1px; gap: 3px; }
    .appIcon { width: 24px; height: 24px; border-radius: 7px; }
    .appName { font-size: 9px; }
    #noteInput { min-height: 78px; font-size: 13px; }
    .blockedNum { font-size: 32px; }
    .widgetBar { margin-top: 8px; }
    .foot { display: none; }
  }
  @media (prefers-reduced-motion: reduce) {
    *, *::before, *::after { transition: none !important; animation: none !important; }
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

<aside class="rail" aria-label="%%RAIL_LABEL%%">
  <button type="button" class="railBtn" id="bgGear" aria-label="%%BG_GEAR%%" title="%%BG_GEAR%%">
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h10M18 7h2M4 17h2M10 17h10"/><circle cx="16" cy="7" r="2.2"/><circle cx="8" cy="17" r="2.2"/></svg>
  </button>
</aside>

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
  <div class="bgRow">
    <button type="button" class="bgBtn" id="openSettings">%%OPEN_SETTINGS%%</button>
  </div>
</aside>

<main class="wrap">
  <section class="hero">
    <p class="eyebrow">
      <span class="spark" aria-hidden="true">
        <svg width="13" height="13" viewBox="0 0 24 24" fill="currentColor"><path d="M12 2.5c.5 4.8 2.7 7 7.5 7.5-4.8.5-7 2.7-7.5 7.5-.5-4.8-2.7-7-7.5-7.5 4.8-.5 7-2.7 7.5-7.5Zm6.6 11.7c.2 2.1 1.1 3 3.2 3.2-2.1.2-3 1.1-3.2 3.2-.2-2.1-1.1-3-3.2-3.2 2.1-.2 3-1.1 3.2-3.2Z"/></svg>
      </span>
      %%EYEBROW%%
    </p>
    <h1>%%HEADLINE_1%%<br><span>%%HEADLINE_2%%</span></h1>
    <p class="sub">%%SUB%%</p>

    <form id="search" class="ask" autocomplete="off">
      <span class="engineIcon" id="engineIcon">%%ICON_LARGE%%</span>
      <input id="q" type="text" placeholder="%%PLACEHOLDER%%" spellcheck="false" autocapitalize="off" aria-label="%%SEARCH%%">
      <button type="submit" aria-label="%%SEARCH%%" title="%%SEARCH%%">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14M13 6l6 6-6 6"/></svg>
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
    <p class="hint">%%SEARCHING_WITH%% <strong>%%ENGINE_NAME%%</strong> <span class="sep">·</span> %%ENGINE_PROVIDER%% <span class="sep">·</span> %%CHANGE_HINT%%</p>
  </section>

  <section class="bentoArea" aria-label="%%EDIT_WIDGETS%%">
    <div class="bento" id="bento">
      <article class="card appsCard" data-widget="apps"%%WIDGET_APPS_ATTR%%>
        <header class="cardHead">
          <span class="cardTitle">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="3.5" width="7" height="7" rx="2"/><rect x="13.5" y="3.5" width="7" height="7" rx="2"/><rect x="3.5" y="13.5" width="7" height="7" rx="2"/><rect x="13.5" y="13.5" width="7" height="7" rx="2"/></svg>
            %%APPS_TITLE%%
          </span>
          <span class="cardMeta">12</span>
        </header>
        <div class="appsGrid">%%APPS%%        </div>
      </article>

      <article class="card noteCard" data-widget="note"%%WIDGET_NOTE_ATTR%%>
        <header class="cardHead">
          <span class="cardTitle">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M5 4.5h14a1.5 1.5 0 0 1 1.5 1.5v9.5L15 21H5A1.5 1.5 0 0 1 3.5 19.5V6A1.5 1.5 0 0 1 5 4.5Z"/><path d="M15 21v-5.5h5.5"/><path d="M7.5 9h8M7.5 12.5h5"/></svg>
            %%NOTE_TITLE%%
          </span>
          <span class="noteState" id="noteState" aria-live="polite"></span>
        </header>
        <textarea id="noteInput" placeholder="%%NOTE_PLACEHOLDER%%" maxlength="1500" spellcheck="false" aria-label="%%NOTE_TITLE%%">%%NOTE%%</textarea>
      </article>

      <article class="card privacyCard" data-widget="privacy"%%WIDGET_PRIVACY_ATTR%%>
        <header class="cardHead">
          <span class="cardTitle">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3 19 6v5.6c0 4.2-2.8 7.3-7 9.4-4.2-2.1-7-5.2-7-9.4V6l7-3Z"/><path d="m9 12 2.1 2.1L15.2 10"/></svg>
            %%PRIVACY_TITLE%%
          </span>
          <span class="logoMini" aria-hidden="true">N</span>
        </header>
        <div class="blockedRow">
          <span class="blockedNum" id="blockedNum">%%BLOCKED%%</span>
          <span class="blockedLabel">%%BLOCKED_LABEL%%</span>
        </div>
        <span class="shieldPill %%PROTECT_CLASS%%">
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3 19 6v5.6c0 4.2-2.8 7.3-7 9.4-4.2-2.1-7-5.2-7-9.4V6l7-3Z"/></svg>
          %%PROTECT_TEXT%%
        </span>
      </article>
    </div>

    <div class="widgetBar">
      <button type="button" class="editWidgets" id="editWidgets" aria-expanded="false" aria-controls="widgetMenu">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h10M18 7h2M4 17h2M10 17h10"/><circle cx="16" cy="7" r="2.2"/><circle cx="8" cy="17" r="2.2"/></svg>
        %%EDIT_WIDGETS%%
      </button>
      <div class="widgetMenu" id="widgetMenu" role="dialog" aria-label="%%EDIT_WIDGETS%%">
        <div class="wmTitle">%%EDIT_WIDGETS%%</div>
        <label><input type="checkbox" data-widget-toggle="apps"%%CHECK_APPS%%> %%WIDGET_APPS%%</label>
        <label><input type="checkbox" data-widget-toggle="note"%%CHECK_NOTE%%> %%WIDGET_NOTE%%</label>
        <label><input type="checkbox" data-widget-toggle="privacy"%%CHECK_PRIVACY%%> %%WIDGET_PRIVACY%%</label>
        <button type="button" class="wmReset" id="widgetsReset">%%WIDGETS_RESET%%</button>
      </div>
    </div>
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
(function () {
  'use strict';
  var ENGINE = {
    template: "%%TEMPLATE%%",
    name: "%%ENGINE_NAME%%",
    provider: "%%ENGINE_PROVIDER%%"
  };
  function ipc(message) { try { window.__nucleoIpc(message); } catch (_) {} }

  // ── Background, engine and settings panel ────────────────────────────────
  var bgPanel = document.getElementById('bgPanel');
  var bgGear = document.getElementById('bgGear');
  var widgetMenu = document.getElementById('widgetMenu');
  var editWidgets = document.getElementById('editWidgets');

  function closePopovers(except) {
    [bgPanel, widgetMenu].forEach(function (el) {
      if (el && el !== except) {
        el.classList.remove('open');
        if (el === widgetMenu) editWidgets.setAttribute('aria-expanded', 'false');
      }
    });
  }
  function togglePanel(el) {
    if (!el) return;
    var open = !el.classList.contains('open');
    closePopovers(el);
    el.classList.toggle('open', open);
    if (el === widgetMenu) editWidgets.setAttribute('aria-expanded', open ? 'true' : 'false');
  }
  if (bgGear) bgGear.addEventListener('click', function (event) { event.stopPropagation(); closePopovers(bgPanel); togglePanel(bgPanel); });
  [bgPanel, widgetMenu].forEach(function (el) {
    if (el) el.addEventListener('click', function (event) { event.stopPropagation(); });
  });
  document.addEventListener('click', function () { closePopovers(null); });
  document.addEventListener('keydown', function (event) {
    if (event.key === 'Escape') closePopovers(null);
  });
  var bgClose = document.getElementById('bgClose');
  if (bgClose) bgClose.addEventListener('click', function () { bgPanel.classList.remove('open'); });
  document.querySelectorAll('.swatch').forEach(function (swatch) {
    swatch.addEventListener('click', function () {
      ipc('bg-color:' + swatch.dataset.color);
    });
  });
  var customColor = document.getElementById('bgCustomColor');
  if (customColor) customColor.addEventListener('change', function () {
    ipc('bg-color:' + customColor.value);
  });
  var bgPhoto = document.getElementById('bgPhoto');
  if (bgPhoto) bgPhoto.addEventListener('click', function () { ipc('bg-photo'); });
  var bgReset = document.getElementById('bgReset');
  if (bgReset) bgReset.addEventListener('click', function () { ipc('bg-reset'); });
  var openSettings = document.getElementById('openSettings');
  if (openSettings) openSettings.addEventListener('click', function () { ipc('settings'); });

  // ── Search / AI prompt ───────────────────────────────────────────────────
  var form = document.getElementById('search');
  var input = document.getElementById('q');
  form.addEventListener('submit', function (event) {
    event.preventDefault();
    var query = input.value.trim();
    if (!query) { input.focus(); return; }
    window.location.href = ENGINE.template.replace('{query}', encodeURIComponent(query));
  });
  document.querySelectorAll('.chip[data-engine]').forEach(function (chip) {
    chip.addEventListener('click', function () { ipc('engine:' + chip.dataset.engine); });
  });
  window.addEventListener('keydown', function (event) {
    if (event.key === '/' && document.activeElement !== input && !event.ctrlKey && !event.metaKey && !event.altKey) {
      event.preventDefault();
      input.focus();
    }
  });

  // ── Quick note widget (saved by Núcleo in quick_note.txt) ───────────────
  var noteInput = document.getElementById('noteInput');
  var noteState = document.getElementById('noteState');
  var NOTE_SAVED = "%%NOTE_SAVED%%";
  if (noteInput) {
    var noteTimer = null;
    noteInput.addEventListener('input', function () {
      if (noteState) noteState.textContent = '…';
      if (noteTimer) clearTimeout(noteTimer);
      noteTimer = setTimeout(function () {
        ipc('note:' + noteInput.value);
        if (noteState) noteState.textContent = NOTE_SAVED;
      }, 350);
    });
    noteInput.addEventListener('blur', function () {
      if (noteTimer) { clearTimeout(noteTimer); noteTimer = null; }
      ipc('note:' + noteInput.value);
      if (noteState && noteInput.value.trim()) noteState.textContent = NOTE_SAVED;
    });
  }

  // ── Edit widgets menu ────────────────────────────────────────────────────
  var WIDGET_IDS = ['apps', 'note', 'privacy'];
  function widgetCards() { return document.querySelectorAll('[data-widget]'); }
  function applyWidgets() {
    document.querySelectorAll('[data-widget-toggle]').forEach(function (box) {
      var name = box.dataset.widgetToggle;
      var card = document.querySelector('[data-widget="' + name + '"]');
      if (card) card.hidden = !box.checked;
    });
  }
  function widgetValue() {
    var enabled = [];
    document.querySelectorAll('[data-widget-toggle]').forEach(function (box) {
      if (box.checked) enabled.push(box.dataset.widgetToggle);
    });
    return enabled.length ? enabled.join(',') : 'none';
  }
  if (editWidgets) {
    editWidgets.addEventListener('click', function (event) {
      event.stopPropagation();
      var open = !widgetMenu.classList.contains('open');
      closePopovers(null);
      widgetMenu.classList.toggle('open', open);
      editWidgets.setAttribute('aria-expanded', open ? 'true' : 'false');
    });
  }
  document.querySelectorAll('[data-widget-toggle]').forEach(function (box) {
    box.addEventListener('change', function () {
      applyWidgets();
      ipc('widgets:' + widgetValue());
    });
  });
  var widgetsReset = document.getElementById('widgetsReset');
  if (widgetsReset) widgetsReset.addEventListener('click', function () {
    document.querySelectorAll('[data-widget-toggle]').forEach(function (box) { box.checked = true; });
    applyWidgets();
    ipc('widgets:' + WIDGET_IDS.join(','));
  });
  applyWidgets();

  // Toast
  var toast = document.getElementById('bgToast');
  if (toast) setTimeout(function () { toast.remove(); }, 5200);
})();
</script>
</body>
</html>
"##;

/// Local, zero-network start page. It is generated in Rust and embedded with
/// `WebViewBuilder::with_html`, so a new tab paints immediately even offline.
pub fn start_page_html(
    engine: EngineId,
    language: Language,
    background: &str,
    notice: Option<&str>,
    blocked: u64,
    adblock_on: bool,
    quick_note: &str,
    widget_prefs: &str,
) -> String {
    let (r, g, b) = engine.accent_rgb();
    let tor_icon = engine_icon_svg(EngineId::Tor)
        .replace("width=\"16\" height=\"16\"", "width=\"17\" height=\"17\"");
    let chrono_icon = engine_icon_svg(EngineId::Chrononium)
        .replace("width=\"16\" height=\"16\"", "width=\"17\" height=\"17\"");
    let large_icon = engine_icon_svg(engine)
        .replace("width=\"16\" height=\"16\"", "width=\"19\" height=\"19\"");

    let mut body_class = String::new();
    let mut extra_css = String::new();
    let mut custom_value = "#e0f2fe".to_string();
    if let Some(color) = background.strip_prefix("color:") {
        body_class = "custom-color".to_string();
        if is_dark_color(color) {
            body_class.push_str(" dark-bg");
        }
        extra_css = format!("body {{ background: {color} !important; }}");
        custom_value = color.to_string();
    } else if let Some(name) = background.strip_prefix("image:") {
        if let Some((mime, encoded)) = load_background_image(name) {
            body_class = "custom-photo".to_string();
            extra_css = format!(
                "body {{ background-image: url(data:{mime};base64,{encoded}) !important; }}"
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
    let protect_class = if adblock_on { "" } else { "off" };
    let protect_text = if adblock_on {
        language.start_protection_on()
    } else {
        language.start_protection_off()
    };
    let widgets = |name: &str| widget_on(widget_prefs, name);

    TEMPLATE
        .replace("%%EXTRA_CSS%%", &extra_css)
        .replace("%%BODY_CLASS%%", &body_class)
        .replace("%%TOAST%%", &toast)
        .replace("%%RAIL_LABEL%%", &escape_html(language.start_rail_label()))
        .replace("%%BG_GEAR%%", &escape_html(language.start_gear()))
        .replace("%%BG_TITLE%%", &escape_html(language.start_bg_title()))
        .replace("%%BG_CLOSE%%", &escape_html(language.start_bg_close()))
        .replace("%%BG_COLORS%%", &escape_html(language.start_bg_colors()))
        .replace("%%BG_CUSTOM%%", &escape_html(language.start_bg_custom()))
        .replace("%%BG_CUSTOM_VALUE%%", &custom_value)
        .replace("%%BG_PHOTO%%", &escape_html(language.start_bg_photo()))
        .replace("%%BG_RESET%%", &escape_html(language.start_bg_reset()))
        .replace("%%OPEN_SETTINGS%%", &escape_html(language.start_open_settings()))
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
        .replace("%%WIDGET_APPS_ATTR%%", widget_attr(widgets("apps")))
        .replace("%%WIDGET_NOTE_ATTR%%", widget_attr(widgets("note")))
        .replace("%%WIDGET_PRIVACY_ATTR%%", widget_attr(widgets("privacy")))
        .replace("%%CHECK_APPS%%", widget_check(widgets("apps")))
        .replace("%%CHECK_NOTE%%", widget_check(widgets("note")))
        .replace("%%CHECK_PRIVACY%%", widget_check(widgets("privacy")))
        .replace("%%NOTE_TITLE%%", &escape_html(language.start_note_title()))
        .replace(
            "%%NOTE_PLACEHOLDER%%",
            &escape_html(language.start_note_placeholder()),
        )
        .replace("%%NOTE_SAVED%%", &escape_html(language.start_note_saved()))
        .replace("%%NOTE%%", &escape_html(quick_note))
        .replace("%%PRIVACY_TITLE%%", &escape_html(language.start_privacy_title()))
        .replace("%%BLOCKED_LABEL%%", &escape_html(language.start_blocked_label()))
        .replace("%%BLOCKED%%", &blocked.to_string())
        .replace("%%PROTECT_CLASS%%", protect_class)
        .replace("%%PROTECT_TEXT%%", &escape_html(protect_text))
        .replace("%%EDIT_WIDGETS%%", &escape_html(language.start_edit_widgets()))
        .replace("%%WIDGETS_RESET%%", &escape_html(language.start_widgets_reset()))
        .replace("%%WIDGET_APPS%%", &escape_html(language.start_widget_apps()))
        .replace("%%WIDGET_NOTE%%", &escape_html(language.start_widget_note()))
        .replace("%%WIDGET_PRIVACY%%", &escape_html(language.start_widget_privacy()))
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

    fn page(engine: EngineId, language: Language, background: &str, notice: Option<&str>) -> String {
        start_page_html(engine, language, background, notice, 0, true, "", "")
    }

    #[test]
    fn start_page_uses_selected_language() {
        let english = page(EngineId::Tor, Language::En, "", None);
        assert!(english.contains("Ask anything."));
        assert!(english.contains("Quick access"));
        assert!(english.contains("https://www.youtube.com/"));
        assert!(english.contains("https://open.spotify.com/"));
        assert!(!english.contains("Pregunta lo que quieras."));
        let spanish = page(EngineId::Chrononium, Language::Es, "", None);
        assert!(spanish.contains("Pregunta lo que quieras."));
        assert!(spanish.contains("Accesos rápidos"));
        assert!(spanish.contains("Pregunta a Núcleo IA o escribe una URL"));
    }

    #[test]
    fn start_page_has_dark_bento_widgets_and_icon_rail() {
        let html = start_page_html(EngineId::Tor, Language::Es, "", None, 37, true, "mi nota", "note,privacy");
        assert!(html.contains("id=\"bgGear\""));
        assert!(html.contains("id=\"bgPanel\""));
        assert!(html.contains("class=\"rail\""));
        assert!(html.contains("id=\"noteInput\""));
        assert!(html.contains("mi nota"));
        assert!(html.contains("Nueva nota..."));
        assert!(html.contains("id=\"blockedNum\">37<"));
        assert!(html.contains("Rastreadores bloqueados"));
        assert!(html.contains("Protección activa"));
        assert!(html.contains("Editar widgets"));
        assert!(html.contains("data-widget=\"note\""));
        assert!(html.contains("data-widget-toggle=\"apps\""));
        assert!(!html.contains("data-widget-toggle=\"apps\" checked"));
        assert!(html.contains("data-widget-toggle=\"note\" checked"));
        assert!(html.contains("202124"));
        assert!(html.contains("3A3323"));
        assert!(html.contains("8AB4F8"));
        assert!(!html.to_lowercase().contains("market"));
        assert!(!html.contains("notif"));
        assert!(!html.contains("profileBtn"));
        // Default gradient (no custom background) and plain HTML look.
        assert!(html.contains("<body class=\"\">"));
        assert!(html.contains("id=\"search\""));
        assert!(html.contains("Pregunta a Núcleo IA o escribe una URL"));
    }

    #[test]
    fn start_page_disables_protection_and_applies_backgrounds() {
        let off = start_page_html(EngineId::Tor, Language::En, "", None, 0, false, "", "");
        assert!(off.contains("shieldPill off"));
        assert!(off.contains("Protection off"));
        assert!(off.contains("id=\"blockedNum\">0<"));
        let color = start_page_html(EngineId::Tor, Language::Es, "color:#123abc", Some("Aviso"), 0, true, "", "");
        assert!(color.contains("<body class=\"custom-color dark-bg\">"));
        assert!(color.contains("background: #123abc !important"));
        assert!(color.contains("class=\"toast\""));
        assert!(color.contains("Aviso"));
        assert!(color.contains("Elegir foto…"));
        let pastel = start_page_html(EngineId::Tor, Language::Es, "color:#e0f2fe", None, 0, true, "", "");
        assert!(pastel.contains("<body class=\"custom-color\">"));
        assert!(pastel.contains("class=\"swatch active\" data-color=\"#e0f2fe\""));
        // A missing image falls back to the default look without breaking.
        let missing = start_page_html(EngineId::Tor, Language::En, "image:does-not-exist.png", None, 0, true, "", "");
        assert!(!missing.contains("<body class=\"custom-photo\""));
        assert!(!missing.contains("url(data:image/"));
    }

    #[test]
    fn start_page_escapes_note_and_has_no_leftover_placeholders() {
        let html = start_page_html(
            EngineId::Tor,
            Language::En,
            "",
            None,
            12,
            true,
            "<script>alert('x')</script> & \"quote\"",
            "apps,note,privacy",
        );
        assert!(html.contains("&lt;script&gt;alert('x')&lt;/script&gt; &amp; &quot;quote&quot;"));
        assert!(!html.contains("<script>alert('x')</script>"));
        let resolved = html.replace("%%IPC_TOKEN%%", "token");
        assert!(!resolved.contains("%%"));
    }
}
