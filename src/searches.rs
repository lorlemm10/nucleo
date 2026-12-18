//! Previous searches imported from other browsers (`keyword_search_terms` in
//! Chromium and `moz_inputhistory` in Firefox). They are offered in the
//! address bar suggestions with their own icon.

use std::path::PathBuf;

use crate::config::{data_file, escape_field, unescape_field, write_atomic};
use crate::history::is_web_url;

pub const MAX_SEARCHES: usize = 1000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchEntry {
    pub term: String,
    pub url: String,
    pub title: String,
    /// Seconds since the Unix epoch.
    pub last_used: u64,
}

pub struct SearchTerms {
    entries: Vec<SearchEntry>,
    path: Option<PathBuf>,
}

impl SearchTerms {
    pub fn load() -> Self {
        let path = data_file("searches.txt");
        let entries = path
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|text| parse_searches(&text))
            .unwrap_or_default();
        Self { entries, path }
    }

    pub fn entries(&self) -> &[SearchEntry] {
        &self.entries
    }

    /// Merge imported searches. The same term (ignoring case) is stored once
    /// and keeps the newest URL and time. Returns how many new terms remain.
    pub fn merge(&mut self, incoming: &[SearchEntry]) -> usize {
        let previously_known: std::collections::HashSet<String> = self
            .entries
            .iter()
            .map(|entry| entry.term.to_lowercase())
            .collect();
        let mut touched = false;
        for entry in incoming {
            let term = entry.term.trim();
            if term.is_empty() || !is_web_url(&entry.url) {
                continue;
            }
            let key = term.to_lowercase();
            match self
                .entries
                .iter_mut()
                .find(|existing| existing.term.to_lowercase() == key)
            {
                Some(existing) => {
                    if entry.last_used >= existing.last_used {
                        existing.term = term.to_string();
                        existing.url = entry.url.clone();
                        existing.title = entry.title.clone();
                        existing.last_used = entry.last_used;
                        touched = true;
                    }
                }
                None => {
                    self.entries.push(SearchEntry {
                        term: term.to_string(),
                        url: entry.url.clone(),
                        title: entry.title.clone(),
                        last_used: entry.last_used,
                    });
                    touched = true;
                }
            }
        }
        if touched {
            self.entries.sort_by(|a, b| b.last_used.cmp(&a.last_used));
            self.entries.truncate(MAX_SEARCHES);
            self.save();
        }
        self.entries
            .iter()
            .filter(|entry| !previously_known.contains(&entry.term.to_lowercase()))
            .count()
    }

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        let mut text = String::new();
        for entry in &self.entries {
            text.push_str(&entry.last_used.to_string());
            text.push('\t');
            text.push_str(&escape_field(&entry.term));
            text.push('\t');
            text.push_str(&escape_field(&entry.url));
            text.push('\t');
            text.push_str(&escape_field(&entry.title));
            text.push('\n');
        }
        write_atomic(path, &text);
    }

    #[cfg(test)]
    pub fn from_test_entries(entries: Vec<SearchEntry>) -> Self {
        Self {
            entries,
            path: None,
        }
    }
}

fn parse_searches(text: &str) -> Vec<SearchEntry> {
    let mut entries = Vec::new();
    for line in text.lines() {
        let mut parts = line.splitn(4, '\t');
        let (Some(last_used), Some(term), Some(url), Some(title)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Ok(last_used) = last_used.parse::<u64>() else {
            continue;
        };
        let term = unescape_field(term);
        let url = unescape_field(url);
        if term.trim().is_empty() || !is_web_url(&url) {
            continue;
        }
        entries.push(SearchEntry {
            term,
            url,
            title: unescape_field(title),
            last_used,
        });
        if entries.len() >= MAX_SEARCHES {
            break;
        }
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_searches_without_duplicates() {
        let mut searches = SearchTerms::from_test_entries(Vec::new());
        let items = vec![
            SearchEntry {
                term: "rust lang".into(),
                url: "https://www.google.com/search?q=rust+lang".into(),
                title: "rust lang - Google Search".into(),
                last_used: 10,
            },
            SearchEntry {
                term: "Rust Lang".into(),
                url: "https://www.google.com/search?q=rust+lang".into(),
                title: "rust lang - Google Search".into(),
                last_used: 20,
            },
            SearchEntry {
                term: "nucleo".into(),
                url: "https://duckduckgo.com/?q=nucleo".into(),
                title: "nucleo at DuckDuckGo".into(),
                last_used: 15,
            },
        ];
        assert_eq!(searches.merge(&items), 2);
        assert_eq!(searches.entries().len(), 2);
        assert_eq!(searches.entries()[0].term, "Rust Lang");
        assert_eq!(searches.entries()[0].last_used, 20);
        assert_eq!(searches.merge(&items), 0);
    }
}
