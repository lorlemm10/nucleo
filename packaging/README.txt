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
- Native ad blocker: blocks ad and tracker requests, hides common ad slots and
  removes YouTube ads (in-video ads, sponsored cards and the Premium upsell).
  The menu (top right) shows how many requests were blocked this session.
- Start page with shortcuts to the most used apps.
- Menu (top right): New tab, History, Downloads and Settings.
- History and Downloads pages keep their data between sessions.
- Settings: switch the interface between English and Spanish instantly, and
  turn hardware acceleration on or off (restart Núcleo to apply).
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
- Settings (engine, language, hardware acceleration): %APPDATA%\Nucleo\config.txt
- History: %APPDATA%\Nucleo\history.txt
- Downloads: %APPDATA%\Nucleo\downloads.txt
- Web profile (cache, cookies): %LOCALAPPDATA%\Nucleo\WebView2

PREFER AN INSTALLER WITH SHORTCUTS?
Use Nucleo-Setup.exe: it installs for your user only, creates Desktop and
Start Menu shortcuts, and does not ask for administrator rights.
