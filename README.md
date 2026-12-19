# Núcleo

**A lightweight Windows web browser written in Rust, with a dark Chrome-style interface, a built-in AI Assistant with streaming answers, a native ad blocker (including YouTube) you can switch off, history, downloads, address-bar suggestions with Google autocomplete, a new tab with widgets and a quick note, full data import from Chrome, Edge, Brave and Firefox (bookmarks, history, previous searches, cookies, passwords and personal data, plus password CSV and cookie JSON files), Google account linking, extensions installed directly from Chrome Web Store and Edge Add-ons, a forced light/dark page theme, a customizable start page background, a hardware acceleration switch and two search engines: Tor (DuckDuckGo) and Chrononium (Google).**

![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?logo=windows&logoColor=white)
![License](https://img.shields.io/badge/license-MIT-green)
![Version](https://img.shields.io/badge/version-0.8.0-blue)

[⬇️ Download installer](../../releases/latest/download/Nucleo-Setup.exe) · [⬇️ Download portable ZIP](../../releases/latest/download/Nucleo-0.8.0-win64.zip) · [All releases](../../releases/latest)

![Núcleo start page](docs/screenshots/start-page.png)

## What is Núcleo

Núcleo is a web browser for 64-bit Windows 10 and 11. The interface, tabs, address bar, engine picker, start page, menu, history, downloads and all logic are written in Rust. Web content is rendered with WebView2, the Chromium engine included in Windows.

- **Fast and light:** small executable (about 6 MB), no Electron or Node. The interface is drawn with OpenGL (egui + glow) and only repaints when something changes. Hidden tabs are suspended to release memory.
- **Built-in AI Assistant with streaming:** the sparkle button opens a side panel to summarize the page, list its key points, translate it or chat about it. Answers appear word by word over Server-Sent Events. It uses Google Gemini with a free API key (or any OpenAI-compatible endpoint) and sends at most 3,000 characters of plain-text page content. Without a key, summaries and key points still work locally.
- **Native ad blocker with a switch:** built into the browser, with no external programs. It blocks requests to ad and tracker hosts, removes YouTube ads (in-video ads and sponsored cards), hides common ad slots and shows how many requests were blocked this session in the menu. The shield button next to the menu turns it on or off (on by default, remembered).
- **Full data import:** **Settings → Sync data** imports bookmarks, history, previous searches, cookies, passwords and personal data (autofill values and addresses) from Google Chrome, Edge, Brave and Firefox, so your visited pages, sessions and logins carry over. It also has **Import passwords (.csv)** for the Chromium CSV format and **Import sessions (.json)** for cookies exported as JSON (Cookie-Editor). Imported passwords and personal data are stored encrypted with Windows DPAPI, labelled by type (password, email, phone, address…) with page name, URL and source, and offered on matching sites through a **Fill with Núcleo** button.
- **Address-bar suggestions:** click or type in the address bar to see a dark dropdown that floats over the page (the page never moves) with matching previous searches, bookmarks and history (each with its own icon, title and URL) ranked by relevance, plus live Google suggestions. Move with ↑/↓, open with Enter or a click, close with Esc or by clicking outside.
- **Google account:** the **G** button at the top right opens a panel to sign in with Google, see when the account is linked, open your account page and sign out. Google sites stay signed in in the Núcleo profile.
- **Extensions from the stores:** open an extension page in the Chrome Web Store or Edge Add-ons and press **Add to Chrome** on the page itself (or the Install button in the puzzle popup). Núcleo downloads and unpacks the extension in the background (the window stays responsive), installs it with its official store ID, reloads the store page to **Remove from Chrome**, and hides the “Switch to Chrome” banner. The Extensions popup floats over the page, pins, configures and uninstalls extensions (with a **Cancel / Uninstall** confirmation), and its **Manage extensions** item opens **Settings → Extensions**. Clicking an extension row or a pinned button opens its action panel anchored under the toolbar, like Chrome or Brave. Uninstall removes the extension files and profile data.
- **Forced page theme:** **Settings → General → Page theme** forces every page, including Gmail and GitHub, to light or dark. Automatic follows each site.
- **Chrome extensions:** **Settings → Extensions** also installs unpacked extensions or `.crx` / ZIP files and lets you enable, disable or remove them.
- **Two search engines:** Tor (DuckDuckGo) and Chrononium (Google), with an inline picker that does not cover the page.
- **New tab with widgets:** a Bento grid with quick access to the 12 most used apps, a quick note saved automatically and a privacy card with the blocked-request counter and protection status, plus search and engine buttons. **Edit widgets** shows or hides each card. The gear button changes the background with solid colors or a photo from your PC.
- **Menu with History, Downloads and Settings:** open it from the top-right button or with the keyboard shortcuts.
- **History:** local page with search, day grouping, remove one entry and clear all.
- **Downloads:** native download manager with download state (downloading, completed or failed), search, Open, Show in folder and remove.
- **English and Spanish:** English is the original language and the default; switch to Spanish instantly in Settings.
- **Hardware acceleration switch:** turn graphics card rendering on or off in Settings (on by default).
- **Tabs:** create, switch and close tabs; each one keeps its own web view. Hidden tabs are suspended so they use much less RAM.
- **Local start page:** generated in Rust and embedded in the executable; it renders instantly and makes no network requests.
- **Keyboard shortcuts:** Ctrl+L, Ctrl+T, Ctrl+H, Ctrl+J, Ctrl+W, Ctrl+R, F5, Alt+←/→, Esc and /.
- **Settings are remembered:** engine, language, hardware acceleration, ad blocker switch, page theme, pinned extensions, start page background, history, downloads, imported passwords and data, and extensions are saved.

## Search engines

| Engine | Provider | Description |
| --- | --- | --- |
| **Tor** | DuckDuckGo | The default search engine of Tor Browser. Private search, no profiling. It is the default engine. |
| **Chrononium** | Google | The default search engine of Chromium. Google results. |

> **Note:** "Tor" here is the Tor Browser search engine (DuckDuckGo). Núcleo does not route traffic through the Tor network.

Change engines from the pill in the top bar or from the buttons on the start page.

## What's new in 0.8.0

- **Built-in AI Assistant with streaming:** a side panel with **Summarize page**, **Key points**, **Translate** and free chat. Answers appear word by word over Server-Sent Events. Connect a free Google Gemini key in the panel, or use any OpenAI-compatible endpoint in `config.txt`. Without a key, summaries and key points still work locally.
- **Google account panel:** the **G** button links your Google profile, shows when the account is linked, opens your account page and signs out. Google sites stay signed in in the Núcleo profile.
- **Dark Chrome-style interface:** a new palette (`#202124` shell, `#292A2D` panels, `#8AB4F8` accent) across the toolbar, tabs, address bar, menus, side panel, start page, History, Downloads and Settings.
- **Bento New Tab:** Quick access, Quick note (saved to `quick_note.txt`) and a Privacy card with the blocked-request counter, plus **Edit widgets** to show or hide cards.
- **Store and extension polish:** the store's “Choose Chrome” promo frame no longer covers **Add to Chrome**, and background unpacks no longer flash a console window.

See [docs/release-v0.8.0.md](docs/release-v0.8.0.md) for the full release notes.

## Download and install

### Installer (recommended)

1. Download **[Nucleo-Setup.exe](../../releases/latest/download/Nucleo-Setup.exe)**.
2. Double-click it and press **Yes**.
3. It installs for your user only in `%LOCALAPPDATA%\Programs\Nucleo`, creates Desktop and Start Menu shortcuts, and opens Núcleo. It does not ask for administrator rights.

### Portable ZIP

1. Download **[Nucleo-0.8.0-win64.zip](../../releases/latest/download/Nucleo-0.8.0-win64.zip)**.
2. Extract it wherever you want and run `nucleo.exe`. Keep `WebView2Loader.dll` next to `nucleo.exe`.

### Requirements

- 64-bit Windows 10 or 11.
- Microsoft Edge WebView2 Runtime. Windows 11 already includes it; on Windows 10 you can download it for free from [Microsoft](https://developer.microsoft.com/microsoft-edge/webview2/). The installer checks whether it is missing and offers to open the download page.

### Windows warning

The executables are not signed with a code certificate. Windows may show "Windows protected your PC": press **More info** → **Run anyway**.

### Uninstall

Open **Settings → Apps → Installed apps**, find **Núcleo** and press **Uninstall**. You can also run `Uninstall.cmd` inside the install folder. This removes the shortcuts, the registry entry, the install folder and the Núcleo data (`%LOCALAPPDATA%\Nucleo` and `%APPDATA%\Nucleo`).

> Upgrading from 0.4.0 or older: run the new `Nucleo-Setup.exe`. Your settings, history, downloads and extensions are kept. New options (page theme, Google account, imported passwords and data) use their defaults until you change them.

## Usage

- Type in the top bar or on the start page. If the text is an address, it opens; otherwise it is searched with the active engine.
- Press the engine pill (top right) to switch between Tor and Chrononium.
- Press the **shield button** (next to the menu button) to turn the ad blocker on or off. It is on by default. The shield is green when the blocker is on and grey with a line when it is off.
- Press the **puzzle button** (next to the shield) to open the floating Extensions panel. On a Chrome Web Store or Edge Add-ons page it offers **Install from Chrome Web Store** / **Install from Edge Add-ons**. Installed extensions can be pinned, configured or uninstalled from the panel; pinned icons appear next to the engine pill.
- Press the **G button** (next to the puzzle) to open the Google account panel: sign in, open your account or sign out.
- Press the **sparkle button** (top right) to open the Assistant side panel. Ask a question or use **Summarize page**, **Key points** or **Translate**. The first time, paste a free Google Gemini API key, or use a summary action without a key for a local summary. **New chat** clears the conversation.
- Press the **menu button** (top right) to open the side menu: New tab, History, Downloads, Settings, and the ad blocker status.
- **History** and **Downloads** open as tabs; they update automatically when new pages are visited or files are downloaded.
- **Settings** has four tabs:
  - **General**: language (English / Español), ad blocker switch, page theme (Automatic / Light / Dark) and the hardware acceleration switch. Language and theme changes apply immediately; hardware acceleration applies after restarting Núcleo.
  - **Sync data**: import history, cookies, passwords and personal data from Chrome, Edge, Brave and Firefox. Use one browser or **Sync all**.
  - **Passwords & data**: review imported passwords and personal data, show or hide passwords, delete one entry or delete all.
  - **Extensions**: install from the stores, or add an unpacked extension folder or a `.crx` / ZIP file, and enable, disable or remove installed extensions.
- **Start page background:** click the gear button in the top-right corner of the start page. Pick a solid color, a custom color, **Choose photo…** to use an image from your PC (PNG, JPG, WebP, GIF or BMP, up to 25 MB), or **Default** to reset. The photo is copied into Núcleo's data folder.
- **Start page widgets:** use **Edit widgets** on the start page to show or hide **Quick access**, **Quick note** and **Privacy**. The quick note saves as you type (up to 1,500 characters) and stays between sessions. The Privacy card shows how many requests the ad blocker stopped in this session and whether protection is on or off. Use the shield button in the toolbar or Settings to change it.
- Downloads are saved directly to your Windows **Downloads** folder with a unique name (`file (1).ext`, `file (2).ext`, ...) without asking.

### Data sync

- **History:** new pages are added to Núcleo's history and sorted by visit time; duplicates are skipped. History keeps up to 2000 web pages.
- **Cookies and sessions:** cookies are added to Núcleo's WebView2 profile, so sites where you are signed in can stay signed in.
- **Passwords:** Chromium `Login Data` (`v10`/`v11`) and Firefox `logins.json` (with `key4.db`, no primary password) are imported into an encrypted vault. Syncing again updates a changed password instead of duplicating it.
- **Personal data:** Chromium autofill and address data (`Web Data`) and Firefox form history (`formhistory.sqlite`) are imported into the same vault. On matching sites, **Fill with Núcleo** fills the login form and **Fill data** fills name, email, phone and address fields.
- **Security:** the vault is encrypted with Windows DPAPI for the current user. Saved logins are only offered on the exact site or its subdomains, and HTTPS logins are not offered on insecure HTTP pages.
- **Chrome, Edge and Brave:** cookies and passwords encrypted with the newest app-bound protection (prefix `v20`, default since Chrome/Edge 127 and used by current Brave) cannot be decrypted by any other application. Núcleo counts them as skipped and shows the number. Older Chromium entries (`v10`/`v11`) and Firefox entries are imported.
- **Brave cookies:** if Brave is open, its cookie database can be locked. Close Brave and sync again.
- **Read-only:** Núcleo reads temporary copies of the browser databases (including WAL files), so it never changes those browsers and they can stay open.
- If no profile is found for a browser, its button is disabled.

### Assistant

- **Connect Gemini:** open the Assistant and paste a free key from Google AI Studio (`aistudio.google.com/apikey`) into **Paste your API key** → **Save key**. The key is saved on this PC in `%APPDATA%\Nucleo\config.txt` (`ai_api_key=…`). Use **Change key** or **Remove saved key** from the same card.
- **Default model:** `gemini-3.5-flash-lite` with reasoning kept to a minimum for fast, short answers. If Google retires, limits or overloads a model, Núcleo tries `gemini-2.5-flash-lite`, `gemini-2.5-flash` and `gemini-3.5-flash`.
- **Other providers:** set `ai_base_url=https://host/v1` in `config.txt` to use any OpenAI-compatible endpoint (Groq, OpenRouter, a local server, ...) and optionally `ai_model=…`. The environment variables `NUCLEO_AI_KEY`, `NUCLEO_AI_MODEL` and `NUCLEO_AI_BASE_URL` also work.
- **What is sent:** the page title, URL, selected text and readable text of the active page, cut strictly to 3,000 characters in total, plus up to 12 previous turns capped at another 3,000 characters. Scripts, styles, forms, navigation and hidden elements are removed first, and only plain text is sent.
- **Without a key:** **Summarize page** and **Key points** use a local extractive summarizer on your PC. **Translate** and chat ask you to connect Gemini.
- **Errors and timeouts:** if the provider sends nothing for 75 seconds, the request ends with a clear message. Wrong keys and quota limits are explained in the panel.
- **New chat:** the plus button in the Assistant header clears the conversation so you can start again.

### Google account

- The **G** button at the top right opens the Google account panel. **Sign in with Google** opens Google's sign-in page in a new tab.
- When the profile has a Google session, the panel shows **Google account linked**, with **Open my account** and **Sign out**. Sign out removes the Google session cookies and reloads open web tabs.
- The panel shows the linked state, not the account email or avatar.

### Page theme

- **Settings → General → Page theme** has **Automatic**, **Light** and **Dark**. The choice is saved in `config.txt` as `page_theme=auto|light|dark`.
- **Light** and **Dark** force every page to that theme. Núcleo sets the preferred color scheme for the page and, when a site ignores it, inverts the page colors with a CSS filter. Images and videos are inverted back. Some sites may look slightly different.

### Extensions

- **Install from the stores:** open an extension page on `chromewebstore.google.com` (or `chrome.google.com/webstore`) or `microsoftedge.microsoft.com/addons`, press the puzzle button and choose **Install from Chrome Web Store** or **Install from Edge Add-ons**. Núcleo downloads the package, extracts it into `%APPDATA%\Nucleo\Extensions` and installs it. No folder or `.crx` file is needed.
- **Floating panel:** the puzzle button opens the Extensions panel next to the address bar. Each extension has **Pin** / **Unpin**, **Configure** and **Uninstall**. Pinned extensions appear as icons next to the engine pill; clicking one opens its popup or settings page.
- **Configure** opens the extension's options page, or its popup page when it has no options page, in a new tab.
- **Uninstall** removes the extension, closes its open tabs, deletes its folder, its registry entry and its WebView2 storage (`Local Extension Settings`, `Sync Extension Settings`, `Managed Extension Settings`, `IndexedDB`).
- **Add folder…** installs an unpacked Chrome extension (a folder with `manifest.json`). **Install .crx…** extracts a `.crx` (versions 2 and 3) or a ZIP file into Núcleo's data folder and installs it.
- The built-in WebView2 components (Microsoft Edge PDF Viewer and Microsoft Clipboard Extension) are not shown.
- Extension popups open as tabs. Content scripts, background pages and popup/options pages work.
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

- Settings (engine, language, hardware acceleration, ad blocker, page theme, pinned extensions, start page background and the Assistant API key, model and base URL): `%APPDATA%\Nucleo\config.txt`.
- History: `%APPDATA%\Nucleo\history.txt` (up to 2000 web pages; local pages are not recorded).
- Downloads list: `%APPDATA%\Nucleo\downloads.txt` (files are saved to your Downloads folder).
- Imported passwords and personal data: `%APPDATA%\Nucleo\vault.dat`, encrypted with Windows DPAPI for the current user.
- Start page background photo: `%APPDATA%\Nucleo\backgrounds\`.
- Quick note and widget choices: `%APPDATA%\Nucleo\quick_note.txt` and `%APPDATA%\Nucleo\widgets.txt`.
- Extensions installed from the stores, `.crx` or ZIP files: `%APPDATA%\Nucleo\Extensions\`, with the folder registry in `%APPDATA%\Nucleo\extension_folders.txt`. Unpacked folders stay where you picked them.
- Web profile (cache, cookies, Google session, extension storage): `%LOCALAPPDATA%\Nucleo\WebView2`.
- Syncing only reads copies of Chrome, Edge, Brave and Firefox databases (`History`, `Network\Cookies`, `Login Data` and `Web Data` for Chromium; `places.sqlite`, `cookies.sqlite`, `logins.json`, `key4.db` and `formhistory.sqlite` for Firefox). It does not change those browsers and does not send data anywhere.
- The start page, History, Downloads and Settings pages are local: they make no network requests.
- Assistant requests go directly from this PC to Google Gemini (or the custom endpoint in `ai_base_url`). There is no Núcleo server in between. The API key is stored as plain text in `config.txt` in your Windows user profile; do not share that file.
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
| `src/ai.rs` | Built-in AI Assistant: settings, prompts, page text extraction, Gemini and OpenAI-compatible streaming, SSE parser and local summaries |
| `src/http.rs` | WinHTTP client with reusable sessions (a dedicated one for the Assistant) and streaming POST |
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
| `docs/release-v0.5.0.md` | Release notes for 0.5.0 |
| `docs/release-v0.6.0.md` | Release notes for 0.6.0 |
| `docs/release-v0.7.0.md` | Release notes for 0.7.0 |
| `docs/release-v0.8.0.md` | Release notes for 0.8.0 |

## How it works

- The window is native Windows (winit). The interface is drawn with egui over OpenGL (glow + glutin) at the top.
- Each tab is a WebView2 child view placed below the interface. When the engine picker opens, the interface grows and the web view moves down. When the side menu opens, the web view narrows so the menu stays visible next to it.
- The ad blocker hooks WebView2's `WebResourceRequested` event through `ICoreWebView2` / `webview2-com` and cancels matching requests with an empty 403 response while a shared flag is on. The cosmetic CSS/JS and YouTube script are registered per WebView at document start (`AddScriptToExecuteOnDocumentCreated`); turning the blocker off removes that registration (`RemoveScriptToExecuteOnDocumentCreated`) and reloads the page.
- Hidden tabs are parked: the WebView is hidden, its memory target is set to low (`ICoreWebView2_19`) and WebView2 is asked to suspend it (`ICoreWebView2_3::TrySuspend`). When you return to the tab, `Resume` is always called before it is shown, because suspension is asynchronous.
- Hardware acceleration is stored in `config.txt`. At startup Núcleo passes the WebView2 switches (including `--disable-gpu` when the option is off) with `with_additional_browser_args`.
- Extensions use WebView2 browser extensions (`AreBrowserExtensionsEnabled` in the environment options and `ICoreWebView2Profile7::AddBrowserExtension` / `GetBrowserExtensions`). Store packages are downloaded with WinHTTP (`src/http.rs`), CRX files are unpacked with Windows' `tar.exe` into `%APPDATA%\Nucleo\Extensions`, and `extension_folders.txt` maps the WebView2 extension id to its folder for metadata and cleanup.
- Syncing copies each browser database to a temporary folder, reads it with `winsqlite3.dll`, decrypts Chromium cookies and passwords with the DPAPI-protected key from `Local State` plus AES-256-GCM (CNG), decrypts Firefox logins with NSS PBES2 (PBKDF2-SHA256 + AES-256-CBC), and injects cookies into the WebView2 cookie manager. Chrome 127+ app-bound (`v20`) entries are skipped because only the browser itself can decrypt them.
- Imported passwords and personal data live in `vault.dat`, encrypted with DPAPI (`src/vault.rs`). The fill script is injected only on matching hosts and fills forms only after the user clicks the button.
- The Google account panel checks the WebView2 profile for Google session cookies (`src/account.rs`). Sign out deletes those cookies and reloads web tabs.
- The page theme uses WebView2's preferred color scheme plus a document-start script (`src/theme.rs`). When a page does not follow the preferred scheme, the script detects the page brightness and applies an inverted color filter with corrected backgrounds and re-inverted media.
- The start page background is stored in `config.txt` as `color:#rrggbb`, `image:<file>` or empty. The photo is embedded as a Base64 data URL when the local start page is generated, and local pages are reloaded when the background changes.
- The New Tab widgets are drawn by the local start page. The quick note is saved as you type and stored in `quick_note.txt`; each widget can be hidden, and those choices live in `widgets.txt`.
- The Assistant extracts readable page text with a document script through WebView2, builds plain-text messages capped at 3,000 characters and sends them from a persistent worker thread with WinHTTP to Gemini's `:streamGenerateContent?alt=sse` endpoint (or an OpenAI-compatible `/chat/completions`). A shared SSE parser turns each event into text fragments that the panel paints as they arrive. The AI session reuses its TCP/TLS connection between requests, and a watchdog ends silent streams after 75 seconds.
- When you go back from a web page to a local page, the tab remembers which local page it came from (`local_origin`) and restores its kind, title, empty address bar and stopped loading state.
- Local pages are generated in Rust and loaded with `load_html`; their buttons and shortcuts talk to Rust through `window.ipc.postMessage` with a per-session token, so web pages cannot trigger privileged actions.
- Downloads use WebView2's native download events (`with_download_started_handler` / `with_download_completed_handler`).
- The WebView2 profile is stored in `%LOCALAPPDATA%\Nucleo\WebView2`, so the executable folder can be read-only.

## License

[MIT](LICENSE) © Núcleo contributors
