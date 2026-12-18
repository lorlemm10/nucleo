# Núcleo 0.6.0

This update completes **data migration** (bookmarks, history and previous searches, plus password CSV and cookie JSON imports), adds a **Chrome-style suggestions dropdown** to the address bar with history, bookmarks, previous searches and live Google suggestions, shows **what each password and personal-data item is**, fixes **extension installation from the Chrome Web Store**, and replaces the Extensions side panel with a **small in-browser popup** with a shortcut to manage extensions.

## Highlights

- 🔄 **Full data migration** — **Settings → Sync data** now reads **bookmarks (`Bookmarks`)**, **history (`History`, copied to a temporary file)** and **previous searches (`keyword_search_terms`)** from Chrome, Edge and Brave, plus bookmarks and searches from Firefox. The status banner shows the real number of imported history entries, bookmarks, searches, cookies, passwords and personal data.
- 🔑 **Import passwords (.csv)** — new button in **Sync data** that loads the standard Chromium CSV (`name,url,username,password,note`) into the encrypted vault and skips duplicates.
- 🍪 **Import sessions (.json)** — new button in **Sync data** that loads cookies exported as JSON (for example from Cookie-Editor) and adds them to WebView2 with `ICoreWebView2CookieManager` (`CreateCookie` and `AddOrUpdateCookie`).
- 🔎 **Address-bar suggestions** — click or type in the address bar to open a dark floating list below it. It combines history, bookmarks and previous searches that match what you typed (each with its own icon, title and URL) and live search suggestions from Google (`suggestqueries.google.com`). Use ↑/↓ to move, Enter or click to open, and Esc or clicking outside to close it.
- 👤 **Clearer passwords & personal data** — each saved login shows a **Password** badge, the **page name**, the **URL**, the username and its source. Each personal-data item says what it is (**Email**, **Phone**, **Name**, **Address**, **ZIP code**, …), shows its value and source, and says **No URL (autofill value)** because browsers do not store a URL for autofill data.
- 🧩 **Extensions fixed** — the store page's own **Add to Chrome** / **Get** button now installs the extension through Núcleo instead of failing with *Download error: Download interrupted*. The "Switch to Chrome" banner and the Chrome promo are hidden, and installed extensions keep their **official store ID**, so they work and keep their settings.
- 📌 **Small Extensions popup** — the puzzle button now opens a compact floating popup under the toolbar (no side panel). It lists your extensions with pin, configure and uninstall icons, shows a store install card when you are on an extension page, and ends with **Manage extensions** that opens **Settings → Extensions**.

## What changed

### Data migration in Settings → Sync data

- **Bookmarks:** Chromium `Bookmarks` JSON (all folders and roots) and Firefox `moz_bookmarks` joined with `moz_places`. Added to Núcleo's own bookmark list and shown in the address-bar suggestions with a bookmark icon.
- **History:** Chromium `History` and Firefox `places.sqlite` are copied to a temporary folder before reading. The copy now also includes the `-wal`, `-shm` and `-journal` files and opens the copy read-write so SQLite can recover WAL journals; the copy is retried a few times when another browser is writing to it.
- **Previous searches:** Chromium `keyword_search_terms` joined with `urls` and Firefox `moz_inputhistory` joined with `moz_places`. Each term keeps its search URL and last-use time, and the same term is not imported twice.
- **Import passwords (.csv):** accepts the Chromium/Chrome export format (`name,url,username,password,note`), with or without a header row, quoted fields and UTF-8 BOM. The `name` column becomes the login's page name. Rows with the same URL and username are updated instead of duplicated; the notice shows added/updated and skipped counts.
- **Import sessions (.json):** accepts a Cookie-Editor style JSON array or an object with a `cookies` array (`domain`, `name`, `value`, `path`, `secure`, `httpOnly`, `session`, `expirationDate`, `sameSite`). Cookies are injected into the active WebView2 profile with `ICoreWebView2CookieManager::CreateCookie` and `AddOrUpdateCookie`. The notice shows how many cookies were added and skipped.
- **Real counts in the banner:** the sync notice lists history, bookmarks, searches, cookies, passwords and personal data added for each browser, plus skipped protected/unreadable entries and warnings.
- **Limits and safety:** import files are read-only and limited to 20 MB. Only `http(s)` URLs are stored. Chrome, Edge and Brave app-bound (`v20`) cookies and passwords are still skipped and counted, because only the browser itself can decrypt them.
- New modules: `bookmarks.rs` (`bookmarks.txt`), `searches.rs` (`searches.txt`), plus a full JSON parser in `json.rs`.

### Address-bar suggestions (Omnibox)

