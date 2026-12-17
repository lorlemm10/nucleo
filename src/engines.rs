use url::Url;
use url::form_urlencoded;

use crate::i18n::Language;

/// The two search engines available in the browser.
///
/// "Chrononium" is the name this browser uses for the search engine that
/// Chromium uses by default (Google). "Tor" is Tor Browser's default search
/// engine (DuckDuckGo).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineId {
    Tor,
    Chrononium,
}

impl EngineId {
    pub const ALL: [EngineId; 2] = [EngineId::Tor, EngineId::Chrononium];

    pub fn id(self) -> &'static str {
        match self {
            EngineId::Tor => "tor",
            EngineId::Chrononium => "chrononium",
        }
    }

    pub fn from_id(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "tor" | "duckduckgo" | "ddg" => Some(EngineId::Tor),
            "chrononium" | "chromium" | "google" => Some(EngineId::Chrononium),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            EngineId::Tor => "Tor",
            EngineId::Chrononium => "Chrononium",
        }
    }

    pub fn provider(self) -> &'static str {
        match self {
            EngineId::Tor => "DuckDuckGo",
            EngineId::Chrononium => "Google",
        }
    }

    pub fn tagline(self, language: Language) -> &'static str {
        match (self, language) {
            (EngineId::Tor, Language::En) => "DuckDuckGo · privacy",
            (EngineId::Tor, Language::Es) => "DuckDuckGo · privacidad",
            (EngineId::Chrononium, _) => "Google · Chromium",
        }
    }

    pub fn template(self) -> &'static str {
        match self {
            EngineId::Tor => "https://duckduckgo.com/?q={query}",
            EngineId::Chrononium => "https://www.google.com/search?q={query}",
        }
    }

    pub fn accent_hex(self) -> &'static str {
        match self {
            EngineId::Tor => "#a67cff",
            EngineId::Chrononium => "#5696ff",
        }
    }

    pub fn accent_rgb(self) -> (u8, u8, u8) {
        match self {
            EngineId::Tor => (166, 124, 255),
            EngineId::Chrononium => (86, 150, 255),
        }
    }

    pub fn placeholder(self, language: Language) -> String {
        match language {
            Language::En => format!(
                "Search with {} ({}) or type an address",
                self.name(),
                self.provider()
            ),
            Language::Es => format!(
                "Busca con {} ({}) o escribe una dirección",
                self.name(),
                self.provider()
            ),
        }
    }

    pub fn search_url(self, query: &str) -> String {
        let query = query.trim();
        let encoded: String = form_urlencoded::byte_serialize(query.as_bytes()).collect();
        self.template().replace("{query}", &encoded)
    }
}

/// Where the text typed in the address bar should take the active tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Start,
    Url(String),
}

const START_ALIASES: [&str; 5] = [
    "nucleo://start",
    "nucleo://home",
    "about:home",
    "about:start",
    "about:newtab",
];

/// Convert the contents of the address bar into a page to open.
///
/// - Empty text or a start alias opens the local start page.
/// - Explicit http/https/file URLs open directly.
/// - Host-like text (example.com, localhost:3000, 127.0.0.1) becomes a URL.
/// - Everything else becomes a search with the selected engine.
pub fn resolve_target(input: &str, engine: EngineId) -> Target {
    let text = input.trim();
    if text.is_empty() || START_ALIASES.contains(&text.to_ascii_lowercase().as_str()) {
        return Target::Start;
    }

    if !text.chars().any(char::is_whitespace) {
        if let Ok(url) = Url::parse(text) {
            if matches!(url.scheme(), "http" | "https" | "file") {
                return Target::Url(url.to_string());
            }
            // Unknown or unsafe schemes (javascript:, data:, etc.) are searched.
            if text.contains("://") {
                return Target::Url(engine.search_url(text));
            }
        }

        let lower = text.to_ascii_lowercase();
        let looks_local = lower == "localhost"
            || lower.starts_with("localhost:")
            || lower.starts_with("localhost/")
            || lower.starts_with("127.")
            || lower.starts_with("[::1]");
        let has_host_dot = text
            .split(['/', '?', '#'])
            .next()
            .map(|authority| {
                let host = authority.rsplit('@').next().unwrap_or(authority);
                let host = host.split(':').next().unwrap_or(host);
                host.contains('.') && !host.starts_with('.') && !host.ends_with('.')
            })
            .unwrap_or(false);

        if looks_local || has_host_dot {
            let scheme = if looks_local { "http://" } else { "https://" };
            let candidate = format!("{scheme}{text}");
            if let Ok(url) = Url::parse(&candidate) {
                if url.host().is_some() {
                    return Target::Url(url.to_string());
                }
            }
        }
    }

    Target::Url(engine.search_url(text))
}

