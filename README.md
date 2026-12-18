# Núcleo

**A lightweight Windows web browser written in Rust, with a native ad blocker (including YouTube) you can switch off, history, downloads, app shortcuts, history and cookie sync from Chrome, Edge, Brave and Firefox, Chrome extension support, a customizable start page background, a hardware acceleration switch and two search engines: Tor (DuckDuckGo) and Chrononium (Google).**

![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?logo=windows&logoColor=white)
![License](https://img.shields.io/badge/license-MIT-green)
![Version](https://img.shields.io/badge/version-0.4.0-blue)

[⬇️ Download installer](../../releases/latest/download/Nucleo-Setup.exe) · [⬇️ Download portable ZIP](../../releases/latest/download/Nucleo-0.4.0-win64.zip) · [All releases](../../releases/latest)

![Núcleo start page](docs/screenshots/start-page.png)

## What is Núcleo

Núcleo is a web browser for 64-bit Windows 10 and 11. The interface, tabs, address bar, engine picker, start page, menu, history, downloads and all logic are written in Rust. Web content is rendered with WebView2, the Chromium engine included in Windows.

- **Fast and light:** small executable (about 5.5 MB), no Electron or Node. The interface is drawn with OpenGL (egui + glow) and only repaints when something changes. Hidden tabs are suspended to release memory.
- **Native ad blocker with a switch:** built into the browser, with no external programs. It blocks requests to ad and tracker hosts, removes YouTube ads (in-video ads and sponsored cards), hides common ad slots and shows how many requests were blocked this session in the menu. The shield button next to the menu turns it on or off (on by default, remembered).
- **Data sync:** **Settings → Sync data** imports history and cookies from Google Chrome, Edge, Brave and Firefox, so your visited pages and open sessions carry over.
- **Chrome extensions:** **Settings → Extensions** installs unpacked extensions or `.crx` / ZIP files and lets you enable, disable or remove them.
- **Two search engines:** Tor (DuckDuckGo) and Chrononium (Google), with an inline picker that does not cover the page.
- **Start page with app shortcuts:** a grid with links to the 12 most used apps, plus search and engine buttons. The gear button changes the background with solid colors or a photo from your PC.
- **Menu with History, Downloads and Settings:** open it from the top-right button or with the keyboard shortcuts.
- **History:** local page with search, day grouping, remove one entry and clear all.
- **Downloads:** native download manager with download state (downloading, completed or failed), search, Open, Show in folder and remove.
- **English and Spanish:** English is the original language and the default; switch to Spanish instantly in Settings.
- **Hardware acceleration switch:** turn graphics card rendering on or off in Settings (on by default).
- **Tabs:** create, switch and close tabs; each one keeps its own web view. Hidden tabs are suspended so they use much less RAM.
- **Local start page:** generated in Rust and embedded in the executable; it renders instantly and makes no network requests.
- **Keyboard shortcuts:** Ctrl+L, Ctrl+T, Ctrl+H, Ctrl+J, Ctrl+W, Ctrl+R, F5, Alt+←/→, Esc and /.
- **Settings are remembered:** engine, language, hardware acceleration, ad blocker switch, start page background, history, downloads and extensions are saved.

## Search engines

| Engine | Provider | Description |
| --- | --- | --- |
| **Tor** | DuckDuckGo | The default search engine of Tor Browser. Private search, no profiling. It is the default engine. |
| **Chrononium** | Google | The default search engine of Chromium. Google results. |

> **Note:** "Tor" here is the Tor Browser search engine (DuckDuckGo). Núcleo does not route traffic through the Tor network.

Change engines from the pill in the top bar or from the buttons on the start page.

## What's new in 0.4.0

- **Ad blocker switch:** new shield button next to the menu button toggles the native ad blocker on or off (on by default). Open pages reload with the new state, so sites that ask you to disable the blocker work. The setting is saved.
- **Data sync:** new **Settings → Sync data** tab imports history and cookies from Google Chrome, Edge, Brave and Firefox, from every profile found. It reads copies of the browser files, so those browsers can stay open. Firefox cookies and older Chromium cookies are imported. Cookies from recent Chrome, Edge and Brave versions use app-bound encryption, which only the browser itself can unlock; those cookies are reported as skipped.
- **Chrome extensions:** new **Settings → Extensions** tab installs unpacked extensions (a folder with `manifest.json`) or `.crx` / ZIP files, and lists, enables, disables and removes them. Núcleo's built-in PDF viewer and clipboard components stay hidden.
- **Start page background:** the gear button in the corner opens a panel with 10 solid colors, a custom color picker, **Choose photo…** (an image from your PC) and **Default**. The choice is saved and shown on every new tab and when you go back to the start page.
- **Back to start page fixed:** going back from a web page to the start page now clears the address bar and stops the loading bar instead of keeping the last URL and the loading line.
- **Shortcut and tab wake fixes:** start page shortcuts open reliably again, and a parked tab is always resumed explicitly when you return to it, so it does not stay frozen.

See [docs/release-v0.4.0.md](docs/release-v0.4.0.md) for the full release notes.

## Download and install

### Installer (recommended)

1. Download **[Nucleo-Setup.exe](../../releases/latest/download/Nucleo-Setup.exe)**.
2. Double-click it and press **Yes**.
3. It installs for your user only in `%LOCALAPPDATA%\Programs\Nucleo`, creates Desktop and Start Menu shortcuts, and opens Núcleo. It does not ask for administrator rights.

### Portable ZIP

1. Download **[Nucleo-0.4.0-win64.zip](../../releases/latest/download/Nucleo-0.4.0-win64.zip)**.
2. Extract it wherever you want and run `nucleo.exe`. Keep `WebView2Loader.dll` next to `nucleo.exe`.

### Requirements

- 64-bit Windows 10 or 11.
- Microsoft Edge WebView2 Runtime. Windows 11 already includes it; on Windows 10 you can download it for free from [Microsoft](https://developer.microsoft.com/microsoft-edge/webview2/). The installer checks whether it is missing and offers to open the download page.

### Windows warning

The executables are not signed with a code certificate. Windows may show "Windows protected your PC": press **More info** → **Run anyway**.

### Uninstall

Open **Settings → Apps → Installed apps**, find **Núcleo** and press **Uninstall**. You can also run `Uninstall.cmd` inside the install folder. This removes the shortcuts, the registry entry, the install folder and the Núcleo data (`%LOCALAPPDATA%\Nucleo` and `%APPDATA%\Nucleo`).

> Upgrading from 0.3.0 or older: run the new `Nucleo-Setup.exe`. Your settings, history and downloads are kept. New options (ad blocker switch, start page background) use their defaults until you change them.

## Usage

- Type in the top bar or on the start page. If the text is an address, it opens; otherwise it is searched with the active engine.
- Press the engine pill (top right) to switch between Tor and Chrononium.
- Press the **shield button** (next to the menu button) to turn the ad blocker on or off. It is on by default. The shield is green when the blocker is on and grey with a line when it is off.
- Press the **menu button** (top right) to open the side menu: New tab, History, Downloads, Settings, and the ad blocker status.
- **History** and **Downloads** open as tabs; they update automatically when new pages are visited or files are downloaded.
- **Settings** has three tabs:
  - **General**: language (English / Español) and the hardware acceleration switch. Language changes apply immediately; hardware acceleration applies after restarting Núcleo.
  - **Sync data**: import history and cookies from Chrome, Edge, Brave and Firefox. Use one browser or **Sync all**.
  - **Extensions**: add an unpacked extension folder or a `.crx` / ZIP file, and enable, disable or remove installed extensions.
- **Start page background:** click the gear button in the top-right corner of the start page. Pick a solid color, a custom color, **Choose photo…** to use an image from your PC (PNG, JPG, WebP, GIF or BMP, up to 25 MB), or **Default** to reset. The photo is copied into Núcleo's data folder.
- Downloads are saved directly to your Windows **Downloads** folder with a unique name (`file (1).ext`, `file (2).ext`, ...) without asking.

### Data sync

- **History:** new pages are added to Núcleo's history and sorted by visit time; duplicates are skipped. History keeps up to 2000 web pages.
- **Cookies and sessions:** cookies are added to Núcleo's WebView2 profile, so sites where you are signed in can stay signed in.
- **Chrome, Edge and Brave:** cookies encrypted with the newest app-bound protection (prefix `v20`, default since Chrome/Edge 127 and used by current Brave) cannot be decrypted by any other application. Núcleo counts them as skipped and shows the number. Older Chromium cookies (`v10`/`v11`) and Firefox cookies are imported.
- **Read-only:** Núcleo reads temporary copies of the browser databases (including WAL files), so it never changes those browsers and they can stay open.
- If no profile is found for a browser, its button is disabled.

### Extensions

- **Add folder…** installs an unpacked Chrome extension (a folder with `manifest.json`). **Install .crx…** extracts a `.crx` (versions 2 and 3) or a ZIP file into Núcleo's data folder and installs it.
- Each installed extension has an on/off switch and a **Remove** button. Changes apply right away; reload open pages to see their effect.
- The built-in WebView2 components (Microsoft Edge PDF Viewer and Microsoft Clipboard Extension) are not shown.
- Toolbar buttons (extension icons) are not drawn; content scripts, popup pages opened by pages and background features work.
- Unpacked folders stay in place: do not delete or move the folder you selected, or WebView2 removes the extension.

### Ad blocker

- **On/off switch:** the shield button next to the menu toggles the blocker. Turning it off removes the cosmetic scripts from every tab, lets network requests pass and reloads the active web page (or refreshes Settings). Turning it on registers the scripts again and reloads. The state is saved as `adblock=on` or `off` in `config.txt`; it is `on` by default.
- **Request blocking:** when the blocker is on, every WebView2 request is checked before it leaves the browser. Requests to hosts in the built-in ad/tracker blocklist (about 150 domains, including their subdomains, such as `doubleclick.net` and `googlesyndication.com`) and to hosts with ad-like subdomains (`ads.`, `adserver.`, `analytics.`, `tracker.`, ...) receive an empty `403` response.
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

- Settings (engine, language, hardware acceleration, ad blocker and start page background): `%APPDATA%\Nucleo\config.txt`.
- History: `%APPDATA%\Nucleo\history.txt` (up to 2000 web pages; local pages are not recorded).
- Downloads list: `%APPDATA%\Nucleo\downloads.txt` (files are saved to your Downloads folder).
- Start page background photo: `%APPDATA%\Nucleo\backgrounds\`.
- Extensions installed from `.crx` or ZIP files: `%APPDATA%\Nucleo\Extensions\`. Unpacked folders stay where you picked them.
- Web profile (cache, cookies, storage): `%LOCALAPPDATA%\Nucleo\WebView2`.
- Syncing only reads copies of Chrome, Edge, Brave and Firefox history and cookie databases (`History` and `Network\Cookies` for Chromium, `places.sqlite` and `cookies.sqlite` for Firefox). It does not change those browsers and does not send data anywhere.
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
| `src/browser.rs` | Tabs, WebView2 child views, tab suspension for low RAM, hardware acceleration and ad blocker switches, navigation, internal pages, history, downloads, sync and extensions coordination, IPC |
| `src/engines.rs` | Tor and Chrononium definitions, address/search resolution and titles |
| `src/start_page.rs` | Local start page, generated in Rust (search, engines, most used apps, background gear and photo loading) |
| `src/pages.rs` | Local History, Downloads and Settings pages generated in Rust (General, Sync data and Extensions tabs) |
| `src/adblock.rs` | Native WebView2 ad blocker: blocklist, heuristics, YouTube ad removal script, 403 responses, cosmetic filters and the on/off script registration |
| `src/sync.rs` | History and cookie import from Chrome, Edge, Brave and Firefox, and cookie injection into WebView2 |
| `src/extensions.rs` | Chrome extension management through WebView2 (list, install from folder or CRX/ZIP, enable, disable, remove) |
| `src/sqlite.rs` | Small read-only SQLite reader that uses Windows' built-in `winsqlite3.dll` on temporary copies of browser databases |
| `src/crypt.rs` | Windows DPAPI and AES-256-GCM decryption for Chromium cookies |
| `src/dialogs.rs` | Native Windows file and folder pickers |
| `src/json.rs`, `src/base64.rs` | Small helpers for JSON string fields and Base64 |
| `src/i18n.rs` | English and Spanish translations |
| `src/history.rs` | History entries, dedupe, merging imported visits, 2000-entry cap and persistence |
| `src/downloads.rs` | Download entries, persistence, unique paths, Open and Show in folder |
| `src/config.rs` | Persistence of engine, language, hardware acceleration, ad blocker and start page background, and WebView2 profile location |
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
| `docs/release-v0.4.0.md` | Release notes for 0.4.0 |

## How it works

- The window is native Windows (winit). The interface is drawn with egui over OpenGL (glow + glutin) at the top.
- Each tab is a WebView2 child view placed below the interface. When the engine picker opens, the interface grows and the web view moves down. When the side menu opens, the web view narrows so the menu stays visible next to it.
- The ad blocker hooks WebView2's `WebResourceRequested` event through `ICoreWebView2` / `webview2-com` and cancels matching requests with an empty 403 response while a shared flag is on. The cosmetic CSS/JS and YouTube script are registered per WebView at document start (`AddScriptToExecuteOnDocumentCreated`); turning the blocker off removes that registration (`RemoveScriptToExecuteOnDocumentCreated`) and reloads the page.
- Hidden tabs are parked: the WebView is hidden, its memory target is set to low (`ICoreWebView2_19`) and WebView2 is asked to suspend it (`ICoreWebView2_3::TrySuspend`). When you return to the tab, `Resume` is always called before it is shown, because suspension is asynchronous.
- Hardware acceleration is stored in `config.txt`. At startup Núcleo passes the WebView2 switches (including `--disable-gpu` when the option is off) with `with_additional_browser_args`.
- Extensions use WebView2 browser extensions (`AreBrowserExtensionsEnabled` in the environment options and `ICoreWebView2Profile7::AddBrowserExtension` / `GetBrowserExtensions`). CRX files are unpacked with Windows' `tar.exe` into `%APPDATA%\Nucleo\Extensions` before installation.
- Syncing copies each browser database to a temporary folder, reads it with `winsqlite3.dll`, decrypts Chromium cookies with the DPAPI-protected key from `Local State` plus AES-256-GCM (CNG), and injects cookies into the WebView2 cookie manager. Chrome 127+ app-bound (`v20`) cookies are skipped because only the browser itself can decrypt them.
- The start page background is stored in `config.txt` as `color:#rrggbb`, `image:<file>` or empty. The photo is embedded as a Base64 data URL when the local start page is generated, and local pages are reloaded when the background changes.
- When you go back from a web page to a local page, the tab remembers which local page it came from (`local_origin`) and restores its kind, title, empty address bar and stopped loading state.
- Local pages are generated in Rust and loaded with `load_html`; their buttons and shortcuts talk to Rust through `window.ipc.postMessage` with a per-session token, so web pages cannot trigger privileged actions.
- Downloads use WebView2's native download events (`with_download_started_handler` / `with_download_completed_handler`).
- The WebView2 profile is stored in `%LOCALAPPDATA%\Nucleo\WebView2`, so the executable folder can be read-only.

## License

[MIT](LICENSE) © Núcleo contributors
