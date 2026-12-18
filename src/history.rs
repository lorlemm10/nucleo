use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use url::Url;

use crate::config::{data_file, escape_field, unescape_field, write_atomic};

pub const MAX_HISTORY: usize = 2000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
    /// Seconds since the Unix epoch.
    pub visited_at: u64,
}

pub struct History {
    entries: Vec<HistoryEntry>,
    path: Option<PathBuf>,
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

pub fn is_web_url(raw: &str) -> bool {
    Url::parse(raw)
        .map(|url| matches!(url.scheme(), "http" | "https") && url.host().is_some())
        .unwrap_or(false)
}

impl History {
    pub fn load() -> Self {
        let path = data_file("history.txt");
        let entries = path
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|text| parse_history(&text))
            .unwrap_or_default();
        Self { entries, path }
    }

    pub fn entries(&self) -> &[HistoryEntry] {
        &self.entries
    }

    /// Add a visit. Re-visiting a URL moves it to the top with a fresh
    /// timestamp instead of duplicating it.
    pub fn record(&mut self, url: &str, title: &str, now: u64) -> bool {
        if !is_web_url(url) {
            return false;
        }
        let title = title.trim();
        let title = if title.is_empty() {
            host_of(url)
        } else {
            title.to_string()
        };
        self.entries.retain(|entry| entry.url != url);
        self.entries.insert(
            0,
            HistoryEntry {
                url: url.to_string(),
                title,
                visited_at: now,
            },
        );
        self.entries.truncate(MAX_HISTORY);
        self.save();
        true
    }

    /// Merge entries imported from another browser. New URLs and newer visits
    /// are kept; the list stays sorted from newest to oldest.
    /// Merge imported visits. Returns how many new pages remain in the history
    /// after the size cap is applied, so a sync report never counts entries
    /// that were dropped.
    pub fn merge(&mut self, incoming: &[HistoryEntry]) -> usize {
        let previously_known: std::collections::HashSet<String> =
            self.entries.iter().map(|entry| entry.url.clone()).collect();
        let mut touched = false;
        for entry in incoming {
            if !is_web_url(&entry.url) || entry.visited_at == 0 {
                continue;
            }
            let title = if entry.title.trim().is_empty() {
                host_of(&entry.url)
            } else {
                entry.title.trim().to_string()
            };
            match self.entries.iter_mut().find(|existing| existing.url == entry.url) {
                Some(existing) => {
                    if entry.visited_at > existing.visited_at {
                        existing.visited_at = entry.visited_at;
                        existing.title = title;
                        touched = true;
                    }
                }
                None => {
                    self.entries.push(HistoryEntry {
                        url: entry.url.clone(),
                        title,
                        visited_at: entry.visited_at,
                    });
                    touched = true;
                }
            }
        }
        if touched {
            self.entries.sort_by(|a, b| b.visited_at.cmp(&a.visited_at));
            self.entries.truncate(MAX_HISTORY);
            self.save();
        }
        self.entries
            .iter()
            .filter(|entry| !previously_known.contains(&entry.url))
            .count()
    }

    /// Update the title of an existing entry once the page reports it.
    pub fn update_title(&mut self, url: &str, title: &str) -> bool {
        let title = title.trim();
        if title.is_empty() || !is_web_url(url) {
            return false;
        }
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.url == url) else {
            return false;
        };
        if entry.title == title {
            return false;
        }
        entry.title = title.to_string();
        self.save();
        true
    }

    pub fn remove(&mut self, url: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.url != url);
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

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        write_atomic(path, &serialize_history(&self.entries));
    }

    #[cfg(test)]
    pub fn from_test_entries(entries: Vec<HistoryEntry>) -> Self {
        Self {
            entries,
            path: None,
        }
    }
}

fn host_of(raw: &str) -> String {
    Url::parse(raw)
        .ok()
        .and_then(|url| url.host_str().map(|host| host.trim_start_matches("www.").to_string()))
        .unwrap_or_else(|| raw.to_string())
}

