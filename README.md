# Núcleo

**A lightweight Windows web browser written in Rust, with a native ad blocker (including YouTube), history, downloads, app shortcuts, a hardware acceleration switch and two search engines: Tor (DuckDuckGo) and Chrononium (Google).**

![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?logo=windows&logoColor=white)
![License](https://img.shields.io/badge/license-MIT-green)
![Version](https://img.shields.io/badge/version-0.3.0-blue)

[⬇️ Download installer](../../releases/latest/download/Nucleo-Setup.exe) · [⬇️ Download portable ZIP](../../releases/latest/download/Nucleo-0.3.0-win64.zip) · [All releases](../../releases/latest)

![Núcleo start page](docs/screenshots/start-page.png)

## What is Núcleo

Núcleo is a web browser for 64-bit Windows 10 and 11. The interface, tabs, address bar, engine picker, start page, menu, history, downloads and all logic are written in Rust. Web content is rendered with WebView2, the Chromium engine included in Windows.

- **Fast and light:** small executable (about 5.5 MB), no Electron or Node. The interface is drawn with OpenGL (egui + glow) and only repaints when something changes. Hidden tabs are suspended to release memory.
- **Native ad blocker:** built into the browser, with no extensions or external programs. It blocks requests to ad and tracker hosts, removes YouTube ads (in-video ads and sponsored cards), hides common ad slots and shows how many requests were blocked this session in the menu.
- **Two search engines:** Tor (DuckDuckGo) and Chrononium (Google), with an inline picker that does not cover the page.
- **Start page with app shortcuts:** a grid with links to the 12 most used apps, plus search and engine buttons.
- **Menu with History, Downloads and Settings:** open it from the top-right button or with the keyboard shortcuts.
- **History:** local page with search, day grouping, remove one entry and clear all.
- **Downloads:** native download manager with download state (downloading, completed or failed), search, Open, Show in folder and remove.
- **English and Spanish:** English is the original language and the default; switch to Spanish instantly in Settings.
- **Hardware acceleration switch:** turn graphics card rendering on or off in Settings (on by default).
- **Tabs:** create, switch and close tabs; each one keeps its own web view. Hidden tabs are suspended so they use much less RAM.
- **Local start page:** generated in Rust and embedded in the executable; it renders instantly and makes no network requests.
- **Keyboard shortcuts:** Ctrl+L, Ctrl+T, Ctrl+H, Ctrl+J, Ctrl+W, Ctrl+R, F5, Alt+←/→, Esc and /.
- **Settings are remembered:** engine, language, hardware acceleration, history and downloads are saved in `%APPDATA%\Nucleo`.

## Search engines

| Engine | Provider | Description |
| --- | --- | --- |
| **Tor** | DuckDuckGo | The default search engine of Tor Browser. Private search, no profiling. It is the default engine. |
| **Chrononium** | Google | The default search engine of Chromium. Google results. |

> **Note:** "Tor" here is the Tor Browser search engine (DuckDuckGo). Núcleo does not route traffic through the Tor network.

Change engines from the pill in the top bar or from the buttons on the start page.

## What's new in 0.3.0

- **YouTube ad blocking:** Núcleo removes ad breaks from YouTube player responses, skips in-video ads that still appear, hides sponsored cards, sidebar ads and the YouTube Premium upsell, and blocks YouTube ad endpoints. Video streams are never blocked.
- **Clean window title:** the title bar always shows **Núcleo**; the page title stays in the tab.
- **Much less RAM:** hidden tabs are suspended with WebView2 and set to the low memory target, so their renderer memory is released until you return to them. WebView2 also starts with fewer background services and one renderer process per site.
- **Hardware acceleration switch:** new **Settings → Hardware acceleration** option (on by default). Turn it off to use software rendering; restart Núcleo to apply.
- **Repository cleanup:** removed the example screenshots gallery; the README keeps only the start page image.
- New setting translated to English and Spanish.

See [docs/release-v0.3.0.md](docs/release-v0.3.0.md) for the full release notes.

## Download and install

### Installer (recommended)

1. Download **[Nucleo-Setup.exe](../../releases/latest/download/Nucleo-Setup.exe)**.
2. Double-click it and press **Yes**.
3. It installs for your user only in `%LOCALAPPDATA%\Programs\Nucleo`, creates Desktop and Start Menu shortcuts, and opens Núcleo. It does not ask for administrator rights.

### Portable ZIP

1. Download **[Nucleo-0.3.0-win64.zip](../../releases/latest/download/Nucleo-0.3.0-win64.zip)**.
2. Extract it wherever you want and run `nucleo.exe`. Keep `WebView2Loader.dll` next to `nucleo.exe`.

### Requirements

- 64-bit Windows 10 or 11.
- Microsoft Edge WebView2 Runtime. Windows 11 already includes it; on Windows 10 you can download it for free from [Microsoft](https://developer.microsoft.com/microsoft-edge/webview2/). The installer checks whether it is missing and offers to open the download page.

### Windows warning

The executables are not signed with a code certificate. Windows may show "Windows protected your PC": press **More info** → **Run anyway**.

### Uninstall

Open **Settings → Apps → Installed apps**, find **Núcleo** and press **Uninstall**. You can also run `Uninstall.cmd` inside the install folder. This removes the shortcuts, the registry entry, the install folder and the Núcleo data (`%LOCALAPPDATA%\Nucleo` and `%APPDATA%\Nucleo`).

> Upgrading from 0.2.0 or 0.1.0: run the new `Nucleo-Setup.exe`. Your settings, history and downloads are kept. Hardware acceleration is on by default; you can change it in Settings.

## Usage

- Type in the top bar or on the start page. If the text is an address, it opens; otherwise it is searched with the active engine.
- Press the engine pill (top right) to switch between Tor and Chrononium.
- Press the **menu button** (top right, next to the engine pill) to open the side menu: New tab, History, Downloads, Settings, and the ad blocker status.
- **History** and **Downloads** open as tabs; they update automatically when new pages are visited or files are downloaded.
- **Settings → Language** switches between English and Español; every screen, tab title, menu item and local page changes immediately.
- **Settings → Hardware acceleration** turns graphics card rendering on or off. When it is off, Núcleo starts WebView2 with software rendering (`--disable-gpu`). Restart Núcleo to apply the change.
- Downloads are saved directly to your Windows **Downloads** folder with a unique name (`file (1).ext`, `file (2).ext`, ...) without asking.

### Ad blocker

- **Request blocking:** every WebView2 request is checked before it leaves the browser. Requests to hosts in the built-in ad/tracker blocklist (about 150 domains, including their subdomains, such as `doubleclick.net` and `googlesyndication.com`) and to hosts with ad-like subdomains (`ads.`, `adserver.`, `analytics.`, `tracker.`, ...) receive an empty `403` response.
- **Cosmetic filtering:** a small CSS/JS snippet injected at document start hides common ad slots (`.adsbygoogle`, `[data-ad-slot]`, `[id^="google_ads_iframe"]`, `[class*="advertisement"]`, ...), including slots added later by scripts.
- **YouTube:** a script injected at document start on YouTube pages removes ad breaks from the player responses (initial page data, `fetch` and `XMLHttpRequest`), skips any in-video ad that still reaches the player, hides sponsored cards and sidebar ads, and closes the YouTube Premium upsell. YouTube ad endpoints (`/pagead/`, `/api/stats/ads`, `/get_midroll_`, `/ptracking`, `/youtubei/v1/player/ad_break`) are blocked; video streams (`googlevideo.com`) are never blocked.
- **Counter:** the menu shows how many requests were blocked in the current session. It resets when Núcleo restarts.
- **Scope:** the blocker uses a curated built-in blocklist, heuristics and YouTube-specific rules; custom filter lists are not supported yet, so some sites may still show ads or sponsored content. It never blocks internal pages or localhost.

### Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+L` | Go to the address bar |
| `Ctrl+T` | New tab |
| `Ctrl+H` | Open History in a new tab |
| `Ctrl+J` | Open Downloads in a new tab |
| `Ctrl+W` | Close tab (closes the window if it was the last one) |
| `Ctrl+R` / `F5` | Reload |
| `Alt+←` / `Alt+→` | Back / forward |
| `Esc` | Cancel editing, close the menu or close the engine picker |
| `/` | Focus the start page search box |

## Data and privacy

- Settings (engine, language and hardware acceleration): `%APPDATA%\Nucleo\config.txt`.
- History: `%APPDATA%\Nucleo\history.txt` (up to 500 web pages; local pages are not recorded).
- Downloads list: `%APPDATA%\Nucleo\downloads.txt` (files are saved to your Downloads folder).
- Web profile (cache, cookies, storage): `%LOCALAPPDATA%\Nucleo\WebView2`.
- The start page, History, Downloads and Settings pages are local: they make no network requests.
- Núcleo has no telemetry or analytics.

## Build

Requirements: stable Rust, a C++ linker (MinGW-w64 or MSVC) and WebView2 Runtime. To embed the icon and version info you need `windres` (included in MinGW-w64); without it the build still works without an icon.

```sh
cargo build --release
mkdir -p dist/Nucleo
cp target/release/nucleo.exe dist/Nucleo/
cp target/release/build/webview2-com-sys/*/out/x64/WebView2Loader.dll dist/Nucleo/
```

To build everything at once (app, installer and portable ZIP):

```sh
export PATH="$HOME/.cargo/bin:$HOME/.local/toolchains/mingw64/bin:$PATH"
bash scripts/package.sh
```

Tests:

```sh
cargo test
```

The installer lives in `installer/` and is a separate crate. It embeds `dist/Nucleo/nucleo.exe` and `WebView2Loader.dll` inside `Nucleo-Setup.exe`, so rebuild it every time the app changes (`scripts/package.sh` does this).

## Project structure

| File | Contents |
| --- | --- |
| `src/main.rs` | Window (winit + glutin/OpenGL), event loop, actions/events and coordination between the UI and WebView2 |
| `src/ui.rs` | Hand-drawn egui chrome: tabs, navigation buttons, address bar, engine picker, side menu, icons and loading bar |
| `src/browser.rs` | Tabs, WebView2 child views, tab suspension for low RAM, hardware acceleration switch, navigation, internal pages, history and downloads coordination, IPC |
| `src/engines.rs` | Tor and Chrononium definitions, address/search resolution and titles |
| `src/start_page.rs` | Local start page, generated in Rust (search, engines and most used apps) |
| `src/pages.rs` | Local History, Downloads and Settings pages generated in Rust |
| `src/adblock.rs` | Native WebView2 ad blocker: blocklist, heuristics, YouTube ad removal script, 403 responses and cosmetic filters |
| `src/i18n.rs` | English and Spanish translations |
| `src/history.rs` | History entries, dedupe, 500-entry cap and persistence |
| `src/downloads.rs` | Download entries, persistence, unique paths, Open and Show in folder |
| `src/config.rs` | Persistence of engine, language and hardware acceleration, and WebView2 profile location |
| `installer/` | `Nucleo-Setup.exe` installer (copies files, creates shortcuts, registers the uninstaller and checks WebView2) |
| `assets/` | Icon (`nucleo.ico`) and Windows resources (icon and version info) |
| `build.rs` | Embeds the icon and version into `nucleo.exe` |
| `scripts/make-icon.ps1` | Generates `assets/nucleo.ico` |
| `scripts/package.sh` | Builds the app, the installer and the portable ZIP |
| `scripts/publish-github.sh` | Publishes the repository and the release on GitHub with GitHub CLI |
| `packaging/README.txt` | Instructions included in the portable ZIP |
| `docs/screenshots/` | Start page image used in this README |
| `docs/release-v0.1.0.md` | Release notes for 0.1.0 |
| `docs/release-v0.2.0.md` | Release notes for 0.2.0 |
| `docs/release-v0.3.0.md` | Release notes for 0.3.0 |

## How it works

- The window is native Windows (winit). The interface is drawn with egui over OpenGL (glow + glutin) at the top.
- Each tab is a WebView2 child view placed below the interface. When the engine picker opens, the interface grows and the web view moves down. When the side menu opens, the web view narrows so the menu stays visible next to it.
- The ad blocker hooks WebView2's `WebResourceRequested` event through `ICoreWebView2` / `webview2-com`, cancels matching requests with an empty 403 response and injects the cosmetic CSS/JS and the YouTube script at document start.
- Hidden tabs are parked: the WebView is hidden, its memory target is set to low (`ICoreWebView2_19`) and WebView2 is asked to suspend it (`ICoreWebView2_3::TrySuspend`). When you return to the tab, it is resumed before it is shown.
- Hardware acceleration is stored in `config.txt`. At startup Núcleo passes the WebView2 switches (including `--disable-gpu` when the option is off) with `with_additional_browser_args`.
- Local pages are generated in Rust and loaded with `load_html`; their buttons and shortcuts talk to Rust through `window.ipc.postMessage` with a per-session token, so web pages cannot trigger privileged actions.
- Downloads use WebView2's native download events (`with_download_started_handler` / `with_download_completed_handler`).
- The WebView2 profile is stored in `%LOCALAPPDATA%\Nucleo\WebView2`, so the executable folder can be read-only.

## License

[MIT](LICENSE) © Núcleo contributors
