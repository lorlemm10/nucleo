#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Núcleo installer for Windows.
//!
//! Installs the app for the current user (no administrator rights):
//! - Copies `nucleo.exe` and `WebView2Loader.dll` into `%LOCALAPPDATA%\Programs\Nucleo`.
//! - Creates shortcuts on the Desktop and in the Start Menu.
//! - Writes an uninstaller (`Uninstall.cmd`) and registers an entry in Installed apps.
//! - Checks that WebView2 Runtime is available.
//! - Opens Núcleo when it finishes.
//!
//! Options: `/S` (silent). Test variables: `NUCLEO_INSTALL_DIR`,
//! `NUCLEO_SHORTCUT_DIR`, `NUCLEO_NO_SHORTCUTS`, `NUCLEO_NO_LAUNCH`,
//! `NUCLEO_SILENT`.

use std::ffi::c_void;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const APP_NAME: &str = "Núcleo";
const APP_VERSION: &str = "0.2.0";
const APP_EXE: &str = "nucleo.exe";
const LOADER_DLL: &str = "WebView2Loader.dll";
const UNINSTALL_CMD: &str = "Uninstall.cmd";
const LEGACY_UNINSTALL_CMD: &str = "Desinstalar.cmd";
const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Nucleo";
const WEBVIEW2_URL: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

const NUCLEO_EXE: &[u8] = include_bytes!("../../dist/Nucleo/nucleo.exe");
const WEBVIEW2_LOADER: &[u8] = include_bytes!("../../dist/Nucleo/WebView2Loader.dll");

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const MB_OK: u32 = 0x0000_0000;
const MB_YESNO: u32 = 0x0000_0004;
const MB_ICONERROR: u32 = 0x0000_0010;
const MB_ICONQUESTION: u32 = 0x0000_0020;
const MB_ICONWARNING: u32 = 0x0000_0030;
const MB_ICONINFORMATION: u32 = 0x0000_0040;
const IDYES: i32 = 6;

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(hwnd: *mut c_void, text: *const u16, caption: *const u16, utype: u32) -> i32;
}

fn message_box(text: &str, flags: u32) -> i32 {
    let text: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let caption: Vec<u16> = APP_NAME.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), flags) }
}

