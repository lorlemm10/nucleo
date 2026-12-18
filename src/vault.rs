//! Local vault for imported passwords and personal data (autofill values).
//! The whole file is encrypted with Windows DPAPI, tied to the current user.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use url::Url;

use crate::config;
use crate::crypt;
use crate::pages::json_string;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewLogin {
    pub url: String,
    pub username: String,
    pub password: String,
    /// Name of the page or app the login belongs to (CSV `name` column or the
    /// page title found in the browser history).
    pub page_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewPersonal {
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedLogin {
    pub id: u64,
    pub source: String,
    pub url: String,
    pub username: String,
    pub password: String,
    pub page_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersonalEntry {
    pub id: u64,
    pub source: String,
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, Default)]
pub struct Vault {
    pub logins: Vec<SavedLogin>,
    pub personal: Vec<PersonalEntry>,
    next_id: u64,
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn vault_path() -> Option<PathBuf> {
    config::data_file("vault.dat")
}

fn login_key(url: &str, username: &str) -> String {
    format!(
        "{}\u{1f}{}",
        url.trim().to_ascii_lowercase(),
        username.trim()
    )
}

fn personal_key(label: &str, value: &str) -> String {
    format!("{}\u{1f}{}", label.trim().to_ascii_lowercase(), value.trim())
}

impl Vault {
    pub fn load() -> Self {
        let Some(path) = vault_path() else {
            return Self::default();
        };
        let Ok(bytes) = std::fs::read(&path) else {
            return Self::default();
        };
        let Ok(plain) = crypt::dpapi_unprotect(&bytes) else {
            return Self::default();
        };
        let text = String::from_utf8_lossy(&plain);
        let mut vault = Self::default();
        for line in text.lines() {
            let parts: Vec<String> = line
                .split('\t')
                .map(|part| config::unescape_field(part))
                .collect();
            if parts.len() < 5 {
                continue;
            }
            let Ok(id) = parts[1].parse::<u64>() else {
                continue;
            };
            vault.next_id = vault.next_id.max(id + 1);
            match parts[0].as_str() {
                "L" if parts.len() >= 6 => vault.logins.push(SavedLogin {
                    id,
                    source: parts[2].clone(),
                    url: parts[3].clone(),
                    username: parts[4].clone(),
                    password: parts[5].clone(),
                    page_name: parts.get(6).cloned().unwrap_or_default(),
                }),
                "P" => vault.personal.push(PersonalEntry {
                    id,
                    source: parts[2].clone(),
                    label: parts[3].clone(),
                    value: parts[4].clone(),
                }),
                _ => {}
            }
        }
        vault
    }

    pub fn save(&self) {
        let Some(path) = vault_path() else {
            return;
        };
        let Some(parent) = path.parent() else {
            return;
        };
        if std::fs::create_dir_all(parent).is_err() {
            return;
        }
        let mut text = String::new();
        for login in &self.logins {
            text.push_str(&format!(
                "L\t{}\t{}\t{}\t{}\t{}\t{}\n",
                login.id,
                config::escape_field(&login.source),
                config::escape_field(&login.url),
                config::escape_field(&login.username),
                config::escape_field(&login.password),
                config::escape_field(&login.page_name),
            ));
        }
        for entry in &self.personal {
            text.push_str(&format!(
                "P\t{}\t{}\t{}\t{}\n",
                entry.id,
                config::escape_field(&entry.source),
                config::escape_field(&entry.label),
                config::escape_field(&entry.value),
            ));
        }
        let Ok(encrypted) = crypt::dpapi_protect(text.as_bytes()) else {
            return;
        };
        let stamp = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temporary = path.with_extension(format!("tmp{}-{stamp}", std::process::id()));
        if std::fs::write(&temporary, &encrypted).is_err() {
            let _ = std::fs::remove_file(&temporary);
            return;
        }
        if std::fs::rename(&temporary, &path).is_err() {
            let _ = std::fs::write(&path, &encrypted);
            let _ = std::fs::remove_file(&temporary);
        }
    }

    /// Add imported logins, skipping exact duplicates and empty entries. A
    /// newer password for the same site and username replaces the old one.
    /// Returns the number of new or updated logins stored.
    pub fn add_logins(&mut self, source: &str, items: &[NewLogin]) -> usize {
        let mut added = 0usize;
        for item in items {
            let url = item.url.trim();
            let password = item.password.as_str();
            if url.is_empty() || password.is_empty() {
                continue;
            }
            let key = login_key(url, &item.username);
            let page_name = item.page_name.trim();
            if let Some(existing) = self
                .logins
                .iter_mut()
                .find(|login| login_key(&login.url, &login.username) == key)
            {
                let mut changed = false;
                if existing.password != password {
                    existing.password = password.to_string();
                    // The newest source wins when the password itself changes;
                    // an identical login from another source is just a duplicate.
                    existing.source = source.to_string();
                    changed = true;
                }
                if existing.url != url {
                    existing.url = url.to_string();
                    changed = true;
                }
                if existing.page_name.trim().is_empty() && !page_name.is_empty() {
                    existing.page_name = page_name.to_string();
                    changed = true;
                }
                if changed {
                    added += 1;
                }
                continue;
            }
            if self.logins.len() >= 2000 {
                continue;
            }
            let id = self.next_id.max(1);
            self.next_id = id + 1;
            self.logins.push(SavedLogin {
                id,
                source: source.to_string(),
                url: url.to_string(),
                username: item.username.clone(),
                password: password.to_string(),
                page_name: page_name.to_string(),
            });
            added += 1;
        }
        added
    }

    pub fn add_personal(&mut self, source: &str, items: &[NewPersonal]) -> usize {
        let mut known: std::collections::HashSet<String> = self
            .personal
            .iter()
            .map(|entry| personal_key(&entry.label, &entry.value))
            .collect();
        let mut added = 0usize;
        for item in items {
            let value = item.value.trim();
            if value.is_empty() || value.len() > 500 || self.personal.len() >= 2000 {
                continue;
            }
            let label = if item.label.trim().is_empty() {
                "data"
            } else {
                item.label.trim()
            };
            if !known.insert(personal_key(label, value)) {
                continue;
            }
            let id = self.next_id.max(1);
            self.next_id = id + 1;
            self.personal.push(PersonalEntry {
                id,
                source: source.to_string(),
                label: label.to_string(),
                value: value.to_string(),
            });
            added += 1;
        }
        added
    }

    pub fn delete_login(&mut self, id: u64) -> bool {
        let before = self.logins.len();
        self.logins.retain(|login| login.id != id);
        let changed = self.logins.len() != before;
        if changed {
            self.save();
        }
        changed
    }

    pub fn delete_personal(&mut self, id: u64) -> bool {
        let before = self.personal.len();
        self.personal.retain(|entry| entry.id != id);
        let changed = self.personal.len() != before;
        if changed {
            self.save();
        }
        changed
    }

    pub fn clear(&mut self) -> bool {
        let changed = !self.logins.is_empty() || !self.personal.is_empty();
        self.logins.clear();
        self.personal.clear();
        if changed {
            self.save();
        }
        changed
    }

    /// JavaScript injected after a page loads when there are saved logins for
    /// that site. It shows a small "Fill with Núcleo" button and fills the
    /// login form (and personal data fields) only when clicked.
    pub fn fill_script(&self, page_url: &str) -> Option<String> {
        let page = Url::parse(page_url).ok()?;
        let host = page.host_str()?.to_ascii_lowercase();
        let secure = page.scheme() == "https";
        let mut matches: Vec<&SavedLogin> = self
            .logins
            .iter()
            .filter(|login| {
                let Ok(login_url) = Url::parse(&login.url) else {
                    return false;
                };
                if login_url.scheme() == "https" && !secure {
                    return false;
                }
                login_url
                    .host_str()
                    .map(|login_host| host_matches(&host, &login_host.to_ascii_lowercase()))
                    .unwrap_or(false)
            })
            .collect();
        if matches.is_empty() {
            return None;
        }
        matches.sort_by(|a, b| b.id.cmp(&a.id));
        let mut logins_js = String::new();
        for login in matches.iter().take(8) {
            logins_js.push_str(&format!(
                "{{u:{},p:{}}},",
                json_string(&login.username),
                json_string(&login.password)
            ));
        }
        let mut personal_js = String::new();
        for entry in self.personal.iter().take(60) {
            personal_js.push_str(&format!(
                "{{l:{},v:{}}},",
                json_string(&entry.label),
                json_string(&entry.value)
            ));
        }
        Some(build_fill_script(&logins_js, &personal_js))
    }
}

/// True when `page_host` is `login_host` or a subdomain of it. A login saved
/// for a deeper host (for example `accounts.google.com`) is never offered on
/// its parent domain (`google.com`). A `www.` login also matches the bare
/// domain.
fn host_matches(page_host: &str, login_host: &str) -> bool {
    let page = page_host.trim().trim_end_matches('.').to_ascii_lowercase();
    let login = login_host.trim().trim_end_matches('.').to_ascii_lowercase();
    if page.is_empty() || login.is_empty() {
        return false;
    }
    if page == login || page.ends_with(&format!(".{login}")) {
        return true;
    }
    if let Some(base) = login.strip_prefix("www.") {
        return page == base || page.ends_with(&format!(".{base}"));
    }
    false
}

fn build_fill_script(logins: &str, personal: &str) -> String {
    format!(
        r#"(function () {{
  try {{
    if (window.top !== window) return;
    if (window.__nucleoFillReady) return;
    window.__nucleoFillReady = true;
    var logins = [{logins}];
    var personal = [{personal}];
    if (!logins.length) return;

    function visible(el) {{
      if (!el) return false;
      var r = el.getBoundingClientRect();
      var s = getComputedStyle(el);
      return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none';
    }}
    function setValue(el, value) {{
      try {{
        var proto = el.tagName === 'TEXTAREA' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
        var desc = Object.getOwnPropertyDescriptor(proto, 'value');
        if (desc && desc.set) desc.set.call(el, value); else el.value = value;
        el.dispatchEvent(new Event('input', {{ bubbles: true }}));
        el.dispatchEvent(new Event('change', {{ bubbles: true }}));
        return true;
      }} catch (_) {{ return false; }}
    }}
    function inputs() {{
      return Array.prototype.slice.call(document.querySelectorAll('input')).filter(function (el) {{
        var t = (el.type || 'text').toLowerCase();
        if (['hidden','checkbox','radio','submit','button','file','image','range','color'].indexOf(t) !== -1) return false;
        if (el.disabled || el.readOnly) return false;
        return visible(el);
      }});
    }}
    function looksLike(el, words) {{
      var hint = ((el.name || '') + ' ' + (el.id || '') + ' ' + (el.placeholder || '') + ' ' + (el.autocomplete || '') + ' ' + (el.getAttribute('aria-label') || '')).toLowerCase();
      for (var i = 0; i < words.length; i++) if (hint.indexOf(words[i]) !== -1) return true;
      return false;
    }}
    function fillLogin() {{
      var all = inputs();
      var pass = all.filter(function (el) {{ return (el.type || '').toLowerCase() === 'password'; }})[0];
      var user = all.filter(function (el) {{
        var t = (el.type || 'text').toLowerCase();
        return t !== 'password' && (t === 'email' || looksLike(el, ['email','user','login','identifier','account','phone','correo','usuario']));
      }})[0];
      if (!pass && !user) {{
        var textInputs = all.filter(function (el) {{ var t = (el.type || 'text').toLowerCase(); return t === 'email' || t === 'text' || t === 'tel'; }});
        user = textInputs[0];
      }}
      var filled = false;
      var login = logins[0];
      if (user && login.u) filled = setValue(user, login.u) || filled;
      if (pass && login.p) filled = setValue(pass, login.p) || filled;
      if (!filled) return;
      if (pass) {{
        try {{ pass.focus(); }} catch (_) {{}}
        try {{ pass.dispatchEvent(new Event('focus', {{ bubbles: true }})); }} catch (_) {{}}
      }}
      toast('Núcleo: usuario y contraseña rellenados');
    }}
    function fillPersonal() {{
      var filled = 0;
      var all = inputs();
      var used = {{}};
      function labelKind(l, kind) {{
        if (kind === 'email') return l.indexOf('email') !== -1 || l.indexOf('correo') !== -1 || l === 'identifier';
        if (kind === 'phone') return /phone|tel|mobile|celular|telefono|teléfono/.test(l);
        if (kind === 'name') return /name|nombre|given|family|last|first|apellido|full/.test(l);
        if (kind === 'zip') return /zip|postal|(^|[^a-z])cp([^a-z]|$)|código postal|codigo postal/.test(l);
        if (kind === 'city') return /city|ciudad|town|localidad/.test(l);
        if (kind === 'country') return /country|país|pais/.test(l);
        if (kind === 'state') return /state|province|region|provincia|estado/.test(l);
        if (kind === 'street') return /address|street|direcci|calle|addr/.test(l) && !/city|ciudad|zip|postal|country|pais|país|state|province|region/.test(l);
        return false;
      }}
      function pick(kind) {{
        for (var i = 0; i < personal.length; i++) {{
          if (used[i]) continue;
          var v = personal[i].v || '';
          var l = (personal[i].l || '').toLowerCase();
          var isEmail = /^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(v);
          var isPhone = /^[+()\d\s-]{{7,}}$/.test(v);
          if (kind === 'email' && (isEmail || labelKind(l, 'email'))) {{ used[i] = true; return v; }}
          if (kind === 'phone' && (isPhone || labelKind(l, 'phone'))) {{ used[i] = true; return v; }}
          if (kind === 'name' && !isEmail && !isPhone && v.length <= 80 && labelKind(l, 'name')) {{ used[i] = true; return v; }}
          if (kind === 'zip' && !isEmail && !isPhone && labelKind(l, 'zip')) {{ used[i] = true; return v; }}
          if (kind === 'city' && !isEmail && !isPhone && labelKind(l, 'city')) {{ used[i] = true; return v; }}
          if (kind === 'country' && !isEmail && !isPhone && labelKind(l, 'country')) {{ used[i] = true; return v; }}
          if (kind === 'state' && !isEmail && !isPhone && labelKind(l, 'state')) {{ used[i] = true; return v; }}
          if (kind === 'street' && !isEmail && !isPhone && labelKind(l, 'street')) {{ used[i] = true; return v; }}
        }}
        if (kind === 'street') {{
          for (var j = 0; j < personal.length; j++) {{
            if (used[j]) continue;
            var v2 = personal[j].v || '';
            var l2 = (personal[j].l || '').toLowerCase();
            if (!/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(v2) && !/^[+()\d\s-]{{7,}}$/.test(v2) && /address|street|city|postal|zip|country|region|state|direcci|ciudad|cp|provincia|país|pais/i.test(l2)) {{ used[j] = true; return v2; }}
          }}
        }}
        return null;
      }}
      all.forEach(function (el) {{
        var t = (el.type || 'text').toLowerCase();
        var kind = null;
        if (t === 'email' || looksLike(el, ['email','correo','mail'])) kind = 'email';
        else if (t === 'tel' || looksLike(el, ['tel','phone','telefono','teléfono','mobile','celular'])) kind = 'phone';
        else if (looksLike(el, ['zip','postal','city','address','street','ciudad','direccion','dirección','calle','cp','country','pais','país','province','state'])) {{
          if (looksLike(el, ['zip','postal','cp'])) kind = 'zip';
          else if (looksLike(el, ['city','ciudad','town','localidad'])) kind = 'city';
          else if (looksLike(el, ['country','pais','país'])) kind = 'country';
          else if (looksLike(el, ['state','province','region','provincia'])) kind = 'state';
          else kind = 'street';
        }}
        else if (looksLike(el, ['name','nombre','apellido','surname','given','family'])) kind = 'name';
        if (!kind) return;
        var value = pick(kind);
        if (value !== null && setValue(el, value)) filled++;
      }});
      // If the form only has generic text inputs, use the first name/street value.
      if (!filled) {{
        var generic = all.filter(function (el) {{ return (el.type || 'text').toLowerCase() === 'text'; }});
        for (var i = 0; i < generic.length; i++) {{
          var value = pick('name');
          if (value === null) value = pick('street');
          if (value === null) break;
          if (setValue(generic[i], value)) filled++;
        }}
      }}
      toast(filled ? 'Núcleo: datos personales rellenados' : 'Núcleo: no se encontraron campos para tus datos');
    }}
    function toast(text) {{
      var el = document.getElementById('nucleo-fill-toast');
      if (!el) {{
        el = document.createElement('div');
        el.id = 'nucleo-fill-toast';
        el.style.cssText = 'position:fixed;bottom:64px;right:16px;z-index:2147483647;background:#1c2536;color:#f1f5fa;font:13px system-ui,sans-serif;padding:8px 12px;border-radius:8px;box-shadow:0 4px 16px rgba(0,0,0,.35);transition:opacity .3s;';
        document.documentElement.appendChild(el);
      }}
      el.textContent = text;
      el.style.opacity = '1';
      clearTimeout(window.__nucleoToastTimer);
      window.__nucleoToastTimer = setTimeout(function () {{ el.style.opacity = '0'; }}, 2600);
    }}
    function addChip(label, bottom, onClick) {{
      var b = document.createElement('button');
      b.type = 'button';
      b.id = 'nucleo-fill-' + bottom;
      b.textContent = label;
      b.style.cssText = 'position:fixed;bottom:' + bottom + 'px;right:16px;z-index:2147483647;background:#e9653b;color:#fff;border:0;border-radius:10px;padding:9px 13px;font:600 13px system-ui,sans-serif;cursor:pointer;box-shadow:0 4px 16px rgba(0,0,0,.3);';
      b.addEventListener('click', function (ev) {{ ev.preventDefault(); ev.stopPropagation(); onClick(); }});
      document.documentElement.appendChild(b);
    }}
    function add() {{
      if (document.body && !document.getElementById('nucleo-fill-24')) addChip('Rellenar con Núcleo', 24, fillLogin);
      if (document.body && personal.length && !document.getElementById('nucleo-fill-64')) addChip('Rellenar datos', 64, fillPersonal);
    }}
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', add, {{ once: true }}); else add();
    setTimeout(add, 900);
    setTimeout(add, 2500);
  }} catch (_) {{}}
}})();"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deduplicates_and_matches_hosts() {
        let mut vault = Vault::default();
        let items = vec![
            NewLogin { url: "https://accounts.google.com/v3/signin".into(), username: "a@example.com".into(), password: "secret".into(), page_name: "Google".into() },
            NewLogin { url: "https://accounts.google.com/v3/signin".into(), username: "a@example.com".into(), password: "secret".into(), page_name: "Google".into() },
            NewLogin { url: "https://github.com/login".into(), username: "octo".into(), password: "".into(), page_name: "GitHub".into() },
        ];
        assert_eq!(vault.add_logins("Google Chrome", &items), 1);
        assert_eq!(vault.add_personal("Firefox", &[NewPersonal { label: "email".into(), value: "a@example.com".into() }]), 1);
        let script = vault.fill_script("https://accounts.google.com/ServiceLogin").unwrap();
        assert!(script.contains("a@example.com"));
        assert!(script.contains("secret"));
        assert!(vault.fill_script("https://example.org/").is_none());
        assert!(host_matches("mail.google.com", "google.com"));
        assert!(!host_matches("notgoogle.com", "google.com"));
        assert!(!host_matches("google.com", "accounts.google.com"));
        assert!(host_matches("www.example.com", "example.com"));
        assert!(host_matches("example.com", "www.example.com"));
        assert!(vault.fill_script("http://accounts.google.com/").is_none());
        assert_eq!(
            vault.add_logins(
                "Google Chrome",
                &[NewLogin { url: "https://accounts.google.com/v3/signin".into(), username: "a@example.com".into(), password: "new-secret".into(), page_name: "Google".into() }]
            ),
            1
        );
        assert_eq!(vault.logins.len(), 1);
        assert_eq!(vault.logins[0].password, "new-secret");
        assert_eq!(vault.logins[0].page_name, "Google");
        // The same login from another source is a duplicate, not an update.
        assert_eq!(
            vault.add_logins(
                "CSV",
                &[NewLogin { url: "https://accounts.google.com/v3/signin".into(), username: "a@example.com".into(), password: "new-secret".into(), page_name: "Google".into() }]
            ),
            0
        );
        assert_eq!(vault.logins[0].source, "Google Chrome");
    }
}
