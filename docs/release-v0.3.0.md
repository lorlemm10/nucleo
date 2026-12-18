# Núcleo 0.3.0

This update makes the **ad blocker remove YouTube ads**, keeps the **page title out of the window title bar**, **reduces RAM use** by suspending hidden tabs, adds a **hardware acceleration switch** in Settings and cleans up the example screenshots in the repository.

## Highlights

- ▶️ **YouTube ads removed** — in-video ads, sponsored cards, sidebar ads and the YouTube Premium upsell.
- 🪟 **Clean title bar** — the window title is always **Núcleo**; the page title stays in the tab.
- 🧠 **Much less RAM** — hidden tabs are suspended and release their renderer memory until you return to them.
- ⚙️ **Hardware acceleration switch** — turn graphics card rendering on or off in **Settings**.
- 🖼️ **Repository cleanup** — only the start page image stays in the README.

## What changed

### YouTube ad blocking

- A script injected at document start on YouTube pages removes ad breaks from the player responses:
  - the initial page data (`ytInitialPlayerResponse`),
  - `fetch()` responses from `/youtubei/v1/player`,
  - `XMLHttpRequest` responses from `/youtubei/v1/player`.
- If an in-video ad still reaches the player, Núcleo jumps it to the end and presses the skip button. Overlay ads are hidden.
- Sponsored cards, in-feed ads, sidebar ads, masthead ads and companion ads are hidden with cosmetic CSS (`ytd-ad-slot-renderer`, `ytd-promoted-sparkles-web-renderer`, `ytd-display-ad-renderer`, `ytd-in-feed-ad-layout-renderer`, ...).
- The YouTube Premium upsell dialog (`yt-mealbar-promo-renderer`) is closed automatically.
- YouTube ad endpoints are blocked with an empty `403` response: `/pagead/`, `/api/stats/ads`, `/get_midroll_`, `/ptracking` and `/youtubei/v1/player/ad_break`.
- Video streams (`googlevideo.com`), thumbnails (`ytimg.com`) and regular YouTube pages are never blocked.
- Works on full page loads and on YouTube's in-page navigation between videos.

### Window title

- The title bar always shows **Núcleo**. The page title is still shown in the tab strip and saved in History.

### Lower RAM use

- Hidden tabs are parked when you switch away: the WebView is hidden, its memory target is set to low (`ICoreWebView2_19::SetMemoryUsageTargetLevel`) and WebView2 is asked to suspend it (`ICoreWebView2_3::TrySuspend`).
- When you return to the tab, it is resumed before it is shown again. Audio and video in a hidden tab pause while it is suspended.
- Local pages (History, Downloads, Settings and the start page) that change while hidden are refreshed when you return to them, without waking the parked tab.
- WebView2 starts with fewer background services (`--disable-background-networking`, `--disable-component-update`, `--disable-sync`, `--no-first-run`, `--no-default-browser-check`) and one renderer process per site (`--process-per-site`).
- Measured during testing: a hidden YouTube tab went from about 390 MB of renderer memory to about 3.5 MB while suspended, and returned to normal when selected again.

### Hardware acceleration

- New **Settings → Hardware acceleration** switch (on by default).
- When it is off, Núcleo starts WebView2 with `--disable-gpu`, so pages and video use software rendering.
- The choice is saved in `%APPDATA%\Nucleo\config.txt` as `hardware_acceleration=on` or `off`.
- The change applies after restarting Núcleo; the Settings page shows a note that says so.
- The setting is fully translated to English and Spanish.

### Repository and docs

- Removed the example screenshots gallery from the README and deleted the extra images; only `docs/screenshots/start-page.png` stays.
- README, portable `README.txt` and release notes updated for 0.3.0.

## Downloads

| File | Size | Description |
| --- | --- | --- |
| `Nucleo-Setup.exe` | 6.0 MB | Per-user installer. Upgrades 0.2.0 in place and keeps your data. |
| `Nucleo-0.3.0-win64.zip` | 2.7 MB | Portable version. Extract and run `nucleo.exe`. |

## Upgrading from 0.2.0

1. Download and run the new `Nucleo-Setup.exe`.
2. Press **Yes**. Close Núcleo first if it is open.
3. Your engine, language, history and downloads are kept. Hardware acceleration is on by default; change it in **Settings** if you want software rendering.

## Requirements

- 64-bit Windows 10 or 11.
- Microsoft Edge WebView2 Runtime (included in Windows 11; free for Windows 10).

## SHA-256 checksums

```
ae94d8531d064353d58b76643b65f548fd4b521cf5700c931d3df4ef3a6ad854  Nucleo-Setup.exe
f7abeeca59dbbee1de179c0c940439904e5f6aec636b2b5c5281bc9b0961b1d3  Nucleo-0.3.0-win64.zip
```

To check them in PowerShell:

```powershell
Get-FileHash .\Nucleo-Setup.exe -Algorithm SHA256
Get-FileHash .\Nucleo-0.3.0-win64.zip -Algorithm SHA256
```

## Notes and known limitations

- YouTube changes its player often. The blocker removes ads from the player responses and also skips in-video ads as a fallback, but a future YouTube change may need an update.
- The ad blocker uses a curated built-in blocklist, heuristics and YouTube-specific rules; custom filter lists are not supported yet and some other sites may still show ads or sponsored content.
- Hidden tabs are suspended to save RAM; media playing in a hidden tab pauses until you return to it.
- Hardware acceleration changes apply after restarting Núcleo.
- The blocked counter counts requests blocked since Núcleo started and resets on restart.
- Downloads are saved automatically to your Downloads folder without a save dialog.
- History keeps the last 500 web pages and is not synced.
- "Tor" is the Tor Browser search engine (DuckDuckGo). Núcleo does not route traffic through the Tor network.
- The executables are not signed with a code certificate; Windows SmartScreen may show a warning (**More info** → **Run anyway**).
- Núcleo has no telemetry or analytics.
- MIT license.