/// A short host name for tabs and window titles.
pub fn host_title(url: &str, language: Language) -> String {
    Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(|host| host.to_string()))
        .map(|host| host.trim_start_matches("www.").to_string())
        .filter(|host| !host.is_empty())
        .unwrap_or_else(|| language.web_page().to_string())
}

/// Keep page titles compact for the tab strip and window caption.
pub fn clean_title(title: &str, language: Language) -> String {
    let collapsed = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return language.new_tab().to_string();
    }
    let mut chars = collapsed.chars();
    let shortened: String = chars.by_ref().take(72).collect();
    if chars.next().is_some() {
        format!("{shortened}…")
    } else {
        shortened
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_with_each_engine() {
        let tor = resolve_target("hola mundo", EngineId::Tor);
        let Target::Url(tor_url) = tor else {
            panic!("expected a URL");
        };
        assert!(tor_url.starts_with("https://duckduckgo.com/?q="));
        assert!(tor_url.contains("hola"));
        assert!(tor_url.contains("mundo"));

        let Target::Url(chrono_url) = resolve_target("rust lang", EngineId::Chrononium) else {
            panic!("expected a URL");
        };
        assert!(chrono_url.starts_with("https://www.google.com/search?q="));
    }

    #[test]
    fn opens_urls_and_hosts() {
        assert_eq!(
            resolve_target("https://example.com/a?b=1", EngineId::Tor),
            Target::Url("https://example.com/a?b=1".to_string())
        );
        assert_eq!(
            resolve_target("example.com/docs", EngineId::Tor),
            Target::Url("https://example.com/docs".to_string())
        );
        assert_eq!(
            resolve_target("localhost:3000", EngineId::Tor),
            Target::Url("http://localhost:3000/".to_string())
        );
    }

    #[test]
    fn start_aliases_and_unsafe_schemes() {
        assert_eq!(resolve_target("", EngineId::Tor), Target::Start);
        assert_eq!(resolve_target("nucleo://start", EngineId::Tor), Target::Start);
        let Target::Url(url) = resolve_target("javascript:alert(1)", EngineId::Tor) else {
            panic!("expected search URL");
        };
        assert!(url.starts_with("https://duckduckgo.com/?q="));
    }

    #[test]
    fn english_and_spanish_strings() {
        assert_eq!(
            EngineId::Tor.placeholder(Language::En),
            "Search with Tor (DuckDuckGo) or type an address"
        );
        assert_eq!(
            EngineId::Chrononium.placeholder(Language::Es),
            "Busca con Chrononium (Google) o escribe una dirección"
        );
        assert_eq!(EngineId::Tor.tagline(Language::En), "DuckDuckGo · privacy");
        assert_eq!(EngineId::Tor.tagline(Language::Es), "DuckDuckGo · privacidad");
        assert_eq!(clean_title("   ", Language::En), "New tab");
        assert_eq!(clean_title("   ", Language::Es), "Nueva pestaña");
        assert_eq!(host_title("not a url", Language::En), "Web page");
    }
}