fn parse_history(text: &str) -> Vec<HistoryEntry> {
    let mut entries = Vec::new();
    for line in text.lines() {
        let mut parts = line.splitn(3, '\t');
        let (Some(visited_at), Some(url), Some(title)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Ok(visited_at) = visited_at.parse::<u64>() else {
            continue;
        };
        let url = unescape_field(url);
        if !is_web_url(&url) {
            continue;
        }
        entries.push(HistoryEntry {
            url,
            title: unescape_field(title),
            visited_at,
        });
        if entries.len() >= MAX_HISTORY {
            break;
        }
    }
    entries
}

fn serialize_history(entries: &[HistoryEntry]) -> String {
    let mut out = String::new();
    for entry in entries {
        out.push_str(&entry.visited_at.to_string());
        out.push('\t');
        out.push_str(&escape_field(&entry.url));
        out.push('\t');
        out.push_str(&escape_field(&entry.title));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory_history() -> History {
        History {
            entries: Vec::new(),
            path: None,
        }
    }

    #[test]
    fn records_only_web_urls_and_deduplicates() {
        let mut history = memory_history();
        assert!(!history.record("nucleo://history", "History", 1));
        assert!(!history.record("javascript:alert(1)", "Bad", 1));
        assert!(history.record("https://example.com/a", "Example A", 10));
        assert!(history.record("https://example.com/b", "Example B", 20));
        assert!(history.record("https://example.com/a", "Example A again", 30));
        assert_eq!(history.entries().len(), 2);
        assert_eq!(history.entries()[0].url, "https://example.com/a");
        assert_eq!(history.entries()[0].title, "Example A again");
        assert_eq!(history.entries()[0].visited_at, 30);
        assert_eq!(history.entries()[1].url, "https://example.com/b");
    }

    #[test]
    fn updates_titles_removes_and_clears() {
        let mut history = memory_history();
        history.record("https://example.com/", "example.com", 1);
        assert!(history.update_title("https://example.com/", "Example Domain"));
        assert!(!history.update_title("https://example.com/", "Example Domain"));
        assert_eq!(history.entries()[0].title, "Example Domain");
        assert!(history.remove("https://example.com/"));
        assert!(history.entries().is_empty());
        assert!(!history.clear());
    }

    #[test]
    fn serialization_escapes_tabs_and_newlines() {
        let entries = vec![HistoryEntry {
            url: "https://example.com/?a=1&b=2".to_string(),
            title: "A\tB\nC\\D".to_string(),
            visited_at: 123,
        }];
        let text = serialize_history(&entries);
        assert_eq!(parse_history(&text), entries);
    }

    #[test]
    fn merges_imported_history_newest_first() {
        let mut history = memory_history();
        history.record("https://example.com/", "Example", 100);
        let incoming = vec![
            HistoryEntry {
                url: "https://example.com/".to_string(),
                title: "Example updated".to_string(),
                visited_at: 50,
            },
            HistoryEntry {
                url: "https://example.com/".to_string(),
                title: "Example newer".to_string(),
                visited_at: 200,
            },
            HistoryEntry {
                url: "https://rust-lang.org/".to_string(),
                title: "".to_string(),
                visited_at: 150,
            },
            HistoryEntry {
                url: "javascript:alert(1)".to_string(),
                title: "Bad".to_string(),
                visited_at: 300,
            },
        ];
        let changed = history.merge(&incoming);
        assert_eq!(changed, 1);
        assert_eq!(history.entries().len(), 2);
        assert_eq!(history.entries()[0].url, "https://example.com/");
        assert_eq!(history.entries()[0].title, "Example newer");
        assert_eq!(history.entries()[0].visited_at, 200);
        assert_eq!(history.entries()[1].url, "https://rust-lang.org/");
        assert_eq!(history.entries()[1].title, "rust-lang.org");
        // Importing the same data again changes nothing.
        assert_eq!(history.merge(&incoming), 0);
    }

    #[test]
    fn caps_history_size() {
        let mut history = memory_history();
        for index in 0..(MAX_HISTORY + 25) {
            history.record(&format!("https://example.com/{index}"), "Page", index as u64);
        }
        assert_eq!(history.entries().len(), MAX_HISTORY);
    }
}
