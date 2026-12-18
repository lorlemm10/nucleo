# Núcleo 0.4.0

This update adds an **ad blocker switch next to the menu**, **data sync from Chrome, Edge, Brave and Firefox** in Settings, **Chrome extension support** with an Extensions tab, a **customizable start page background** behind a gear button, and fixes the **back-to-start-page bug** and a **tab wake-up freeze** that affected start page shortcuts.

## Highlights

- 🛡️ **Ad blocker switch** — new shield button next to the menu. Turn the blocker on or off at any time; it is on by default and remembered.
- 🔄 **Data sync** — **Settings → Sync data** imports history and cookies from Google Chrome, Edge, Brave and Firefox, per browser or **Sync all**.
- 🧩 **Chrome extensions** — **Settings → Extensions** installs unpacked extensions or `.crx` / ZIP files, and enables, disables or removes them.
- 🖼️ **Start page background** — gear button in the corner: 10 solid colors, custom color, a photo from your PC, or reset to default.
- ⬅️ **Back to start page fixed** — the address bar clears and the loading bar stops when you go back from a page to the start page.
- 🧷 **Shortcut freeze fix** — parked tabs are always resumed when you return to them, so start page shortcuts respond again.

## What changed

### Ad blocker switch

- A new shield button sits between the engine selector and the menu button.
- The shield is green when the blocker is on and grey with a diagonal line when it is off.
- Turning it off removes the cosmetic and YouTube scripts from every tab, lets network requests through immediately and reloads the active web page (Settings refreshes if it is open). Turning it on registers the scripts again and reloads.
- The choice is saved in `%APPDATA%\Nucleo\config.txt` as `adblock=on` or `adblock=off`. It is **on** by default.
- The Settings → General tab has the same switch, synced with the shield button, and the side menu shows **Ad blocker On/Off · N requests blocked**.

### Sync data (Chrome, Edge, Brave, Firefox)

- New **Settings → Sync data** tab with one button per detected browser and a **Sync all** button. Browsers with no profile found are disabled.
- Imports **history** (merged into Núcleo's history, sorted by visit time; up to 2000 entries are kept) and **cookies** (added to Núcleo's WebView2 profile so signed-in sessions can carry over).
- Chromium browsers: reads `History` and `Network\Cookies` from every profile, decrypts cookies with the DPAPI-protected key from `Local State` plus AES-256-GCM. Supports `v10`/`v11` cookies and cookies stored in plain text.
- Firefox: reads `places.sqlite` and `cookies.sqlite` from every profile.
- Núcleo works on temporary copies of the databases (including WAL and SHM files), so the source browsers can stay open and are never modified.
- Each sync shows a notice with the new history entries, imported cookies and skipped cookies.

### Chrome extensions

- New **Settings → Extensions** tab.
- **Add folder…** installs an unpacked extension (a folder with `manifest.json`). **Install .crx…** accepts a `.crx` file (CRX2 or CRX3) or a ZIP file, extracts it into `%APPDATA%\Nucleo\Extensions` and installs it.
- Installed extensions are listed with their name, ID, an enable/disable switch and a **Remove** button.
- WebView2 browser extensions are enabled for the whole profile (`AreBrowserExtensionsEnabled`), so installed extensions persist between sessions.
- The built-in Microsoft Edge PDF Viewer and Microsoft Clipboard Extension are hidden from the list and cannot be removed by accident.
- Notices show install, remove and error messages in English and Spanish.

### Start page background

- New gear button in the top-right corner of the start page opens the background panel.
- Options: 10 preset solid colors, a custom color picker, **Choose photo…** (PNG, JPG, WebP, GIF or BMP, up to 25 MB) and **Default**.
- The photo is copied to `%APPDATA%\Nucleo\backgrounds` and embedded as a data URL when the local start page is generated, so it works offline.
- The choice is stored in `config.txt` (`start_background=color:#rrggbb` or `image:<file>`) and is saved immediately.
- Invalid image types, unreadable files and files over 25 MB show a toast on the start page; a missing image falls back to the default look.