struct Options {
    silent: bool,
    install_dir: PathBuf,
    shortcut_dir: Option<PathBuf>,
    skip_shortcuts: bool,
    launch: bool,
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn default_install_dir() -> PathBuf {
    if let Some(local) = env_path("LOCALAPPDATA") {
        local.join("Programs").join("Nucleo")
    } else if let Some(profile) = env_path("USERPROFILE") {
        profile.join("Nucleo")
    } else {
        std::env::temp_dir().join("Nucleo")
    }
}

fn parse_options() -> Options {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let silent = args.iter().any(|arg| {
        arg.eq_ignore_ascii_case("/s")
            || arg.eq_ignore_ascii_case("/silent")
            || arg.eq_ignore_ascii_case("--silent")
    }) || std::env::var_os("NUCLEO_SILENT").is_some();

    Options {
        silent,
        install_dir: env_path("NUCLEO_INSTALL_DIR").unwrap_or_else(default_install_dir),
        shortcut_dir: env_path("NUCLEO_SHORTCUT_DIR"),
        skip_shortcuts: std::env::var_os("NUCLEO_NO_SHORTCUTS").is_some(),
        launch: std::env::var_os("NUCLEO_NO_LAUNCH").is_none(),
    }
}

/// True when Microsoft Edge WebView2 Runtime is installed for this machine or user.
fn webview2_installed() -> bool {
    const GUID: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    let keys = [
        format!("HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{GUID}"),
        format!("HKLM\\SOFTWARE\\Microsoft\\EdgeUpdate\\Clients\\{GUID}"),
        format!("HKCU\\Software\\Microsoft\\EdgeUpdate\\Clients\\{GUID}"),
    ];
    for key in keys {
        let output = Command::new("reg")
            .args(["query", &key, "/v", "pv"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        let Ok(output) = output else { continue };
        if !output.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            if parts.next() == Some("pv") {
                if let Some(version) = parts.last() {
                    if !version.is_empty() && version != "0.0.0.0" {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn ps_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

/// Base64 of a PowerShell script encoded as UTF-16LE, for `powershell -EncodedCommand`.
fn encode_powershell(script: &str) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::with_capacity(script.len() * 2);
    for unit in script.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn run_powershell(script: &str) -> Result<(), String> {
    let encoded = encode_powershell(script);
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-EncodedCommand",
            &encoded,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|error| format!("Could not run PowerShell: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

/// Create the Desktop and Start Menu shortcuts with Windows Script Host (via PowerShell).
fn create_shortcuts(exe: &Path, dir: &Path, custom_dir: Option<&Path>) -> Result<(), String> {
    let exe_s = ps_quote(&exe.to_string_lossy());
    let dir_s = ps_quote(&dir.to_string_lossy());
    let icon_s = ps_quote(&format!("{},0", exe.display()));

    let paths = match custom_dir {
        Some(custom) => {
            let custom_s = ps_quote(&custom.to_string_lossy());
            format!(
                "@((Join-Path {custom_s} 'Nucleo.lnk'), (Join-Path {custom_s} 'Nucleo (Start Menu).lnk'))"
            )
        }
        None => "@((Join-Path ([Environment]::GetFolderPath('Desktop')) 'Núcleo.lnk'), (Join-Path ([Environment]::GetFolderPath('Programs')) 'Núcleo.lnk'))".to_string(),
    };

    let script = format!(
        "$ErrorActionPreference = 'Stop'\n\
         $ws = New-Object -ComObject WScript.Shell\n\
         $paths = {paths}\n\
         foreach ($p in $paths) {{\n\
           $s = $ws.CreateShortcut($p)\n\
           $s.TargetPath = {exe_s}\n\
           $s.WorkingDirectory = {dir_s}\n\
           $s.Description = 'Nucleo - web browser'\n\
           $s.IconLocation = {icon_s}\n\
           $s.Save()\n\
         }}\n"
    );

    run_powershell(&script).map_err(|error| {
        if error.is_empty() {
            "Could not create the shortcuts.".to_string()
        } else {
            format!("Could not create the shortcuts: {error}")
        }
    })
}

/// Write `Uninstall.cmd` into the install folder. It removes the shortcuts,
/// the uninstall registry entry, the user data and finally the install folder.
fn write_uninstaller(install_dir: &Path) -> Result<(), String> {
    let script = "$ErrorActionPreference = 'SilentlyContinue'\n\
        Remove-Item -LiteralPath (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Núcleo.lnk') -Force\n\
        Remove-Item -LiteralPath (Join-Path ([Environment]::GetFolderPath('Programs')) 'Núcleo.lnk') -Force\n\
        Remove-Item -LiteralPath 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Nucleo' -Recurse -Force\n\
        Remove-Item -LiteralPath (Join-Path $env:LOCALAPPDATA 'Nucleo') -Recurse -Force\n\
        Remove-Item -LiteralPath (Join-Path $env:APPDATA 'Nucleo') -Recurse -Force\n";
    let encoded = encode_powershell(script);
    let batch = format!(
        "@echo off\r\n\
         setlocal\r\n\
         powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand {encoded}\r\n\
         set \"DIR=%~dp0\"\r\n\
         if \"%DIR:~-1%\"==\"\\\" set \"DIR=%DIR:~0,-1%\"\r\n\
         cd /d \"%TEMP%\"\r\n\
         start \"\" /min cmd /c \"timeout /t 2 /nobreak >nul & rmdir /s /q \"%DIR%\"\"\r\n\
         exit /b 0\r\n"
    );
    fs::write(install_dir.join(UNINSTALL_CMD), batch)
        .map_err(|error| format!("Could not create {UNINSTALL_CMD}: {error}"))
}

/// Register Núcleo in "Apps & features" (per-user, no administrator rights).
fn register_uninstall(install_dir: &Path, exe: &Path) -> Result<(), String> {
    let uninstall_cmd = install_dir.join(UNINSTALL_CMD);
    let icon = format!("{},0", exe.display());
    let uninstall_string = format!("\"{}\"", uninstall_cmd.display());
    let location = install_dir.to_string_lossy().to_string();
    let size_kb = ((NUCLEO_EXE.len() + WEBVIEW2_LOADER.len()) / 1024).to_string();

    let entries: Vec<(&str, &str, Option<&str>)> = vec![
        ("DisplayName", APP_NAME, None),
        ("DisplayVersion", APP_VERSION, None),
        ("Publisher", APP_NAME, None),
        ("InstallLocation", &location, None),
        ("DisplayIcon", &icon, None),
        ("UninstallString", &uninstall_string, None),
        ("EstimatedSize", &size_kb, Some("REG_DWORD")),
        ("NoModify", "1", Some("REG_DWORD")),
        ("NoRepair", "1", Some("REG_DWORD")),
    ];

    for (name, value, kind) in entries {
        let mut command = Command::new("reg");
        command.args(["add", UNINSTALL_KEY, "/v", name]);
        if let Some(kind) = kind {
            command.args(["/t", kind]);
        }
        command.args(["/d", value, "/f"]).creation_flags(CREATE_NO_WINDOW);
        let output = command
            .output()
            .map_err(|error| format!("Could not register the uninstaller: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "Could not register the uninstaller: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
    }
    Ok(())
}

/// Write a file through a temporary file and an atomic rename, so an existing
/// installation is never left half-written.
fn write_atomic(target: &Path, bytes: &[u8]) -> Result<(), std::io::Error> {
    let extension = target
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("tmp");
    let temporary = target.with_extension(format!("{extension}.tmp"));
    fs::write(&temporary, bytes)?;
    if let Err(error) = fs::rename(&temporary, target) {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(())
}

fn install(options: &Options) -> Result<PathBuf, String> {
    fs::create_dir_all(&options.install_dir).map_err(|error| {
        format!(
            "Could not create the folder {}: {error}",
            options.install_dir.display()
        )
    })?;

    let exe = options.install_dir.join(APP_EXE);
    let dll = options.install_dir.join(LOADER_DLL);

    write_atomic(&exe, NUCLEO_EXE).map_err(|error| {
        format!(
            "Could not copy {APP_EXE} to {}: {error}\n\nIf Núcleo is open, close it and try again.",
            options.install_dir.display()
        )
    })?;
    write_atomic(&dll, WEBVIEW2_LOADER)
        .map_err(|error| format!("Could not copy {LOADER_DLL}: {error}"))?;

    // Clean up the old Spanish uninstaller left by version 0.1.0.
    let _ = fs::remove_file(options.install_dir.join(LEGACY_UNINSTALL_CMD));

    write_uninstaller(&options.install_dir)?;

    if !options.skip_shortcuts {
        if let Some(custom) = options.shortcut_dir.as_deref() {
            fs::create_dir_all(custom)
                .map_err(|error| format!("Could not create the shortcuts folder: {error}"))?;
        }
        create_shortcuts(&exe, &options.install_dir, options.shortcut_dir.as_deref())?;
    }

    register_uninstall(&options.install_dir, &exe)?;

    Ok(exe)
}

fn main() {
    let options = parse_options();

    if !options.silent {
        let text = format!(
            "Install {APP_NAME} for this user?\n\nIt will be copied to:\n{}\n\nDesktop and Start Menu shortcuts will be created.\nNo administrator rights are needed.",
            options.install_dir.display()
        );
        if message_box(&text, MB_YESNO | MB_ICONQUESTION) != IDYES {
            return;
        }
    }

    let exe = match install(&options) {
        Ok(exe) => exe,
        Err(error) => {
            if !options.silent {
                message_box(
                    &format!("Could not install {APP_NAME}.\n\n{error}"),
                    MB_OK | MB_ICONERROR,
                );
            }
            std::process::exit(1);
        }
    };

    if !webview2_installed() {
        if !options.silent {
            let text = format!(
                "{APP_NAME} is installed, but it needs Microsoft Edge WebView2 Runtime to show web pages.\n\nWindows 11 already includes it. On Windows 10 you can download it for free here:\n{WEBVIEW2_URL}\n\nOpen that page now?"
            );
            if message_box(&text, MB_YESNO | MB_ICONWARNING) == IDYES {
                let _ = Command::new("cmd")
                    .args(["/C", "start", "", WEBVIEW2_URL])
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn();
            }
        }
        return;
    }

    if !options.silent {
        let text = format!(
            "{APP_NAME} was installed successfully.\n\nYou can open it from the Desktop or Start Menu shortcut.\n\nInstalled to:\n{}",
            options.install_dir.display()
        );
        message_box(&text, MB_OK | MB_ICONINFORMATION);
    }

    if options.launch {
        if let Err(error) = Command::new(&exe).current_dir(&options.install_dir).spawn() {
            if !options.silent {
                message_box(
                    &format!("{APP_NAME} was installed, but it could not be opened: {error}"),
                    MB_OK | MB_ICONERROR,
                );
            }
            std::process::exit(1);
        }
    }
}
