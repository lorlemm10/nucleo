# Núcleo 0.7.0

This update fixes the **black strip under the toolbar** when opening the address-bar suggestions or the Extensions popup, makes **extension installs from the store fast and one-click** (background download, no stale **Install** button), adds real **extension action panels** anchored under the toolbar like Chrome and Brave, and adds a **confirmation dialog before uninstalling** an extension.

## Highlights

- 🪟 **Menus float over the page — no more black band** — the address-bar suggestions and the Extensions popup are now drawn in a transparent WebView2 layer on top of the page. The page is never pushed down or resized when a menu opens (the black strip is gone), and the cards have rounded corners with the page visible behind them.
- ⚡ **Extension installs are fast and one-click** — **Add to Chrome** / **Get** downloads and unpacks the CRX on a background thread, so Núcleo never freezes while "Installing extension in Núcleo…" is showing. When it finishes, the store page reloads to **Remove from Chrome** and the Extensions popup shows **Installed** instead of offering **Install** again. You never need to install twice.
- 🧩 **Extension action panels work** — clicking an extension row in the Extensions popup (or its pinned button in the toolbar) opens the extension's own popup in a small opaque panel anchored under the toolbar, right-aligned and sized to its content. **Dark Reader** renders its full panel. A `chrome.tabs.query` bridge points the popup at the real active tab, so **Monica** opens its working in-page panel instead of the *"You need to refresh this page to make Monica work"* screen. **Esc**, clicking the page, clicking the toolbar, switching tabs or moving focus to another app closes the panel.
- 🗑️ **Uninstall confirmation (Cancel / Uninstall)** — removing an extension from the Extensions popup, from **Settings → Extensions**, or from the store's **Remove from Chrome / Quitar de Chrome** button now opens Núcleo's own confirmation first. Confirming removes the extension files and profile data, clears the panel and reloads the store page so it shows **Add to Chrome** again.
- 🌐 **English and Spanish** — all new labels, notices and confirmations are translated.

## What changed

### Floating menus (WebView2 overlay layer)

- New `src/overlay.rs` holds the HTML/CSS/JS shell, the JSON payload builders and the renderer for the address-bar suggestions, the Extensions popup and the uninstall confirmation. All page data is inserted with `textContent` (no HTML injection) and icons are inline SVG.
- The main window height no longer changes when menus open: `chrome_height` is only the base toolbar height (plus the engine picker when it is open). The page WebView stays in place, so there is no layout jump and no black strip.
- The overlay is a transparent, unfocused child WebView2 (`with_transparent(true)`, 1×1 pixel when hidden) that is raised above the tab WebViews. It is created lazily on first use and sized to the content reported by the page (`overlay:height:<px>`), with a 220 ms fallback to the estimated height.
- The overlay shares the same `WebContext` and the exact same WebView2 environment options as tabs (user agent, browser arguments, extensions enabled). Creating it with different options on the same data folder was the cause of `HRESULT 0x8007139F` on startup; now it builds reliably.
- Showing the overlay returns keyboard focus to the main window (`focus_parent_active`), so typing continues in the address bar and ↑/↓/Enter keep working while the list is visible.
- Focus changes inside our own windows (page WebView, overlay or extension panel) are ignored by the blur handler; only focus moving to another application closes the menus. The page's `mousedown` event still sends `BlurChrome` and closes them, just like clicking outside in Chrome.
- Suggestions: hover moves the keyboard selection (`overlay:hover:<i>`), click opens the suggestion (`overlay:pick:<i>`), Esc closes, the card height follows the number of rows, and the first frame is drawn as soon as the overlay shell reports ready.
- The old egui-drawn suggestions list and Extensions popup were removed, together with their height calculations and unused icon variants.

### Fast store installs

- `extensions::prepare_store_crx` now runs on a background thread: WinHTTP download and `tar.exe` unpack happen off the UI thread. The result arrives as `BrowserEvent::StoreInstallReady` and the extension is registered with WebView2 on the UI thread (`add_prepared`), so the UI stays responsive during the download (for example Monica is about 33 MB).
- Double clicks are ignored while an install is pending (`pending_install`); starting an install for an extension that is already present shows "already installed" and never downloads it again.
- After a successful install the store page reloads so its own button becomes **Remove from Chrome**, the Extensions popup switches the store card from the installing state to **Installed**, and the settings page is reloaded with the new extension.
- The store helper script now intercepts **Add to Chrome / Add to Edge / Get** and **Remove from Chrome / Remove from Edge** (and Spanish equivalents) in the window capture phase, and blocks `pointerdown`, `mousedown` and `click`, before the page's own handlers run, so the store cannot start its own download or remove flow.
- The tab that started the install is remembered. When the background download finishes, that store tab is reloaded even if the user switched to another tab or the extension opened its own onboarding tab, so the store button always becomes **Remove from Chrome**.
- Installed extensions keep their official Chrome Web Store ID (public key injected into `manifest.json`) and are stored under `%APPDATA%\Nucleo\Extensions`.

### Extension action panels

