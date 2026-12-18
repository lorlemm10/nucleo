//! Bookmarks imported from other browsers. They are stored in a small
//! tab-separated file in Núcleo's data folder and offered in the address bar
//! suggestions.

use std::path::PathBuf;

use crate::config::{data_file, escape_field, unescape_field, write_atomic};
use crate::history::is_web_url;

pub const MAX_BOOKMARKS: usize = 5000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookmarkEntry {
    pub url: String,
    pub title: String,
    /// Seconds since the Unix epoch.
    pub added_at: u64,
}

pub struct Bookmarks {
    entries: Vec<BookmarkEntry>,
    path: Option<PathBuf>,
}

impl Bookmarks {
    pub fn load() -> Self {
        let path = data_file("bookmarks.txt");
        let entries = path
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|text| parse_bookmarks(&text))
            .unwrap_or_default();
        Self { entries, path }
    }

    pub fn entries(&self) -> &[BookmarkEntry] {
        &self.entries
    }

    /// Merge imported bookmarks. A URL already stored keeps its entry and
    /// takes the newer title when one is available. Returns how many new
    /// bookmarks remain after the size cap is applied.
    pub fn merge(&mut self, incoming: &[BookmarkEntry]) -> usize {
        let previously_known: std::collections::HashSet<String> = self
            .entries
            .iter()
            .map(|entry| entry.url.to_ascii_lowercase())
            .collect();
        let mut touched = false;
        for entry in incoming {
            let url = entry.url.trim();
            if !is_web_url(url) {
                continue;
            }
            let title = entry.title.trim();
            match self
                .entries
                .iter_mut()
                .find(|existing| existing.url.eq_ignore_ascii_case(url))
            {
                Some(existing) => {
                    if !title.is_empty() && existing.title != title {
                        existing.title = title.to_string();
                        touched = true;
                    }
                    if entry.added_at > existing.added_at {
                        existing.added_at = entry.added_at;
                        touched = true;
                    }
                }
                None => {
                    self.entries.push(BookmarkEntry {
                        url: url.to_string(),
                        title: title.to_string(),
                        added_at: entry.added_at,
                    });
                    touched = true;
                }
            }
        }
        if touched {
            self.entries.sort_by(|a, b| b.added_at.cmp(&a.added_at));
            self.entries.truncate(MAX_BOOKMARKS);
            self.save();
        }
        self.entries
            .iter()
            .filter(|entry| !previously_known.contains(&entry.url.to_ascii_lowercase()))
            .count()
    }

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        let mut text = String::new();
        for entry in &self.entries {
            text.push_str(&entry.added_at.to_string());
            text.push('\t');
            text.push_str(&escape_field(&entry.url));
            text.push('\t');
            text.push_str(&escape_field(&entry.title));
            text.push('\n');
        }
        write_atomic(path, &text);
    }

    #[cfg(test)]
    pub fn from_test_entries(entries: Vec<BookmarkEntry>) -> Self {
        Self {
            entries,
            path: None,
        }
    }
}

fn parse_bookmarks(text: &str) -> Vec<BookmarkEntry> {
    let mut entries = Vec::new();
    for line in text.lines() {
        let mut parts = line.splitn(3, '\t');
        let (Some(added_at), Some(url), Some(title)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Ok(added_at) = added_at.parse::<u64>() else {
            continue;
        };
        let url = unescape_field(url);
        if !is_web_url(&url) {
            continue;
        }
        entries.push(BookmarkEntry {
            url,
            title: unescape_field(title),
            added_at,
        });
        if entries.len() >= MAX_BOOKMARKS {
            break;
        }
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_bookmarks_without_duplicates() {
        let mut bookmarks = Bookmarks::from_test_entries(Vec::new());
        let items = vec![
            BookmarkEntry {
                url: "https://example.com/a".into(),
                title: "Example A".into(),
                added_at: 10,
            },
            BookmarkEntry {
                url: "https://example.com/a".into(),
                title: "Example A".into(),
                added_at: 10,
            },
            BookmarkEntry {
                url: "https://example.com/b".into(),
                title: "Example B".into(),
                added_at: 20,
            },
            BookmarkEntry {
                url: "javascript:alert(1)".into(),
                title: "Bad".into(),
                added_at: 30,
            },
        ];
        assert_eq!(bookmarks.merge(&items), 2);
        assert_eq!(bookmarks.entries().len(), 2);
        assert_eq!(bookmarks.entries()[0].url, "https://example.com/b");
        assert_eq!(bookmarks.merge(&items), 0);
    }
}
