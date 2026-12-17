use crate::engines::EngineId;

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

const TEMPLATE: &str = r#"<!doctype html>
<html lang="es">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Nueva pestaña</title>
<style>
  :root {
    --accent: %%ACCENT%%;
    --accent-rgb: %%ACCENT_RGB%%;
    --rust-rgb: 233, 101, 59;
  }
  * { box-sizing: border-box; }
  html, body { height: 100%; margin: 0; }
  body {
    font-family: "Segoe UI Variable Display", "Segoe UI", system-ui, -apple-system, sans-serif;
    background: #080b11;
    color: #f2f5fa;
    overflow: hidden;
    -webkit-font-smoothing: antialiased;
  }
  body::before {
    content: "";
    position: fixed; inset: 0;
    background:
      radial-gradient(720px 420px at 14% -8%, rgba(var(--rust-rgb), 0.20), transparent 65%),
      radial-gradient(820px 520px at 88% 0%, rgba(var(--accent-rgb), 0.22), transparent 68%),
      radial-gradient(700px 500px at 50% 112%, rgba(var(--accent-rgb), 0.10), transparent 70%);
    pointer-events: none;
  }
  body::after {
    content: "";
    position: fixed; inset: 0;
    background-image: radial-gradient(rgba(255,255,255,0.05) 1px, transparent 1px);
    background-size: 28px 28px;
    -webkit-mask-image: linear-gradient(to bottom, rgba(0,0,0,0.85), transparent 70%);
    mask-image: linear-gradient(to bottom, rgba(0,0,0,0.85), transparent 70%);
    pointer-events: none;
  }
  .wrap {
    position: relative; z-index: 1;
    height: 100%; min-height: 520px;
    max-width: 1120px; margin: 0 auto;
    padding: 28px 44px 24px;
    display: flex; flex-direction: column;
  }
  .top { display:flex; align-items:center; justify-content:space-between; }
  .brand { display:flex; align-items:center; gap:11px; }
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
    flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center;
    padding: 12px 0 34px; text-align: center;
  }
  .eyebrow {
    margin: 0 0 18px; font-size: 12px; font-weight: 700; letter-spacing: .2em;
    color: var(--accent); text-transform: uppercase;
    display:inline-flex; align-items:center; gap:10px;
  }
  .eyebrow::before, .eyebrow::after { content:""; width: 26px; height: 1px; background: rgba(var(--accent-rgb), .5); }
  h1 {
    margin: 0; font-size: clamp(44px, 6.2vw, 74px); line-height: 1.02; letter-spacing: -0.045em;
    font-weight: 700; color: #f4f7fb;
  }
  h1 span {
    background: linear-gradient(100deg, #f4f7fb 8%, var(--accent) 88%);
    -webkit-background-clip: text; background-clip: text; color: transparent;
  }
  .sub { margin: 20px 0 0; max-width: 580px; color: #9ba8bc; font-size: 16.5px; line-height: 1.55; }
  form.search {
    width: min(760px, 100%); height: 66px; margin-top: 34px;
    display:flex; align-items:center; gap: 12px;
    padding: 0 10px 0 20px;
    background: rgba(14, 19, 29, .88);
    border: 1px solid #2a3447; border-radius: 22px;
    box-shadow: 0 22px 60px rgba(0,0,0,.42), inset 0 1px 0 rgba(255,255,255,.04);
    transition: border-color .18s ease, box-shadow .18s ease, transform .18s ease;
  }
  form.search:focus-within {
    border-color: var(--accent);
    box-shadow: 0 0 0 4px rgba(var(--accent-rgb), .16), 0 26px 70px rgba(0,0,0,.5);
    transform: translateY(-1px);
  }
  .engineIcon {
    width: 38px; height: 38px; flex: 0 0 38px; border-radius: 12px;
    display:grid; place-items:center; color: var(--accent);
    background: rgba(var(--accent-rgb), .13); border: 1px solid rgba(var(--accent-rgb), .22);
  }
  #q {
    flex: 1; min-width: 0; height: 100%; border: 0; outline: 0; background: transparent;
    color: #f2f5fa; font: inherit; font-size: 18.5px; letter-spacing: -0.01em;
  }
  #q::placeholder { color: #76849a; }
  form.search button[type=submit] {
    width: 46px; height: 46px; flex: 0 0 46px; border: 0; border-radius: 15px;
    display:grid; place-items:center; cursor: pointer; color: #0b0e14;
    background: linear-gradient(140deg, #fdfdff, #dfe6f2);
    box-shadow: 0 6px 16px rgba(0,0,0,.35), inset 0 1px 0 rgba(255,255,255,.8);
    transition: transform .15s ease, background .15s ease, color .15s ease;
  }
  form.search button[type=submit]:hover { background: var(--accent); color: #ffffff; transform: translateY(-1px); }
  form.search button[type=submit]:active { transform: translateY(0) scale(.97); }
  .engines { display:flex; gap: 10px; margin-top: 22px; flex-wrap: wrap; justify-content: center; }
  .chip {
    display:inline-flex; align-items:center; gap: 9px; cursor: pointer;
    padding: 9px 15px 9px 12px; border-radius: 999px;
    border: 1px solid #232c3d; background: rgba(14,19,29,.55); color: #b3bfd1;
    font: inherit; font-size: 13.5px; font-weight: 600; letter-spacing: -0.01em;
    transition: all .16s ease;
  }
  .chip .dot { width: 18px; height: 18px; display:grid; place-items:center; }
  .chip small { font-size: 12px; font-weight: 500; color: #78869b; margin-left: 2px; }
  .chip:hover { border-color: #3a475e; color: #e7edf6; background: rgba(20,27,40,.8); }
  .chip.active {
    color: #f5f8fc; border-color: rgba(var(--accent-rgb), .65);
    background: rgba(var(--accent-rgb), .12);
    box-shadow: 0 0 0 3px rgba(var(--accent-rgb), .08);
  }
  .chip.active small { color: #c5cfdf; }
  .hint { margin: 16px 0 0; font-size: 13px; color: #6f7c91; }
  .hint strong { color: #b7c3d6; font-weight: 600; }
  .foot { display:flex; align-items:center; justify-content:space-between; gap: 16px; color: #6d7a8f; font-size: 12.5px; }
  .keys { display:flex; align-items:center; gap: 18px; flex-wrap: wrap; }
  .keys span { display:inline-flex; align-items:center; gap: 7px; }
  kbd {
    font: inherit; font-size: 11px; font-weight: 600; color: #aebacd;
    padding: 3px 6px; border-radius: 6px; border: 1px solid #263044;
    background: rgba(17,23,34,.9); box-shadow: 0 1px 0 rgba(0,0,0,.4);
  }
  .status { display:inline-flex; align-items:center; gap: 8px; white-space: nowrap; }
  .pulse { width: 7px; height: 7px; border-radius: 999px; background: #3ecf8e; box-shadow: 0 0 0 4px rgba(62,207,142,.12); }
  @media (max-width: 760px) {
    .wrap { padding: 22px 22px 18px; }
    .badge { display:none; }
    .hero { padding-bottom: 20px; }
    .foot { flex-direction: column; align-items:center; gap: 10px; }
    .keys { justify-content:center; gap: 12px; }
    h1 { font-size: clamp(38px, 10vw, 56px); }
    .sub { font-size: 15px; }
    form.search { height: 60px; border-radius: 19px; padding-left: 14px; }
    #q { font-size: 16px; }
    .chip small { display: none; }
  }
  @media (max-height: 640px) {
    .wrap { padding-top: 18px; padding-bottom: 16px; }
    .hero { padding-bottom: 16px; }
    h1 { font-size: clamp(36px, 5vw, 54px); }
    .sub { margin-top: 12px; font-size: 14.5px; }
    form.search { margin-top: 22px; height: 58px; }
    .engines { margin-top: 16px; }
    .hint { margin-top: 10px; }
  }
</style>
</head>
<body>
<main class="wrap">
  <header class="top">
    <div class="brand"><div class="mark">N</div><div class="brandname">Núcleo</div></div>
    <div class="badge">Rust · WebView2</div>
  </header>

  <section class="hero">
    <p class="eyebrow">Navegador ligero</p>
    <h1>Llega antes.<br><span>Busca sin ruido.</span></h1>
    <p class="sub">Dos motores, una barra y cero distracciones. Empieza a escribir o elige con quién quieres buscar hoy.</p>

    <form id="search" class="search" autocomplete="off">
      <span class="engineIcon" id="engineIcon">%%ICON_LARGE%%</span>
      <input id="q" type="text" placeholder="%%PLACEHOLDER%%" spellcheck="false" autocapitalize="off" aria-label="Buscar">
      <button type="submit" aria-label="Buscar" title="Buscar">
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14M13 6l6 6-6 6"/></svg>
      </button>
    </form>

    <div class="engines" role="group" aria-label="Motor de búsqueda">
      <button type="button" class="chip %%TOR_ACTIVE%%" data-engine="tor">
        <span class="dot">%%TOR_ICON%%</span> Tor <small>DuckDuckGo</small>
      </button>
      <button type="button" class="chip %%CHRONO_ACTIVE%%" data-engine="chrononium">
        <span class="dot">%%CHRONO_ICON%%</span> Chrononium <small>Google</small>
      </button>
    </div>
    <p class="hint">Buscando con <strong>%%ENGINE_NAME%%</strong> · %%ENGINE_PROVIDER%% · cámbialo aquí o desde la barra superior</p>
  </section>

  <footer class="foot">
    <div class="keys">
      <span><kbd>Ctrl</kbd><kbd>L</kbd> barra</span>
      <span><kbd>Ctrl</kbd><kbd>T</kbd> nueva pestaña</span>
      <span><kbd>Ctrl</kbd><kbd>W</kbd> cerrar</span>
      <span><kbd>Ctrl</kbd><kbd>R</kbd> recargar</span>
    </div>
    <div class="status"><span class="pulse"></span> Listo</div>
  </footer>
</main>

<script>
  const ENGINE = {
    template: "%%TEMPLATE%%",
    name: "%%ENGINE_NAME%%",
    provider: "%%ENGINE_PROVIDER%%"
  };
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
      try { window.ipc.postMessage("engine:" + chip.dataset.engine); } catch (_) {}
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
pub fn start_page_html(engine: EngineId) -> String {
    let (r, g, b) = engine.accent_rgb();
    let tor_icon = engine_icon_svg(EngineId::Tor).replace("width=\"16\" height=\"16\"", "width=\"19\" height=\"19\"");
    let chrono_icon = engine_icon_svg(EngineId::Chrononium).replace("width=\"16\" height=\"16\"", "width=\"19\" height=\"19\"");
    let large_icon = engine_icon_svg(engine).replace("width=\"16\" height=\"16\"", "width=\"21\" height=\"21\"");

    TEMPLATE
        .replace("%%ACCENT%%", engine.accent_hex())
        .replace("%%ACCENT_RGB%%", &format!("{r}, {g}, {b}"))
        .replace("%%PLACEHOLDER%%", &escape_html(&engine.placeholder()))
        .replace("%%ICON_LARGE%%", &large_icon)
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
        .replace("%%ENGINE_NAME%%", engine.name())
        .replace("%%ENGINE_PROVIDER%%", engine.provider())
        .replace("%%TEMPLATE%%", engine.template())
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
