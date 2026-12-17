# Núcleo 0.2.0

This update adds a **native ad blocker**, **shortcuts to the most used apps** on the start page, a **side menu** with History, Downloads and Settings, full **English and Spanish** support, and English as the original language of the app and the repository.

## Highlights

- 🛡️ **Native ad blocker** — built into Núcleo, no extensions or external programs.
- 🧩 **Most used apps** — 12 shortcut tiles on the start page.
- ☰ **Side menu** — New tab, History, Downloads and Settings, with the ad blocker status.
- 🕘 **History** — local page with search, day grouping, remove one entry and clear all.
- ⬇️ **Downloads** — native download list with state, Open, Show in folder and remove.
- 🌐 **Language** — English (original and default) and Spanish, switchable instantly in Settings.

## What changed

### Native ad blocker
- Hooks WebView2's `WebResourceRequested` event in the app (Rust + `webview2-com`); no external program, proxy or extension is used.
- Blocks requests to common ad and tracker hosts (about 150 domains, including subdomains) with an empty `403` response, and applies a heuristic to ad-like subdomains (`ads.`, `adserver.`, `doubleclick.`, `googlesyndication.`, ...).
- Injects cosmetic CSS/JS at document start to hide common ad slots, including slots added later by scripts.
- The menu shows how many requests were blocked in the current session.
- Internal pages and localhost are never blocked.

### Start page
- New **Most used apps** grid with inline SVG icons: Google, YouTube, Gmail, WhatsApp, GitHub, Wikipedia, X, Instagram, Netflix, Spotify, Discord and Facebook.
- The page scrolls on small windows and keeps the search box and engine buttons.

### Side menu
- Hamburger button at the top right (next to the engine pill) opens a 300 px side panel; the web view narrows so the menu sits beside the page instead of covering it.
- Items: New tab (`Ctrl+T`), History (`Ctrl+H`), Downloads (`Ctrl+J`) and Settings.
- Footer card shows the native ad blocker status and the session counter.
- `Esc`, clicking the button again, or choosing an item closes the menu.

### History
- Every web page you open is recorded (URL, title and time); internal pages and the start page are not recorded.
- History opens as a tab (`nucleo://history`) with search, entries grouped by Today / Yesterday / date, page titles and hosts.
- You can open an entry, remove a single entry or clear all (with confirmation).
- Stored in `%APPDATA%\Nucleo\history.txt`, deduplicated, newest first, capped at 500 entries.

### Downloads
- Native WebView2 downloads save files to your Windows Downloads folder with unique names (`file (1).ext`, ...).
- Downloads opens as a tab (`nucleo://downloads`) with the download state (downloading, completed or failed), file size, source host, search, **Open**, **Show in folder**, remove one entry and clear all.
- Failed or cancelled downloads are listed too, with their state.
- Stored in `%APPDATA%\Nucleo\downloads.txt`.

### Settings and language
- Settings opens as a tab (`nucleo://settings`) with a **Language** section: **English** (default and original language) and **Español**.
- Switching language translates the whole app instantly: chrome, tabs, menus, tooltips, window title, start page, History, Downloads and Settings; open local tabs reload in the new language.
- The language is saved in `%APPDATA%\Nucleo\config.txt` next to `engine=`.
- English is now the original language of the app, installer, docs and repository.

### Other changes
- New shortcuts `Ctrl+H` (History) and `Ctrl+J` (Downloads).
- Internal pages: `nucleo://history`, `nucleo://downloads` and `nucleo://settings` can also be typed in the address bar.
- Installer translated to English; uninstaller is now `Uninstall.cmd` (the old `Desinstalar.cmd` is removed on upgrade).
- New English documentation on GitHub and updated screenshots.

## Downloads

| File | Size | Description |
| --- | --- | --- |
| `Nucleo-Setup.exe` | 5.9 MB | Per-user installer. Upgrades 0.1.0 in place and keeps your data. |
| `Nucleo-0.2.0-win64.zip` | 2.6 MB | Portable version. Extract and run `nucleo.exe`. |

## Upgrading from 0.1.0

1. Download and run the new `Nucleo-Setup.exe`.
2. Press **Yes**. Close Núcleo first if it is open.
3. Your saved engine is kept. Because English is now the default language, your existing installation switches to English: open the menu → **Settings** → **Español** to switch back.

History and the downloads list are new in 0.2.0, so they start empty.

## Requirements

- 64-bit Windows 10 or 11.
- Microsoft Edge WebView2 Runtime (included in Windows 11; free for Windows 10).

## SHA-256 checksums

```
a2abfd6c12c1fdfeba23598e0ed38584b99e366726a247ecf5816f78c5b4ad98  Nucleo-Setup.exe
1efa2a8293bd495e486d5070204234445d734ca519b9a9091e9459f40ea081e9  Nucleo-0.2.0-win64.zip
```

To check them in PowerShell:

```powershell
Get-FileHash .\Nucleo-Setup.exe -Algorithm SHA256
Get-FileHash .\Nucleo-0.2.0-win64.zip -Algorithm SHA256
```

## Notes and known limitations

- The ad blocker uses a curated built-in blocklist plus heuristics and common cosmetic selectors; custom filter lists are not supported yet and some sites may still show ads or sponsored content.
- The blocked counter counts requests blocked since Núcleo started and resets on restart.
- Downloads are saved automatically to your Downloads folder without a save dialog.
- History keeps the last 500 web pages and is not synced.
- "Tor" is the Tor Browser search engine (DuckDuckGo). Núcleo does not route traffic through the Tor network.
- The executables are not signed with a code certificate; Windows SmartScreen may show a warning (**More info** → **Run anyway**).
- Núcleo has no telemetry or analytics.
- MIT license.
