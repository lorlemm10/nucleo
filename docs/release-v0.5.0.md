# Núcleo 0.5.0

This update adds **full data import** from Chrome, Edge, Brave and Firefox (history, cookies, passwords and personal data), **Google account linking**, **direct extension installs from Chrome Web Store and Edge Add-ons** with a floating panel to pin, configure and uninstall them, a **forced light/dark page theme**, and fixes the **ad blocker staying active when switched off**.

## Highlights

- 🔄 **Full data import** — **Settings → Sync data** now imports **history, cookies, passwords and personal data** from Google Chrome, Edge, Brave and Firefox. Imported passwords and data are encrypted with Windows DPAPI and offered on matching sites with a **Fill with Núcleo** button.
- 🔐 **Passwords & data tab** — new **Settings → Passwords & data** tab lists imported logins and personal data, with show/hide, delete one and delete all.
- 👤 **Google account** — new **G** button at the top right. Sign in with Google, see the linked state, open your account and sign out.
- 🛡️ **Ad blocker off fixed** — turning the shield grey now really disables the blocker in every tab, including parked tabs, and lets requests through. Turning it back on restores blocking.
- 🧩 **Extensions from the stores** — open an extension page in Chrome Web Store or Edge Add-ons and press the puzzle button to install it directly. No folder or `.crx` file is needed.
- 📌 **Floating Extensions panel** — pin, configure and uninstall extensions from the panel next to the address bar. Pinned icons appear next to the engine pill. Uninstall closes the extension tabs and removes its files and profile storage.
- 🌗 **Forced page theme** — **Settings → General → Page theme** forces every page, including Gmail and GitHub, to light or dark.

## What changed

### Data import (Chrome, Edge, Brave, Firefox)

- **History:** imported from Chromium `History` and Firefox `places.sqlite`, merged into Núcleo's history and sorted by visit time.
- **Cookies:** Chromium `Network\Cookies` (`v10`/`v11` and plain cookies) and Firefox `cookies.sqlite` are added to Núcleo's WebView2 profile, so signed-in sessions carry over.
- **Passwords:** Chromium `Login Data` (`v10`/`v11`) and Firefox `logins.json` with `key4.db` (NSS PBES2, no primary password) are imported into an encrypted vault. Syncing again updates a changed password instead of adding a duplicate.
- **Personal data:** Chromium autofill and address data (`Web Data`) and Firefox form history (`formhistory.sqlite`) are imported into the same vault.
- **Autofill:** on sites that match a saved login, a **Fill with Núcleo** button fills the login form. A **Fill data** button fills name, email, phone and address fields. Nothing is filled until you click the button.
- **Security:** the vault is encrypted with Windows DPAPI for the current user. Saved logins are only offered on the exact site or its subdomains, and HTTPS logins are not offered on insecure HTTP pages.
- **Skipped entries:** Chrome, Edge and Brave recent versions encrypt cookies and passwords with app-bound protection (`v20`). Only the browser itself can decrypt those entries, so Núcleo skips them and shows the count in the sync notice. Firefox profiles with a primary password are skipped. If Brave is open, its cookie database can be locked; close Brave and sync again.
- **Read-only:** Núcleo reads temporary copies of the browser databases, so the other browsers are never modified.

### Google account

- New **G** button at the top right, next to the puzzle button.
- **Sign in with Google** opens Google's sign-in page in a new tab.
- When the profile has a Google session, the panel shows **Google account linked**, with **Open my account** and **Sign out**.
- **Sign out** removes the Google session cookies and reloads open web tabs.
- The panel shows the linked state, not the account email or avatar.

### Ad blocker switch fixed

- Turning the shield off now removes the cosmetic script from the active tab and marks parked tabs so they remove it when resumed. Network requests are allowed immediately and the active page reloads.
- Turning the shield back on registers the scripts again in every tab and reloads.
- The state is saved in `config.txt` as `adblock=on` or `adblock=off`.

### Extensions from Chrome Web Store and Edge Add-ons

- Open an extension detail page on `chromewebstore.google.com` (or `chrome.google.com/webstore`) or `microsoftedge.microsoft.com/addons`. The Extensions panel shows an **Install from Chrome Web Store** or **Install from Edge Add-ons** card.
- Núcleo downloads the package with WinHTTP (following redirects), extracts it into `%APPDATA%\Nucleo\Extensions` and installs it with WebView2. No folder or `.crx` file is needed.
- The floating Extensions panel opens from the puzzle button next to the address bar. Each extension has **Pin** / **Unpin**, **Configure** and **Uninstall**.
- **Pin** adds the extension icon next to the engine pill (up to 4 pinned extensions). Clicking a pinned icon opens its popup or settings page.
- **Configure** opens the extension's options page, or its popup page when it has no options page, in a new tab.
- **Uninstall** removes the extension, closes its open tabs, deletes its folder, its registry entry and its WebView2 storage (`Local Extension Settings`, `Sync Extension Settings`, `Managed Extension Settings`, `IndexedDB`).
- **Settings → Extensions** still supports unpacked folders and `.crx` / ZIP files, with enable, disable and remove.
- Extension popups open as tabs. Content scripts, background pages and popup/options pages work.

### Forced light/dark page theme

- **Settings → General → Page theme** has **Automatic**, **Light** and **Dark**. The choice is saved in `config.txt` as `page_theme=auto|light|dark`.
- **Light** and **Dark** force every page to that theme. Núcleo sets the preferred color scheme for the page and, when a site ignores it, inverts the page colors with a CSS filter. Images and videos are inverted back. Some sites may look slightly different.
- The theme applies to open and parked tabs and to new tabs.

### Interface and translations

- New top-bar buttons: shield (ad blocker), puzzle (extensions), G (Google account) and menu.
- New **Settings → Passwords & data** tab.
- New **Page theme** control in **Settings → General**.
- Sync notices show imported history, cookies, passwords and personal data, plus skipped counts and warnings.
- All new labels, buttons, notices and errors are translated to English and Spanish.
- New modules: `account.rs`, `http.rs`, `theme.rs`, `vault.rs`.

## Downloads

| File | Size | Description |
| --- | --- | --- |
| `Nucleo-Setup.exe` | 6.5 MB | Per-user installer. Upgrades 0.4.0 and older in place and keeps your data. |
| `Nucleo-0.5.0-win64.zip` | 2.9 MB | Portable version. Extract and run `nucleo.exe`. |

## Upgrading from 0.4.0

1. Download and run the new `Nucleo-Setup.exe`.
2. Press **Yes**. Close Núcleo first if it is open.
3. Your engine, language, history, downloads, extensions and start page background are kept. The page theme is Automatic until you change it. Imported passwords and data start empty until you sync.

## Requirements

- 64-bit Windows 10 or 11.
- Microsoft Edge WebView2 Runtime (included in Windows 11; free for Windows 10).

## SHA-256 checksums

```
97be6ab4810ad2033142c54587e2d297eadcc5c11d6d1772c488dbf9e3458be5  Nucleo-Setup.exe
4c2ddf2bb7e63bdaa10cbd177d3c92e64e4a587553d199c125443f6537403c7d  Nucleo-0.5.0-win64.zip
```