- New `ExtensionPopup` WebView2 layer (opaque background `#111620`), created lazily and loaded with `chrome-extension://<id>/<action.default_popup>` from the extension's manifest. Extensions remain enabled in this WebView and use the same profile, so extension APIs and storage are available.
- The panel is positioned right-aligned under the toolbar with a 10 px margin and auto-sized from the extension page: a small injected script reports the content width/height (`extpopup:size:w:h`), clamped to 200–800 × 60–640 logical pixels and to the window size. **Dark Reader** opens at its own compact width; large popups fit the window.
- The panel receives keyboard focus when it opens, so forms and shortcuts inside extension popups work. **Esc** closes it, `window.blur` closes it, clicking the page/toolbar or switching tabs closes it, and a `window.close()` call inside the popup is intercepted and reported as a normal close (so the panel can be opened again; without this the extension page destroyed its own WebView container and the next open stayed blank).
- Dead panel containers are detected with `IsWindow` and rebuilt on the next open as a safety net.
- `chrome.tabs.query({ active: true, currentWindow: true })` bridge: WebView2 treats every WebView as its own window, so an extension popup asking for the active tab only saw its own `chrome-extension://…/popup.html` URL. The popup WebView now receives the active tab's URL and title in a document-created script, and a `chrome.tabs.query` wrapper answers `currentWindow` / `lastFocusedWindow` queries from the real page tabs returned by WebView2, picking the one matching the active tab. Monica's popup now finds the page, sends `runMonica` to its content script and opens its in-page panel (and closes the panel itself), exactly like in Chrome or Brave.
- Extensions without an action popup, and the configure (gear) button, still open the options page in a new tab. Clicking an extension row goes to the anchored panel when the extension has a popup; otherwise it opens its options page.

### Uninstall confirmation

- Extensions popup overlay: the trash button switches the card to a confirmation view ("Uninstall <name>?", explanation, **Cancel** and **Uninstall**). Cancel returns to the list; Uninstall removes the extension and updates the card, notice and store page.
- **Settings → Extensions**: the Remove button opens an in-page modal (`#extRemoveConfirm`) with the same Cancel / Uninstall buttons, Esc/backdrop cancel, and focus returned to the dialog; confirming reloads the page and shows "Extension removed."
- Store pages: clicking **Remove from Chrome / Quitar de Chrome** is intercepted and opens Núcleo's confirmation instead of the store's own flow. Confirming reloads the store page to **Add to Chrome**.
- All three paths use the same removal code that deletes the extension files, removes its profile data and clears it from the pinned list.

### Tests and fixes found during testing

- `cargo test` passes 65 tests, including new tests for the overlay payloads (suggestions and extensions JSON with proper escaping, selected index, store/installed/installing/confirm states) and the Settings confirmation markup.
- Live checks during development: suggestions overlay (typing, arrow keys, Enter, hover), Extensions popup overlay (list, store card, Installed/Install states, pin/config/remove), store **Add to Chrome** for Dark Reader and Monica, store reload to **Remove from Chrome**, extension panel rendering for Dark Reader and Monica, Esc/window.close handling, uninstall Cancel/Uninstall from the popup, from Settings and from the store page.
- Fixed while testing: invalid JSON keys in the overlay payloads (unquoted property names), overlay creation failing with `0x8007139F` because its WebView2 environment options differed from tabs, overlay height report loop (now reports only when the height changes), focus transitions between our own WebViews being treated as window blur, and Monica closing its own panel container via `window.close()`.

## Known limits

- WebView2's extension support is not a full Chrome browser: some extension APIs (for example side panels, some `chrome.tabs` operations that rely on real browser windows) are unavailable, and Google login remains limited as in previous versions.
- Monica's own panel opens correctly, but using Monica's AI features still requires a Monica login, which was not available in the test environment.
- Installing Monica may still open Monica's own onboarding tab (`monica.im/first-install`) and Dark Reader may open its help/payment page; those tabs are opened by the extensions themselves, as part of their normal install flow.

## Downloads

| File | Size | Description |
| --- | --- | --- |
| `Nucleo-Setup.exe` | 6.7 MB | Per-user installer. Upgrades 0.6.0 and older in place and keeps your data. |
| `Nucleo-0.7.0-win64.zip` | 3.0 MB | Portable version. Extract and run `nucleo.exe`. |

## Upgrading from 0.6.0

1. Download and run the new `Nucleo-Setup.exe`.
2. Press **Yes**. Close Núcleo first if it is open.
3. Your engine, language, history, bookmarks, searches, downloads, extensions, vault and start page background are kept.

## Requirements

- 64-bit Windows 10 or 11.
- Microsoft Edge WebView2 Runtime (included in Windows 11; free for Windows 10).

## SHA-256 checksums

```
08b5ec92a0b5161834006a5ba8b198793a7915d8b55a30c09270b7cdbbe97c15  Nucleo-Setup.exe
95051ac75fb4988b1551bb93594ab8af60892dc6f033c0703b27d8bfc7a61398  Nucleo-0.7.0-win64.zip
```