### Back-to-start-page bug fixed

- Going back from a web page to the start page used to leave the web address in the top bar and show the red loading line indefinitely.
- Each tab now remembers which local page it came from. When navigation returns to a local page, the tab restores its kind, title, empty address bar and stopped loading state.
- Going back to History, Downloads or Settings restores those pages the same way.

### Shortcut and tab wake fixes

- Hidden tabs are parked with WebView2 `TrySuspend`. Because suspension is asynchronous, resuming now calls `Resume` unconditionally whenever a tab is woken, instead of checking `IsSuspended` first (which could still report false while a suspend was in progress). This prevents a visible start page tab from staying suspended and ignoring shortcut clicks.
- Start page shortcuts navigate normally again, and `on_blur_from_page` no longer interferes with clicks.

### Interface and translations

- New Settings layout with three tabs: **General**, **Sync data**, **Extensions**.
- Every new label, button, notice and error message is translated to English and Spanish.
- The omnibox and loading bar update correctly when navigating back to local pages.
- New module structure: `sync.rs`, `extensions.rs`, `sqlite.rs`, `crypt.rs`, `dialogs.rs`, `json.rs`, `base64.rs`.

## Downloads

| File | Size | Description |
| --- | --- | --- |
| `Nucleo-Setup.exe` | 6.3 MB | Per-user installer. Upgrades 0.3.0 and older in place and keeps your data. |
| `Nucleo-0.4.0-win64.zip` | 2.9 MB | Portable version. Extract and run `nucleo.exe`. |

## Upgrading from 0.3.0

1. Download and run the new `Nucleo-Setup.exe`.
2. Press **Yes**. Close Núcleo first if it is open.
3. Your engine, language, history, downloads and hardware acceleration setting are kept. The ad blocker is on by default, and the start page uses the default background until you pick one.

## Requirements

- 64-bit Windows 10 or 11.
- Microsoft Edge WebView2 Runtime (included in Windows 11; free for Windows 10).

## SHA-256 checksums

```
6f223ab3546515787ee0e35308183711f75d6ca752cf3f2a4b211195dd7fd29e  Nucleo-Setup.exe
76d68b94ca71359b9598f7e748f6341ed82770cd1e28598c19fe02e00a2a1d4f  Nucleo-0.4.0-win64.zip
```

To check them in PowerShell:

```powershell
Get-FileHash .\Nucleo-Setup.exe -Algorithm SHA256
Get-FileHash .\Nucleo-0.4.0-win64.zip -Algorithm SHA256
```

## Notes and known limitations

- **App-bound cookies:** current Chrome, Edge and Brave versions encrypt cookies with app-bound encryption (`v20`) that only the browser itself can unlock. Those cookies are counted as skipped when syncing; history and Firefox/older Chromium cookies are imported normally.
- **Extensions:** extension toolbar buttons are not drawn in the top bar. Extensions with content scripts and background features work. Popups that open a new window open as a Núcleo tab.
- Unpacked extension folders must stay in place; if the folder is deleted or changed, WebView2 removes the extension.
- The ad blocker uses a curated built-in blocklist, heuristics and YouTube-specific rules; custom filter lists are not supported and some sites may still show ads. Turning the blocker off lets those sites load normally.
- Background photos are embedded into the start page HTML; very large photos make the local page heavier (limit: 25 MB).
- Only one background photo is kept at a time in `%APPDATA%\Nucleo\backgrounds`.
- Hidden tabs are suspended to save RAM; media playing in a hidden tab pauses until you return to it.
- Hardware acceleration changes apply after restarting Núcleo.
- Downloads are saved automatically to your Downloads folder without a save dialog.
- "Tor" is the Tor Browser search engine (DuckDuckGo). Núcleo does not route traffic through the Tor network.
- The executables are not signed with a code certificate; Windows SmartScreen may show a warning (**More info** → **Run anyway**).
- Núcleo has no telemetry or analytics.
- MIT license.