- Clicking or typing in the address bar opens a floating dark panel right below it.
- **Matching entries** from previous searches (search-clock icon), bookmarks (bookmark icon) and history (clock icon), each with title and URL, sorted by relevance: exact title/URL/host, title prefix, host prefix, title match, URL match, all words, plus a small recency bonus. Bookmarks and searches rank above plain history on ties, and duplicate URLs are shown once.
- With an empty address bar, recent searches, bookmarks and history are offered, newest first.
- **Google suggestions** are fetched from `https://suggestqueries.google.com/complete/search?client=firefox&q=…` 120 ms after typing pauses and appear with a magnifier icon. Wikipedia-style plain text is sent; full URLs and internal schemes are not.
- **Keyboard and mouse:** ↑/↓ move the selection (and reopen the list after Esc), Enter opens the selected suggestion or searches the typed text, click opens a suggestion, hover highlights it. Esc closes the list first and a second Esc leaves the address bar; clicking outside the address bar also closes the list.
- The WebView is moved below the list while it is open, so the panel never gets hidden behind the page.

### Passwords & personal data

- **Saved logins** now store a page name. It comes from the CSV `name` column or from the browser history title for the same URL or site when syncing.
- Each login row shows a **Password** badge, the page name (or the site host when there is no name), **URL**, **User**, and **Source**.
- Each personal-data row shows a type badge computed from the field and value (**Email**, **Phone**, **Name**, **Address**, **ZIP code**, **City**, **Country**, **State / Province**, or the field name), the value, the source, and **URL: No URL (autofill value)** because Chrome and Firefox do not link autofill data to a page.
- The vault format is backward compatible: older `vault.dat` files load without page names.

### Extensions install fixed

- **Cause:** on `chromewebstore.google.com` WebView2 still looks like Chrome to the page, so the store's own **Add to Chrome** button starts the store's download flow, which fails inside WebView2 with *Download error: Download interrupted*.
- **Fix:** Núcleo injects a small helper script on Chrome Web Store and Edge Add-ons pages. It hides the "Switch to Chrome to install extensions and themes" banner, dismisses the "Choose Chrome" promo, and intercepts clicks on **Add to Chrome**, **Add to Edge**, **Get** and their Spanish equivalents. The click is sent to Núcleo's WinHTTP installer, which downloads, verifies, unpacks and installs the extension, then shows a toast in the page.
- **Official store ID:** when installing a CRX, Núcleo now extracts the public key from the CRX2/CRX3 header and adds it to `manifest.json` as `"key"`. The extension keeps its real Chrome Web Store ID instead of a path-derived one, so its storage, settings and site connections keep working.
- **Same installer everywhere:** the puzzle-button popup card, the store's own install button and **Settings → Extensions** (folder, `.crx` / ZIP) all use the same installation code.

### Extensions popup

- The puzzle button now opens a **small floating card** under the toolbar, right-aligned, instead of a side panel; the page is no longer narrowed.
- Header with title and close button.
- Notice area for install results and errors.
- Store install card on a supported store page, with a short **Install** button.
- Compact extension rows: click the row to open its popup/options, with three icon buttons: **pin/unpin**, **configure**, **uninstall**. Up to five rows are shown; the rest are summarized as **+N more in Settings**.
- Footer **Manage extensions** opens **Settings → Extensions** (reusing an open Settings tab when there is one).

### Translations and tests

- All new labels, dialogs, notices and errors are translated to English and Spanish.
- New unit tests cover the JSON parser, SHA-256, bookmark and search stores, CRX key extraction and official IDs, history/bookmark/search import, password CSV parsing, cookie JSON parsing and the new Settings markup. `cargo test` passes 62 tests.

## Downloads

| File | Size | Description |
| --- | --- | --- |
| `Nucleo-Setup.exe` | 6.6 MB | Per-user installer. Upgrades 0.5.0 and older in place and keeps your data. |
| `Nucleo-0.6.0-win64.zip` | 2.9 MB | Portable version. Extract and run `nucleo.exe`. |

## Upgrading from 0.5.0

1. Download and run the new `Nucleo-Setup.exe`.
2. Press **Yes**. Close Núcleo first if it is open.
3. Your engine, language, history, bookmarks, searches, downloads, extensions, vault and start page background are kept. Run **Settings → Sync data** again to import bookmarks and previous searches from your other browsers.

## Requirements

- 64-bit Windows 10 or 11.
- Microsoft Edge WebView2 Runtime (included in Windows 11; free for Windows 10).

## SHA-256 checksums

```
d70cf06d294a3f26b1d3c0974c993cfecd2febab2f6412e21a2d5876c608475f  Nucleo-Setup.exe
1e72a6c941df63682234b6de767ed22593b0cc6b4f3ed794046b9a51f6105cc9  Nucleo-0.6.0-win64.zip
```
