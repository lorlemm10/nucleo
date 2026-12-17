use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::config::{data_file, escape_field, unescape_field, write_atomic};

pub const MAX_DOWNLOADS: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadState {
    InProgress,
    Completed,
    Failed,
}

impl DownloadState {
    pub fn id(self) -> &'static str {
        match self {
            DownloadState::InProgress => "progress",
            DownloadState::Completed => "done",
            DownloadState::Failed => "failed",
        }
    }

    fn from_id(value: &str) -> Option<Self> {
        match value {
            "progress" => Some(DownloadState::InProgress),
            "done" => Some(DownloadState::Completed),
            "failed" => Some(DownloadState::Failed),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadEntry {
    pub id: u64,
    pub url: String,
    pub path: String,
    pub state: DownloadState,
    pub started_at: u64,
    pub size: Option<u64>,
}

impl DownloadEntry {
    pub fn file_name(&self) -> String {
        Path::new(&self.path)
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| self.path.clone())
    }
}

pub struct Downloads {
    entries: Vec<DownloadEntry>,
    next_id: u64,
    path: Option<PathBuf>,
}

impl Downloads {
    pub fn load() -> Self {
        let path = data_file("downloads.txt");
        let (mut entries, next_id) = path
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|text| parse_downloads(&text))
            .unwrap_or_default();
        // A download that was still running when Núcleo closed can no longer
        // finish: mark it as failed instead of showing a permanent spinner.
        let changed = fail_stale(&mut entries);
        let downloads = Self {
            entries,
            next_id,
            path,
        };
        if changed {
            downloads.save();
        }
        downloads
    }

    pub fn entries(&self) -> &[DownloadEntry] {
        &self.entries
    }

    pub fn get(&self, id: u64) -> Option<&DownloadEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn start(&mut self, url: &str, path: &Path, now: u64) -> u64 {
        let id = self.alloc_id();
        self.entries.retain(|entry| !(entry.state == DownloadState::InProgress && entry.url == url));
        self.entries.insert(
            0,
            DownloadEntry {
                id,
                url: url.to_string(),
                path: path.to_string_lossy().to_string(),
                state: DownloadState::InProgress,
                started_at: now,
                size: None,
            },
        );
        self.entries.truncate(MAX_DOWNLOADS);
        self.save();
        id
    }

    /// Mark the newest in-progress download for `url` as completed or failed.
    pub fn finish(&mut self, url: &str, final_path: Option<&Path>, success: bool, now: u64) -> bool {
        let state = if success {
            DownloadState::Completed
        } else {
            DownloadState::Failed
        };
        let index = self
            .entries
            .iter()
            .position(|entry| entry.url == url && entry.state == DownloadState::InProgress)
            .or_else(|| self.entries.iter().position(|entry| entry.url == url));
        let Some(index) = index else {
            let id = self.alloc_id();
            let path = final_path
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or_default();
            let size = if success && !path.is_empty() {
                std::fs::metadata(&path).ok().map(|meta| meta.len())
            } else {
                None
            };
            self.entries.insert(
                0,
                DownloadEntry {
                    id,
                    url: url.to_string(),
                    path,
                    state,
                    started_at: now,
                    size,
                },
            );
            self.entries.truncate(MAX_DOWNLOADS);
            self.save();
            return true;
        };
        let entry = &mut self.entries[index];
        let mut changed = entry.state != state;
        entry.state = state;
        if let Some(path) = final_path {
            let path = path.to_string_lossy().to_string();
            if !path.is_empty() && entry.path != path {
                entry.path = path;
                changed = true;
            }
        }
        if success {
            let size = std::fs::metadata(&entry.path).ok().map(|meta| meta.len());
            if size.is_some() && entry.size != size {
                entry.size = size;
                changed = true;
            }
        }
        if changed {
            self.save();
        }
        changed
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.id != id);
        let changed = self.entries.len() != before;
        if changed {
            self.save();
        }
        changed
    }

    pub fn clear(&mut self) -> bool {
        if self.entries.is_empty() {
            return false;
        }
        self.entries.clear();
        self.save();
        true
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        id
    }

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        write_atomic(path, &serialize_downloads(&self.entries));
    }

    #[cfg(test)]
    pub fn from_test_entries(entries: Vec<DownloadEntry>) -> Self {
        let next_id = entries.iter().map(|entry| entry.id).max().unwrap_or(0) + 1;
        Self {
            entries,
            next_id,
            path: None,
        }
    }
}

fn fail_stale(entries: &mut [DownloadEntry]) -> bool {
    let mut changed = false;
    for entry in entries {
        if entry.state == DownloadState::InProgress {
            entry.state = DownloadState::Failed;
            changed = true;
        }
    }
    changed
}

fn parse_downloads(text: &str) -> (Vec<DownloadEntry>, u64) {
    let mut entries = Vec::new();
    let mut max_id = 0u64;
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() < 6 {
            continue;
        }
        let Ok(id) = fields[0].parse::<u64>() else {
            continue;
        };
        let Ok(started_at) = fields[1].parse::<u64>() else {
            continue;
        };
        let Some(state) = DownloadState::from_id(fields[2]) else {
            continue;
        };
        let size = fields[3].parse::<u64>().ok();
        let url = unescape_field(fields[4]);
        let path = unescape_field(fields[5]);
        max_id = max_id.max(id);
        entries.push(DownloadEntry {
            id,
            url,
            path,
            state,
            started_at,
            size,
        });
        if entries.len() >= MAX_DOWNLOADS {
            break;
        }
    }
    (entries, max_id + 1)
}

