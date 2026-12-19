NÚCLEO — web browser for Windows
================================

PORTABLE VERSION (no installation needed)
1. Extract this folder wherever you want.
2. Double-click nucleo.exe.
3. Keep WebView2Loader.dll next to nucleo.exe.

REQUIREMENTS
- Windows 10 or 11 64-bit.
- Microsoft Edge WebView2 Runtime. Windows 11 already includes it. On Windows 10
  you can download it for free here: https://developer.microsoft.com/microsoft-edge/webview2/

SEARCH ENGINES
- Tor: uses DuckDuckGo (the Tor Browser search engine). It does not use the Tor network.
- Chrononium: uses Google (the Chromium search engine).
Switch engines with the pill at the top right or from the start page. Your
choice is remembered.

FEATURES
- Dark Chrome-style interface, with a built-in AI Assistant that streams answers in a
  side panel: summarize the page, key points, translate or chat. Paste a free Google
  Gemini API key in the panel, or skip it: summaries and key points work locally.
  The Assistant sends at most 3,000 characters of plain-text page content.
- New tab with widgets: Quick access, Quick note (saved automatically) and Privacy
  (blocked requests and the ad blocker switch), plus Edit widgets.
- Native ad blocker with a switch: blocks ad and tracker requests, hides common
  ad slots and removes YouTube ads (in-video ads, sponsored cards and the
  Premium upsell). The shield button next to the menu turns it on or off (on by
  default, remembered). The menu shows how many requests were blocked.
- Data sync (Settings > Sync data): import bookmarks, history, previous
  searches, cookies, passwords and personal data from Google Chrome, Edge,
  Brave and Firefox. Also imports passwords from a Chromium CSV
  (name,url,username,password,note) and cookies from a Cookie-Editor JSON file.
  Passwords and personal data are stored encrypted with Windows DPAPI, shown
  with their type (Password, Email, Phone, Address...) plus page name, URL and
  source, and offered on matching sites with a "Fill with Núcleo" button.
  Firefox entries and older Chromium entries are imported; cookies and
  passwords from recent Chrome, Edge and Brave versions use app-bound
  encryption and are skipped. Close Brave before syncing its cookies.
- Address-bar suggestions: click or type in the address bar to see matching
  previous searches, bookmarks and history (each with its own icon, title and
  URL) plus Google suggestions. Use Up/Down, Enter or the mouse; Esc closes it.
- Google account: the G button at the top right signs in with Google, shows
  the linked state, opens your account and signs out.
- Extensions: open an extension page in Chrome Web Store or Edge Add-ons and
  press "Add to Chrome" on the page (or Install in the puzzle popup). Núcleo
  downloads and installs it directly, hides the Chrome banner and keeps the
  official store ID. The small popup under the puzzle button pins, configures
  and uninstalls extensions; "Manage extensions" opens Settings > Extensions.
  You can also install from an unpacked folder or a .crx / ZIP file there.
- Page theme (Settings > General): force every page to light or dark, or follow
  each site automatically.
- Start page with shortcuts to the most used apps and a gear button to change
  the background with solid colors or a photo from your PC.
- Menu (top right): New tab, History, Downloads and Settings.
- History and Downloads pages keep their data between sessions.
- Settings: switch the interface between English and Spanish instantly, turn
  hardware acceleration on or off (restart Núcleo to apply), sync browser data
  and manage extensions.
- Low RAM: hidden tabs are suspended and release their memory until you return
  to them.
- The title bar always shows "Núcleo"; the page title stays in the tab.

SHORTCUTS
- Ctrl+L: address bar
- Ctrl+T: new tab
- Ctrl+H: History
- Ctrl+J: Downloads
- Ctrl+W: close tab
- Ctrl+R or F5: reload
- Alt+Left / Alt+Right: back / forward
- Esc: cancel editing, close the menu or the engine picker
- /: focus the start page search box

YOUR DATA
- Settings (engine, language, hardware acceleration, ad blocker, page theme,
  pinned extensions, background and Assistant API key): %APPDATA%\Nucleo\config.txt
- History: %APPDATA%\Nucleo\history.txt
- Downloads: %APPDATA%\Nucleo\downloads.txt
- Imported passwords and personal data: %APPDATA%\Nucleo\vault.dat (encrypted
  with Windows DPAPI for your user)
- Start page background photo: %APPDATA%\Nucleo\backgrounds
- Quick note and widget choices: %APPDATA%\Nucleo\quick_note.txt and
  widget_prefs.txt
- Extensions installed from the stores, .crx or ZIP: %APPDATA%\Nucleo\Extensions
  and %APPDATA%\Nucleo\extension_folders.txt
- Web profile (cache, cookies, Google session, extension storage):
  %LOCALAPPDATA%\Nucleo\WebView2
- Syncing only reads copies of the other browsers' files; it does not change
  those browsers and sends nothing anywhere.

PREFER AN INSTALLER WITH SHORTCUTS?
Use Nucleo-Setup.exe: it installs for your user only, creates Desktop and
Start Menu shortcuts, and does not ask for administrator rights.
