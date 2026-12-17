# Núcleo 0.1.0

First public release of **Núcleo**, a lightweight Windows web browser written in Rust, with two search engines: **Tor** (DuckDuckGo) and **Chrononium** (Google).

## Downloads

| File | Size | Description |
| --- | --- | --- |
| `Nucleo-Setup.exe` | 5.9 MB | Per-user installer. Creates shortcuts and uninstalls from Installed apps. No administrator rights needed. |
| `Nucleo-0.1.0-win64.zip` | 2.7 MB | Portable version. Extract and run `nucleo.exe`. |

## What's new

- Interface written in Rust (egui + OpenGL) with pages rendered by WebView2.
- Two selectable search engines: Tor (DuckDuckGo, default) and Chrononium (Google).
- Inline engine picker in the top bar and on the start page.
- Tabs, back/forward navigation, reload, address bar and loading bar.
- Local start page generated in Rust, with no network requests.
- Shortcuts: `Ctrl+L`, `Ctrl+T`, `Ctrl+W`, `Ctrl+R`, `F5`, `Alt+←/→`, `Esc` and `/`.
- The selected engine is saved between sessions.
- Custom installer with icon, shortcuts, registered uninstaller and WebView2 check.

## Requirements

- 64-bit Windows 10 or 11.
- Microsoft Edge WebView2 Runtime (included in Windows 11; free for Windows 10).

## Installation

1. Download `Nucleo-Setup.exe` and run it.
2. Press **Yes** in the confirmation dialog.
3. Núcleo opens and is installed in `%LOCALAPPDATA%\Programs\Nucleo`.

If Windows shows "Windows protected your PC", press **More info** → **Run anyway**. The executables are not signed with a code certificate.

## SHA-256 checksums

```
554bf2e2e044b0513694222e5963b03b3d31a7f7fc98dd80a1fec9b7e6ee1da3  Nucleo-Setup.exe
bd0db294565a55398414d596ecebc2cd9a1325555e67c7f8dda0a098d55d02ca  Nucleo-0.1.0-win64.zip
```

To check them in PowerShell:

```powershell
Get-FileHash .\Nucleo-Setup.exe -Algorithm SHA256
Get-FileHash .\Nucleo-0.1.0-win64.zip -Algorithm SHA256
```

## Notes

- "Tor" is the Tor Browser search engine (DuckDuckGo). Núcleo does not route traffic through the Tor network.
- Núcleo has no telemetry or analytics.
- MIT license. See the repository README for details.
- This release was originally published in Spanish; these notes are the English translation.