fn serialize_downloads(entries: &[DownloadEntry]) -> String {
    let mut out = String::new();
    for entry in entries {
        out.push_str(&entry.id.to_string());
        out.push('\t');
        out.push_str(&entry.started_at.to_string());
        out.push('\t');
        out.push_str(entry.state.id());
        out.push('\t');
        if let Some(size) = entry.size {
            out.push_str(&size.to_string());
        }
        out.push('\t');
        out.push_str(&escape_field(&entry.url));
        out.push('\t');
        out.push_str(&escape_field(&entry.path));
        out.push('\n');
    }
    out
}

/// Pick a path that does not exist yet: `file.zip`, `file (1).zip`, ...
pub fn unique_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let parent = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| "download".to_string());
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_string());
    for index in 1..10_000 {
        let mut name = OsString::from(format!("{stem} ({index})"));
        if let Some(extension) = &extension {
            name.push(".");
            name.push(extension);
        }
        let candidate = parent.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    path.to_path_buf()
}

pub fn default_download_path(suggested: &Path, override_dir: Option<&Path>) -> PathBuf {
    let base = match override_dir {
        Some(dir) => {
            let _ = std::fs::create_dir_all(dir);
            match suggested.file_name() {
                Some(name) => dir.join(name),
                None => dir.join("download"),
            }
        }
        None => suggested.to_path_buf(),
    };
    unique_path(&base)
}

// ── Opening files with the Windows shell ─────────────────────────────────────

#[cfg(target_os = "windows")]
pub fn open_file(path: &str) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR::null(),
            PCWSTR::from_raw(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err("Could not open the file.".to_string())
    }
}

#[cfg(target_os = "windows")]
pub fn show_in_folder(path: &str) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems};

    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let pidl = ILCreateFromPathW(PCWSTR::from_raw(wide.as_ptr()));
        if pidl.is_null() {
            return Err("Could not find the file.".to_string());
        }
        let result = SHOpenFolderAndSelectItems(pidl, None, 0);
        ILFree(Some(pidl));
        result.map_err(|error| format!("Could not open the folder: {error}"))
    }
}

#[cfg(not(target_os = "windows"))]
pub fn open_file(_path: &str) -> Result<(), String> {
    Err("Not supported on this platform.".to_string())
}

#[cfg(not(target_os = "windows"))]
pub fn show_in_folder(_path: &str) -> Result<(), String> {
    Err("Not supported on this platform.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory_downloads() -> Downloads {
        Downloads {
            entries: Vec::new(),
            next_id: 1,
            path: None,
        }
    }

    #[test]
    fn start_and_finish_transitions() {
        let mut downloads = memory_downloads();
        let id = downloads.start("https://example.com/file.zip", Path::new("C:\\missing\\file.zip"), 10);
        assert_eq!(downloads.entries().len(), 1);
        assert_eq!(downloads.entries()[0].state, DownloadState::InProgress);
        assert_eq!(downloads.entries()[0].file_name(), "file.zip");

        assert!(downloads.finish("https://example.com/file.zip", None, false, 20));
        assert_eq!(downloads.entries()[0].state, DownloadState::Failed);
        assert_eq!(downloads.entries()[0].id, id);

        // A new download with the same URL is a separate entry.
        downloads.start("https://example.com/file.zip", Path::new("C:\\missing\\file.zip"), 30);
        assert_eq!(downloads.entries().len(), 2);
        assert!(downloads.finish("https://example.com/file.zip", Some(Path::new("C:\\new\\file.zip")), true, 40));
        let latest = &downloads.entries()[0];
        assert_eq!(latest.state, DownloadState::Completed);
        assert_eq!(latest.path, "C:\\new\\file.zip");
        assert!(downloads.entries()[1].state == DownloadState::Failed);
    }

    #[test]
    fn stale_in_progress_downloads_fail_on_load() {
        let mut entries = vec![
            DownloadEntry {
                id: 2,
                url: "https://example.com/a".to_string(),
                path: "C:\\Downloads\\a".to_string(),
                state: DownloadState::InProgress,
                started_at: 20,
                size: None,
            },
            DownloadEntry {
                id: 1,
                url: "https://example.com/b".to_string(),
                path: "C:\\Downloads\\b".to_string(),
                state: DownloadState::Completed,
                started_at: 10,
                size: Some(10),
            },
        ];
        assert!(fail_stale(&mut entries));
        assert_eq!(entries[0].state, DownloadState::Failed);
        assert_eq!(entries[1].state, DownloadState::Completed);
        assert!(!fail_stale(&mut entries));
    }

    #[test]
    fn remove_and_clear() {
        let mut downloads = memory_downloads();
        let first = downloads.start("https://example.com/a", Path::new("C:\\a"), 1);
        downloads.start("https://example.com/b", Path::new("C:\\b"), 2);
        assert!(downloads.remove(first));
        assert_eq!(downloads.entries().len(), 1);
        assert!(downloads.clear());
        assert!(!downloads.clear());
    }

    #[test]
    fn serialization_roundtrip() {
        let entries = vec![
            DownloadEntry {
                id: 2,
                url: "https://example.com/a?b=1".to_string(),
                path: "C:\\Users\\Test User\\Downloads\\a (1).zip".to_string(),
                state: DownloadState::Completed,
                started_at: 123,
                size: Some(456),
            },
            DownloadEntry {
                id: 1,
                url: "https://example.com/b".to_string(),
                path: "C:\\missing\\b".to_string(),
                state: DownloadState::Failed,
                started_at: 100,
                size: None,
            },
        ];
        let text = serialize_downloads(&entries);
        let (parsed, next_id) = parse_downloads(&text);
        assert_eq!(parsed, entries);
        assert_eq!(next_id, 3);
    }
}
