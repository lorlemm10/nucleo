//! Built-in AI Assistant.
//!
//! Uses Google Gemini's native streaming endpoint (`:streamGenerateContent`
//! with Server-Sent Events) by default, and any other OpenAI-compatible
//! endpoint (Groq, OpenRouter, a local server, ...) when `ai_base_url` is set
//! in `config.txt`. Without an API key, page summaries and key points still
//! work with a local extractive summarizer.

use crate::i18n::Language;
use crate::json::Json;
use crate::pages::json_string;

/// Lightweight Gemini model with thinking disabled. Google retired
/// `gemini-2.5-flash-lite` for new API keys, so the current Flash-Lite model
/// is the default; the 2.5 names stay in the fallback chain.
pub const DEFAULT_MODEL: &str = "gemini-3.5-flash-lite";
const GEMINI_API_ROOT: &str = "https://generativelanguage.googleapis.com/v1beta";
const GEMINI_FALLBACK_MODELS: [&str; 3] = ["gemini-2.5-flash-lite", "gemini-2.5-flash", "gemini-3.5-flash"];
/// Strict maximum size of the plain-text page context sent to the model.
pub const MAX_CONTEXT_CHARS: usize = 3_000;
const MAX_HISTORY_TURNS: usize = 12;

/// Script that extracts the readable text of the active page and returns it
/// as Base64. Fields are joined with U+0001: title, url, selection, text.
pub const PAGE_TEXT_SCRIPT: &str = r#"(function () {
  try {
    function clean(value) {
      return String(value || '').replace(/\u0001/g, ' ').replace(/\u0000/g, ' ').trim();
    }
    var selection = '';
    try { selection = String(window.getSelection ? window.getSelection() : ''); } catch (_) {}
    var root = document.querySelector('article, main, [role="main"]') || document.body || document.documentElement;
    var text = '';
    if (root) {
      var clone = root.cloneNode(true);
      var junk = clone.querySelectorAll('script,style,noscript,svg,nav,header,footer,aside,form,iframe,template,button,select,textarea,[aria-hidden="true"],[role="navigation"],[role="banner"],[role="contentinfo"],[role="complementary"]');
      for (var i = 0; i < junk.length; i++) {
        if (junk[i].parentNode) junk[i].parentNode.removeChild(junk[i]);
      }
      text = clone.innerText || clone.textContent || '';
      if (!text || text.length < 120) {
        text = (document.body && (document.body.innerText || document.body.textContent)) || text;
      }
    }
    text = clean(text)
      .replace(/[ \t\f\v]+/g, ' ')
      .replace(/\s*\n\s*/g, '\n')
      .replace(/\n{3,}/g, '\n\n');
    if (text.length > 12000) text = text.slice(0, 12000);
    selection = clean(selection).slice(0, 3000);
    var payload = [
      clean(document.title || '').slice(0, 300),
      clean(location.href || '').slice(0, 2000),
      selection,
      text
    ].join('\u0001');
    var bytes = new TextEncoder().encode(payload);
    var binary = '';
    for (var offset = 0; offset < bytes.length; offset += 0x8000) {
      binary += String.fromCharCode.apply(null, bytes.subarray(offset, offset + 0x8000));
    }
    return btoa(binary);
  } catch (_) {
    return '';
  }
})()"#;

/// Resolved Assistant connection settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiSettings {
    pub api_key: String,
    pub model: String,
    pub base_url: String,
    /// True when no custom endpoint was configured and Google Gemini is used.
    pub gemini: bool,
}

impl AiSettings {
    pub fn resolve(saved_key: &str, saved_model: &str, saved_base: &str) -> Self {
        let env = |names: &[&str]| -> String {
            for name in names {
                if let Ok(value) = std::env::var(name) {
                    let value = value.trim().to_string();
                    if !value.is_empty() {
                        return value;
                    }
                }
            }
            String::new()
        };
        let base_url = if !saved_base.trim().is_empty() {
            saved_base.trim().trim_end_matches('/').to_string()
        } else {
            env(&["NUCLEO_AI_BASE_URL", "OPENAI_BASE_URL"])
                .trim_end_matches('/')
                .to_string()
        };
        let mut gemini = false;
        if base_url.is_empty() {
            gemini = true;
        } else if base_url.to_ascii_lowercase().contains("generativelanguage.googleapis.com") {
            gemini = true;
        }
        // Only pair Google keys with the Gemini endpoint and OpenAI keys
        // with a custom endpoint, so an unrelated env variable cannot
        // hijack the Assistant or block the local fallback.
        let api_key = if !saved_key.trim().is_empty() {
            saved_key.trim().to_string()
        } else if gemini {
            env(&["NUCLEO_AI_KEY", "GEMINI_API_KEY", "GOOGLE_API_KEY"])
        } else {
            env(&["NUCLEO_AI_KEY", "OPENAI_API_KEY"])
        };
        let mut model = if !saved_model.trim().is_empty() {
            saved_model.trim().to_string()
        } else {
            env(&["NUCLEO_AI_MODEL"])
        };
        if model.is_empty() {
            model = if gemini {
                DEFAULT_MODEL.to_string()
            } else {
                "gpt-4o-mini".to_string()
            };
        }
        Self {
            api_key,
            model,
            base_url,
            gemini,
        }
    }

    pub fn configured(&self) -> bool {
        !self.api_key.is_empty()
    }

    /// Streaming URL for the selected provider and model. Gemini uses its
    /// native SSE endpoint; custom endpoints use OpenAI-compatible streaming.
    pub fn endpoint(&self) -> String {
        if self.gemini {
            return format!(
                "{GEMINI_API_ROOT}/models/{}:streamGenerateContent?alt=sse",
                self.model
            );
        }
        let base = self.base_url.trim_end_matches('/');
        if base.ends_with("/chat/completions") {
            base.to_string()
        } else {
            format!("{base}/chat/completions")
        }
    }

    pub fn stream_endpoint(&self, model: &str) -> String {
        if self.gemini {
            format!("{GEMINI_API_ROOT}/models/{model}:streamGenerateContent?alt=sse")
        } else {
            self.endpoint()
        }
    }

    /// Provider name shown in the Assistant panel.
    pub fn provider_label(&self) -> String {
        if self.gemini {
            if self.model.eq_ignore_ascii_case(DEFAULT_MODEL) {
                "Gemini".to_string()
            } else {
                format!("Gemini · {}", self.model)
            }
        } else {
            self.model.clone()
        }
    }
}

// ── Prompts ──────────────────────────────────────────────────────────────────

/// High-level Assistant actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Summarize,
    KeyPoints,
    Translate,
    Chat,
}

/// One previous turn sent back to the model.
#[derive(Clone, Debug)]
pub struct HistoryTurn {
    pub from_user: bool,
    pub text: String,
}

fn system_prompt(language: Language) -> &'static str {
    match language {
        Language::En => "You are the built-in Assistant of Núcleo, a fast desktop web browser. Answer clearly and concisely in English. Use plain text: short paragraphs and lines that start with \"• \" for lists. Do not use Markdown symbols, code fences, headings with # or bold markers. Base answers about the current page only on the provided page content; if the content does not contain the answer, say so and offer what you know. Do not invent facts, links or quotes.",
        Language::Es => "Eres el Asistente integrado de Núcleo, un navegador de escritorio rápido. Responde en español, con claridad y de forma concisa. Usa texto plano: párrafos cortos y líneas que empiecen por \"• \" para las listas. No uses símbolos de Markdown, bloques de código, encabezados con # ni negritas. Cuando respondas sobre la página actual, básate solo en el contenido proporcionado; si el contenido no tiene la respuesta, dilo y ofrece lo que sepas. No inventes datos, enlaces ni citas.",
    }
}

/// Cut text to `max_chars` without splitting a UTF-8 character.
fn clip_chars(text: &str, max_chars: usize) -> &str {
    match text.char_indices().nth(max_chars) {
        Some((index, _)) => &text[..index],
        None => text,
    }
}

/// Build the page context as plain text and cut it strictly to `max_chars`
/// characters (including title, URL, selection and page text).
fn page_block(title: &str, url: &str, text: &str, selection: &str, max_chars: usize) -> String {
    let title = clean_text(title);
    let url = clean_text(url);
    let selection = clean_text(selection);
    let text = clean_text(text);
    let mut out = String::new();
    if !title.trim().is_empty() {
        out.push_str("Title: ");
        out.push_str(clip_chars(title.trim(), 200));
        out.push('\n');
    }
    if !url.trim().is_empty() {
        out.push_str("URL: ");
        out.push_str(clip_chars(url.trim(), 500));
        out.push('\n');
    }
    if !selection.trim().is_empty() {
        out.push_str("Selected text:\n");
        out.push_str(selection.trim());
        out.push('\n');
    }
    if !text.trim().is_empty() {
        out.push_str("Page content:\n");
        out.push_str(text.trim());
    }
    let out = out.trim_end().to_string();
    if out.chars().count() <= max_chars {
        return out;
    }
    let marker = "\n[content shortened]";
    let keep = max_chars.saturating_sub(marker.chars().count());
    format!("{}{}", clip_chars(&out, keep), marker)
}

/// Build the system prompt and message list for a request.
pub fn build_messages(
    language: Language,
    task: Task,
    page_title: &str,
    page_url: &str,
    page_text: &str,
    selection: &str,
    question: &str,
    history: &[HistoryTurn],
) -> (String, Vec<(String, String)>) {
    // Keep the most recent turns, but never send more than MAX_CONTEXT_CHARS
    // characters of chat history in total.
    let mut history_budget = MAX_CONTEXT_CHARS;
    let mut history_messages: Vec<(String, String)> = Vec::new();
    for turn in history.iter().rev().take(MAX_HISTORY_TURNS) {
        if history_budget == 0 {
            break;
        }
        let role = if turn.from_user { "user" } else { "assistant" };
        let text = clip_chars(turn.text.trim(), history_budget);
        if text.is_empty() {
            continue;
        }
        history_budget -= text.chars().count();
        history_messages.push((role.to_string(), text.to_string()));
    }
    history_messages.reverse();
    let mut messages = history_messages;
    let context = page_block(page_title, page_url, page_text, selection, MAX_CONTEXT_CHARS);
    let user = match task {
        Task::Summarize => match language {
            Language::En => format!(
                "{context}\n\nSummarize this page in 3 to 5 sentences. Start with the main idea, then the most important details. Do not add a heading.",
            ),
            Language::Es => format!(
                "{context}\n\nResume esta página en 3 a 5 frases. Empieza por la idea principal y luego los detalles más importantes. No añadas ningún título.",
            ),
        },
        Task::KeyPoints => match language {
            Language::En => format!(
                "{context}\n\nList the 5 to 8 most important key points of this page. One point per line, each starting with \"• \". Do not add a heading.",
            ),
            Language::Es => format!(
                "{context}\n\nEnumera los 5 a 8 puntos clave más importantes de esta página. Un punto por línea, cada uno empezando por \"• \". No añadas ningún título.",
            ),
        },
        Task::Translate => {
            let target = match language {
                Language::En => "English",
                Language::Es => "Spanish",
            };
            format!(
                "{context}\n\nTranslate the provided page content into {target}. Keep the meaning and the structure, and return only the translation without comments.",
            )
        }
        Task::Chat => {
            let mut prompt = String::new();
            if !context.is_empty() {
                prompt.push_str(&context);
                prompt.push_str("\n\n");
            }
            let q = question.trim();
            if !q.is_empty() {
                prompt.push_str(q);
            }
            prompt
        }
    };
    messages.push(("user".to_string(), user));
    (system_prompt(language).to_string(), messages)
}

// ── Network request ──────────────────────────────────────────────────────────

fn extract_content(json: &Json) -> Option<String> {
    let choices = json.get("choices")?.as_array()?;
    let first = choices.first()?;
    let message = first.get("message")?;
    let content = message.get("content")?;
    match content {
        Json::String(text) => Some(text.trim().to_string()),
        Json::Array(parts) => {
            let mut out = String::new();
            for part in parts {
                if let Some(text) = part.get("text").and_then(|value| value.as_str()) {
                    out.push_str(text);
                }
            }
            let out = out.trim().to_string();
            (!out.is_empty()).then_some(out)
        }
        _ => None,
    }
}

fn extract_gemini_content(json: &Json) -> Option<String> {
    let candidates = json.get("candidates")?.as_array()?;
    let first = candidates.first()?;
    let parts = first.get("content")?.get("parts")?.as_array()?;
    let mut out = String::new();
    for part in parts {
        if part
            .get("thought")
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
        {
            continue;
        }
        if let Some(text) = part.get("text").and_then(|value| value.as_str()) {
            out.push_str(text);
        }
    }
    (!out.is_empty()).then_some(out)
}

fn extract_openai_delta(json: &Json) -> Option<String> {
    let choices = json.get("choices")?.as_array()?;
    let first = choices.first()?;
    let delta = first.get("delta").or_else(|| first.get("message"))?;
    let content = delta.get("content")?;
    match content {
        Json::String(text) => (!text.is_empty()).then(|| text.clone()),
        Json::Array(parts) => {
            let mut out = String::new();
            for part in parts {
                if let Some(text) = part.get("text").and_then(|value| value.as_str()) {
                    out.push_str(text);
                }
            }
            (!out.is_empty()).then_some(out)
        }
        _ => None,
    }
}

fn error_object_message(json: &Json) -> Option<&str> {
    let error = json.get("error")?;
    error
        .get("message")
        .and_then(|value| value.as_str())
        .or_else(|| error.as_str())
}

fn provider_error(body: &str) -> String {
    let parsed = crate::json::parse(body);
    parsed
        .as_ref()
        .and_then(|json| {
            // Gemini sometimes wraps the error in a one-element array.
            error_object_message(json).or_else(|| {
                json.as_array()
                    .and_then(|items| items.iter().find_map(error_object_message))
            })
        })
        .unwrap_or_else(|| clip_chars(body.trim(), 300))
        .to_string()
}

fn http_error(status: u16, body: &str, language: Language) -> String {
    let detail = provider_error(body);
    let lower = detail.to_ascii_lowercase();
    let key_problem = lower.contains("api_key_invalid")
        || lower.contains("api key not valid")
        || (lower.contains("api key") && (lower.contains("valid") || lower.contains("missing") || lower.contains("expired")));
    match status {
        401 | 403 => match language {
            Language::En => "The API key was rejected. Check it or paste a new Gemini key.".to_string(),
            Language::Es => "La clave API no es válida. Revísala o pega una nueva clave de Gemini.".to_string(),
        },
        429 => match language {
            Language::En => "The AI service is busy or the free quota was reached. Try again in a moment.".to_string(),
            Language::Es => "El servicio de IA está saturado o se agotó la cuota gratuita. Inténtalo de nuevo en un momento.".to_string(),
        },
        _ if key_problem => match language {
            Language::En => "The API key was rejected. Check it or paste a new Gemini key.".to_string(),
            Language::Es => "La clave API no es válida. Revísala o pega una nueva clave de Gemini.".to_string(),
        },
        _ => {
            let clean = detail.trim();
            if clean.is_empty() {
                format!("HTTP {status}")
            } else {
                format!("HTTP {status}: {}", clip_chars(clean, 280))
            }
        }
    }
}

enum StreamError {
    Http { status: u16, body: String },
    Provider(String),
    Transport(String),
}

/// Incremental Server-Sent Events parser for Gemini and OpenAI-compatible
/// streams. It accepts chunks split at any byte boundary.
struct SseParser {
    pending: Vec<u8>,
    raw: Vec<u8>,
    saw_data: bool,
    error: Option<StreamError>,
}

impl SseParser {
    fn new() -> Self {
        Self {
            pending: Vec::new(),
            raw: Vec::new(),
            saw_data: false,
            error: None,
        }
    }

    fn feed(&mut self, bytes: &[u8], on_delta: &mut dyn FnMut(&str)) -> Result<(), String> {
        if self.raw.len() < 512 * 1024 {
            self.raw.extend_from_slice(bytes);
        }
        self.pending.extend_from_slice(bytes);
        while let Some(position) = self.pending.iter().position(|&byte| byte == b'\n') {
            let mut line: Vec<u8> = self.pending.drain(..=position).collect();
            if line.last() == Some(&b'\n') {
                line.pop();
            }
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            let line = String::from_utf8_lossy(&line).into_owned();
            self.process_line(&line, on_delta)?;
        }
        Ok(())
    }

    fn process_line(&mut self, line: &str, on_delta: &mut dyn FnMut(&str)) -> Result<(), String> {
        let Some(rest) = line.strip_prefix("data:") else {
            return Ok(());
        };
        self.saw_data = true;
        let data = rest.trim();
        if data.is_empty() || data == "[DONE]" {
            return Ok(());
        }
        let Some(json) = crate::json::parse(data) else {
            return Ok(());
        };
        if let Some(message) = error_object_message(&json) {
            let message = message.to_string();
            self.error = Some(StreamError::Provider(message.clone()));
            return Err(message);
        }
        if let Some(delta) = extract_gemini_content(&json).or_else(|| extract_openai_delta(&json)) {
            if !delta.is_empty() {
                on_delta(&delta);
            }
        }
        Ok(())
    }

    fn finish(&mut self, on_delta: &mut dyn FnMut(&str)) -> Result<(), String> {
        if !self.pending.is_empty() {
            let line = String::from_utf8_lossy(&self.pending).into_owned();
            self.pending.clear();
            let line = line.trim_end_matches(['\r', '\n']);
            if !line.is_empty() {
                self.process_line(line, on_delta)?;
            }
        }
        if !self.saw_data && !self.raw.is_empty() {
            // Some compatible servers ignore `stream` and return plain JSON.
            let text = String::from_utf8_lossy(&self.raw);
            if let Some(json) = crate::json::parse(&text) {
                if let Some(message) = error_object_message(&json) {
                    let message = message.to_string();
                    self.error = Some(StreamError::Provider(message.clone()));
                    return Err(message);
                }
                if let Some(content) = extract_gemini_content(&json).or_else(|| extract_content(&json)) {
                    if !content.is_empty() {
                        on_delta(&content);
                    }
                }
            }
        }
        Ok(())
    }
}

/// Disable reasoning where the model supports it. Gemini 3.5 Flash-Lite
/// rejects `thinkingBudget: 0` with HTTP 400, so it uses the lowest supported
/// level (`minimal`) instead; 2.5 and the other 3.x models accept budget 0.
fn thinking_config(model: &str) -> &'static str {
    if model.to_ascii_lowercase().contains("3.5-flash-lite") {
        "\"thinkingConfig\":{\"thinkingLevel\":\"minimal\"}"
    } else {
        "\"thinkingConfig\":{\"thinkingBudget\":0}"
    }
}

fn gemini_body(model: &str, system: &str, messages: &[(String, String)]) -> String {
    let mut contents = String::from("[");
    for (index, (role, content)) in messages.iter().enumerate() {
        if index > 0 {
            contents.push(',');
        }
        let role = if role == "assistant" { "model" } else { "user" };
        contents.push_str("{\"role\":");
        contents.push_str(&json_string(role));
        contents.push_str(",\"parts\":[{\"text\":");
        contents.push_str(&json_string(content));
        contents.push_str("}]}");
    }
    contents.push(']');
    let mut body = String::from("{\"systemInstruction\":{\"parts\":[{\"text\":");
    body.push_str(&json_string(system));
    body.push_str("}]},\"contents\":");
    body.push_str(&contents);
    body.push_str(",\"generationConfig\":{\"temperature\":0.4,\"maxOutputTokens\":1600,");
    body.push_str(thinking_config(model));
    body.push_str("}}");
    body
}

fn openai_body(model: &str, system: &str, messages: &[(String, String)]) -> String {
    let mut list = String::from("[");
    list.push_str("{\"role\":\"system\",\"content\":");
    list.push_str(&json_string(system));
    list.push('}');
    for (role, content) in messages {
        list.push_str(",{\"role\":");
        list.push_str(&json_string(role));
        list.push_str(",\"content\":");
        list.push_str(&json_string(content));
        list.push('}');
    }
    list.push(']');
    let mut body = String::from("{\"model\":");
    body.push_str(&json_string(model));
    body.push_str(",\"messages\":");
    body.push_str(&list);
    body.push_str(",\"temperature\":0.4,\"max_tokens\":1600,\"stream\":true}");
    body
}

fn stream_request(
    url: &str,
    headers: &[(&str, &str)],
    body: &str,
    on_delta: &mut dyn FnMut(&str),
) -> Result<String, StreamError> {
    let mut parser = SseParser::new();
    let mut full = String::new();
    let mut emit = |delta: &str| {
        full.push_str(delta);
        on_delta(delta);
    };
    let response = {
        let mut feed = |chunk: &[u8]| parser.feed(chunk, &mut emit);
        crate::http::post_stream(url, headers, body, 2 * 1024 * 1024, &mut feed)
    };
    if let Some(error) = parser.error.take() {
        return Err(error);
    }
    let response = response.map_err(StreamError::Transport)?;
    if !(200..300).contains(&response.status) {
        return Err(StreamError::Http {
            status: response.status,
            body: String::from_utf8_lossy(&response.body).into_owned(),
        });
    }
    if let Err(message) = parser.finish(&mut emit) {
        return Err(parser.error.take().unwrap_or(StreamError::Transport(message)));
    }
    Ok(full)
}

fn request_gemini_stream(
    settings: &AiSettings,
    model: &str,
    system: &str,
    messages: &[(String, String)],
    on_delta: &mut dyn FnMut(&str),
) -> Result<String, StreamError> {
    let url = settings.stream_endpoint(model);
    let body = gemini_body(model, system, messages);
    let headers = [
        ("x-goog-api-key", settings.api_key.as_str()),
        ("Content-Type", "application/json"),
        ("Accept", "text/event-stream"),
    ];
    stream_request(&url, &headers, &body, on_delta)
}

fn request_openai_stream(
    settings: &AiSettings,
    model: &str,
    system: &str,
    messages: &[(String, String)],
    on_delta: &mut dyn FnMut(&str),
) -> Result<String, StreamError> {
    let url = settings.endpoint();
    let body = openai_body(model, system, messages);
    let authorization = format!("Bearer {}", settings.api_key);
    let headers = [
        ("Authorization", authorization.as_str()),
        ("Content-Type", "application/json"),
        ("Accept", "text/event-stream"),
    ];
    stream_request(&url, &headers, &body, on_delta)
}

/// Send one streaming request and return the complete assistant reply. Each
/// text fragment is passed to `on_delta` as soon as it arrives.
pub fn chat_stream<F>(
    settings: &AiSettings,
    system: &str,
    messages: &[(String, String)],
    language: Language,
    mut on_delta: F,
) -> Result<String, String>
where
    F: FnMut(&str),
{
    if !settings.configured() {
        return Err(match language {
            Language::En => "No AI key is configured yet.".to_string(),
            Language::Es => "Todavía no hay una clave de IA configurada.".to_string(),
        });
    }
    let mut models = vec![settings.model.clone()];
    if settings.gemini {
        for fallback in GEMINI_FALLBACK_MODELS {
            if !models.iter().any(|model| model.eq_ignore_ascii_case(fallback)) {
                models.push(fallback.to_string());
            }
        }
    }
    let mut last_error = String::new();
    for (index, model) in models.iter().enumerate() {
        let mut emitted = false;
        let result = {
            let mut delta = |text: &str| {
                if !text.is_empty() {
                    emitted = true;
                    on_delta(text);
                }
            };
            if settings.gemini {
                request_gemini_stream(settings, model, system, messages, &mut delta)
            } else {
                request_openai_stream(settings, model, system, messages, &mut delta)
            }
        };
        match result {
            Ok(text) => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    return Ok(trimmed.to_string());
                }
                last_error = match language {
                    Language::En => "The AI service returned an empty answer.".to_string(),
                    Language::Es => "El servicio de IA devolvió una respuesta vacía.".to_string(),
                };
                if emitted {
                    return Err(last_error);
                }
                continue;
            }
            Err(StreamError::Http { status, body }) => {
                let lower = body.to_ascii_lowercase();
                let retryable = settings.gemini
                    && !emitted
                    && index + 1 < models.len()
                    && (status == 404
                        || status == 429
                        || status == 503
                        || (lower.contains("model")
                            && (lower.contains("not found") || lower.contains("no longer available"))));
                if retryable {
                    continue;
                }
                return Err(http_error(status, &body, language));
            }
            Err(StreamError::Provider(message)) => {
                if emitted {
                    return Err(message);
                }
                let lower = message.to_ascii_lowercase();
                let retryable = settings.gemini
                    && index + 1 < models.len()
                    && (lower.contains("not found") || lower.contains("no longer available"));
                if retryable {
                    continue;
                }
                return Err(http_error(200, &message, language));
            }
            Err(StreamError::Transport(message)) => {
                return Err(message);
            }
        }
    }
    Err(if last_error.is_empty() {
        match language {
            Language::En => "The AI service did not return an answer.".to_string(),
            Language::Es => "El servicio de IA no devolvió ninguna respuesta.".to_string(),
        }
    } else {
        last_error
    })
}


// ── Local extractive summaries (work without a key) ──────────────────────────

fn strip_html_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for ch in text.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn clean_text(text: &str) -> String {
    let stripped = strip_html_tags(text);
    let mut out = String::with_capacity(stripped.len());
    let mut last_space = false;
    for ch in stripped.chars() {
        let ch = if ch.is_control() && ch != '\n' && ch != '\t' { ' ' } else { ch };
        if ch == '\n' || ch == '\t' || ch == '\r' {
            if !out.ends_with('\n') {
                out.push('\n');
            }
            last_space = false;
        } else if ch.is_whitespace() {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    out
}

fn split_sentences(text: &str) -> Vec<String> {
    let mut sentences = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut current = String::new();
        let mut after_space = false;
        for ch in line.chars() {
            current.push(ch);
            let end = matches!(ch, '.' | '!' | '?' | '…') && !after_space;
            if end {
                // Avoid cutting common abbreviations and decimals.
                let trimmed = current.trim();
                let previous = trimmed.chars().rev().nth(1);
                let next_is_digit = line[..].len() > 0 && previous.map(|c| c.is_ascii_digit()).unwrap_or(false);
                if !next_is_digit {
                    sentences.push(trimmed.to_string());
                    current.clear();
                }
            }
            after_space = ch.is_whitespace();
        }
        let rest = current.trim();
        if !rest.is_empty() {
            sentences.push(rest.to_string());
        }
    }
    sentences
}

fn is_stopword(word: &str, language: Language) -> bool {
    const EN: &[&str] = &[
        "the", "and", "for", "that", "with", "this", "from", "have", "are", "was", "were", "will",
        "would", "could", "should", "not", "but", "you", "your", "they", "their", "there", "here",
        "what", "when", "where", "which", "who", "how", "why", "into", "about", "than", "then",
        "also", "more", "most", "some", "such", "only", "over", "after", "before", "between", "been",
        "being", "has", "had", "its", "our", "out", "can", "may", "might", "must", "all", "any",
        "each", "other", "these", "those", "because", "while", "through", "during", "under", "again",
        "very", "just", "like", "even", "still", "much", "many", "make", "made", "does", "did",
    ];
    const ES: &[&str] = &[
        "que", "los", "las", "una", "uno", "unos", "unas", "del", "con", "por", "para", "como",
        "pero", "más", "mas", "este", "esta", "estos", "estas", "ese", "esa", "esos", "esas", "son",
        "fue", "fueron", "ser", "está", "están", "están", "también", "tambien", "sobre", "entre",
        "cuando", "donde", "porque", "desde", "hasta", "todo", "toda", "todos", "todas", "hay",
        "muy", "sin", "sus", "nos", "les", "por", "cada", "otro", "otra", "otros", "otras", "solo",
        "sólo", "según", "segun", "puede", "pueden", "hace", "hacen", "tiene", "tienen", "era",
        "han", "fue", "será", "sera", "al", "lo", "le", "se", "su", "tu", "mi", "es", "y", "o", "u",
        "a", "de", "en", "el", "la", "un", "por", "con", "no", "sí", "si",
    ];
    let words = match language {
        Language::En => EN,
        Language::Es => ES,
    };
    words.contains(&word)
}

/// True when the text uses a script the built-in UI font cannot draw
/// (Arabic, Hebrew, Indic, CJK, Thai...). Local summaries skip these
/// sentences when enough Latin-script text is available.
fn has_unsupported_script(text: &str) -> bool {
    text.chars().any(|ch| {
        let code = ch as u32;
        matches!(code,
            0x0590..=0x08FF
            | 0x0900..=0x0DFF
            | 0x0E00..=0x0EFF
            | 0x1100..=0x11FF
            | 0x2E80..=0xA4CF
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
            | 0xFE70..=0xFEFF
            | 0xFF00..=0xFFEF)
    })
}

fn words_of(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| word.chars().count() >= 3)
        .map(|word| word.to_lowercase())
        .collect()
}

/// Pick the most representative sentences from a page, in reading order.
fn select_sentences(
    title: &str,
    text: &str,
    language: Language,
    count: usize,
    diversify: bool,
) -> Vec<String> {
    let cleaned = clean_text(text);
    let raw = split_sentences(&cleaned);
    let mut candidates: Vec<String> = Vec::new();
    let mut supported: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for sentence in raw {
        let sentence = sentence.trim().trim_start_matches(['•', '-', '*', '·', '|']).trim().to_string();
        let chars = sentence.chars().count();
        if !(45..=380).contains(&chars) {
            continue;
        }
        let alnum = sentence.chars().filter(|ch| ch.is_alphanumeric()).count();
        if alnum * 10 < chars * 5 {
            continue;
        }
        let lower = sentence.to_lowercase();
        if seen.iter().any(|old| old == &lower) {
            continue;
        }
        seen.push(lower);
        if !has_unsupported_script(&sentence) {
            supported.push(sentence.clone());
        }
        candidates.push(sentence);
    }
    if supported.len() >= 2 {
        candidates = supported;
    }
    if candidates.len() < 2 {
        // Short pages: fall back to the first meaningful lines.
        for line in cleaned.lines() {
            let line = line.trim();
            if line.chars().count() >= 25 {
                candidates.push(line.to_string());
            }
            if candidates.len() >= count {
                break;
            }
        }
        candidates.truncate(count.max(1));
        return candidates;
    }
    let title_words: Vec<String> = words_of(title);
    let mut freq: std::collections::HashMap<String, f32> = std::collections::HashMap::new();
    for sentence in &candidates {
        for word in words_of(sentence) {
            if is_stopword(&word, language) {
                continue;
            }
            *freq.entry(word).or_insert(0.0) += 1.0;
        }
    }
    let max_freq = freq.values().cloned().fold(1.0f32, f32::max);
    let total = candidates.len() as f32;
    let mut scored: Vec<(usize, f32, Vec<String>)> = Vec::new();
    for (index, sentence) in candidates.iter().enumerate() {
        let words = words_of(sentence);
        let word_count = words.len().max(1) as f32;
        let mut score = 0.0f32;
        let mut language_hits = 0.0f32;
        for word in &words {
            if let Some(value) = freq.get(word) {
                score += value / max_freq;
            }
            if title_words.contains(word) {
                score += 0.55;
            }
            if is_stopword(word, language) && language_hits < 6.0 {
                language_hits += 1.0;
            }
        }
        // Prefer sentences written in the browser language on multilingual pages.
        score += language_hits * 0.16;
        score /= word_count.sqrt();
        // Earlier sentences usually carry the main idea.
        if index < 3 {
            score += 0.45 - index as f32 * 0.12;
        }
        // Middle sentences are slightly preferred over footers.
        if index as f32 > total * 0.85 {
            score *= 0.65;
        }
        scored.push((index, score, words));
    }
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut picked: Vec<(usize, Vec<String>)> = Vec::new();
    for (index, _, words) in &scored {
        if picked.len() >= count {
            break;
        }
        if diversify {
            let overlap = picked.iter().any(|(_, chosen)| {
                let shared = words.iter().filter(|word| chosen.contains(word)).count() as f32;
                let union = (words.len() + chosen.len()).max(1) as f32;
                shared / union > 0.55
            });
            if overlap {
                continue;
            }
        }
        picked.push((*index, words.clone()));
    }
    // Fill remaining slots when diversity skipped too many sentences.
    if picked.len() < count {
        for (index, _, words) in &scored {
            if picked.len() >= count {
                break;
            }
            if !picked.iter().any(|(old, _)| old == index) {
                picked.push((*index, words.clone()));
            }
        }
    }
    picked.sort_by_key(|(index, _)| *index);
    picked
        .into_iter()
        .map(|(index, _)| candidates[index].clone())
        .collect()
}

/// Offline summary used when no AI key is configured.
pub fn local_digest(
    language: Language,
    page_title: &str,
    text: &str,
    key_points: bool,
    selection: &str,
) -> Option<String> {
    let source = if selection.trim().chars().count() >= 120 {
        selection
    } else {
        text
    };
    let cleaned = clean_text(source);
    if cleaned.chars().count() < 120 {
        return None;
    }
    let sentence_count = if cleaned.chars().count() > 1800 { 5 } else { 4 };
    let picked = if key_points {
        select_sentences(page_title, &cleaned, language, 6, true)
    } else {
        select_sentences(page_title, &cleaned, language, sentence_count, false)
    };
    if picked.is_empty() {
        return None;
    }
    if key_points {
        let lines: Vec<String> = picked
            .into_iter()
            .map(|sentence| format!("• {}", sentence.trim_end_matches(['.', ';', ','])))
            .collect();
        Some(lines.join("\n"))
    } else {
        let mut summary = picked.join(" ");
        if summary.chars().count() > 1400 {
            summary = clip_chars(&summary, 1390).to_string() + "…";
        }
        Some(summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_prefer_saved_values_and_default_to_gemini() {
        let settings = AiSettings::resolve("saved-key", "", "");
        assert_eq!(settings.api_key, "saved-key");
        assert_eq!(settings.model, DEFAULT_MODEL);
        assert!(settings.gemini);
        assert_eq!(
            settings.endpoint(),
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-3.5-flash-lite:streamGenerateContent?alt=sse"
        );
        assert_eq!(
            settings.stream_endpoint(DEFAULT_MODEL),
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-3.5-flash-lite:streamGenerateContent?alt=sse"
        );
        assert_eq!(settings.provider_label(), "Gemini");
        let custom = AiSettings::resolve("key", "llama", "http://127.0.0.1:11434/v1/");
        assert!(!custom.gemini);
        assert_eq!(custom.endpoint(), "http://127.0.0.1:11434/v1/chat/completions");
        assert_eq!(custom.model, "llama");
        let already = AiSettings::resolve("key", "m", "https://x.test/v1/chat/completions");
        assert_eq!(already.endpoint(), "https://x.test/v1/chat/completions");
    }

    #[test]
    fn prompt_includes_page_text_question_and_language() {
        let (system, messages) = build_messages(
            Language::Es,
            Task::Chat,
            "Título",
            "https://example.com/a",
            "Contenido de prueba de la página.",
            "",
            "¿De qué habla?",
            &[HistoryTurn {
                from_user: true,
                text: "Hola".into(),
            }],
        );
        assert!(system.contains("español"));
        assert_eq!(messages.first().map(|(role, _)| role.as_str()), Some("user"));
        let (_, last) = messages.last().unwrap();
        assert!(last.contains("https://example.com/a"));
        assert!(last.contains("Contenido de prueba de la página."));
        assert!(last.contains("¿De qué habla?"));
        let (_, summary) = build_messages(
            Language::En,
            Task::Summarize,
            "",
            "",
            "Some text.",
            "",
            "",
            &[],
        );
        assert!(summary.last().unwrap().1.contains("Summarize this page"));
    }

    #[test]
    fn gemini_body_disables_thinking_and_uses_plain_roles() {
        let messages = vec![
            ("user".to_string(), "Hola".to_string()),
            ("assistant".to_string(), "Hey".to_string()),
        ];
        let lite = gemini_body("gemini-3.5-flash-lite", "sys", &messages);
        assert!(lite.contains("\"thinkingLevel\":\"minimal\""));
        assert!(lite.contains("\"role\":\"model\""));
        assert!(lite.contains("\"systemInstruction\""));
        let flash = gemini_body("gemini-2.5-flash", "sys", &messages);
        assert!(flash.contains("\"thinkingBudget\":0"));
    }

    #[test]
    fn page_context_is_plain_text_and_strictly_limited() {
        let html = "<p>Hola <b>mundo</b></p>".repeat(500);
        let block = page_block(
            "Título",
            "https://example.com",
            &html,
            "<i>selección</i>",
            MAX_CONTEXT_CHARS,
        );
        assert!(block.chars().count() <= MAX_CONTEXT_CHARS);
        assert!(!block.contains("<p>"));
        assert!(!block.contains("<b>"));
        assert!(block.contains("Hola mundo"));
        assert!(block.contains("selección"));
        let (_, messages) = build_messages(
            Language::Es,
            Task::Summarize,
            "T",
            "https://x.test",
            &html,
            "",
            "",
            &[],
        );
        let user = &messages.last().unwrap().1;
        assert!(user.contains("Page content:"));
        assert!(user.chars().count() <= MAX_CONTEXT_CHARS + 300);
        let history: Vec<HistoryTurn> = (0..12)
            .map(|_| HistoryTurn {
                from_user: true,
                text: "x".repeat(1000),
            })
            .collect();
        let (_, with_history) = build_messages(
            Language::Es,
            Task::Chat,
            "",
            "",
            "",
            "",
            "hola",
            &history,
        );
        let history_chars: usize = with_history[..with_history.len() - 1]
            .iter()
            .map(|(_, text)| text.chars().count())
            .sum();
        assert!(history_chars <= MAX_CONTEXT_CHARS);
    }

    #[test]
    fn sse_parser_streams_split_chunks_for_gemini_and_openai() {
        let mut parser = SseParser::new();
        let mut deltas = Vec::new();
        let mut emit = |text: &str| deltas.push(text.to_string());
        let gemini = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Hola \"}]}}]}\r\n\r\ndata: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"mundo\"}]}}]}\r\n\r\n";
        let bytes = gemini.as_bytes();
        let split = 17;
        parser.feed(&bytes[..split], &mut emit).unwrap();
        parser.feed(&bytes[split..], &mut emit).unwrap();
        parser.finish(&mut emit).unwrap();
        assert_eq!(deltas.concat(), "Hola mundo");

        let mut parser = SseParser::new();
        let mut deltas = Vec::new();
        let mut emit = |text: &str| deltas.push(text.to_string());
        parser
            .feed(b"data: {\"choices\":[{\"delta\":{\"content\":\"Uno \"}}]}\n\n", &mut emit)
            .unwrap();
        parser
            .feed(
                b"data: {\"choices\":[{\"delta\":{\"content\":\"dos\"}}]}\n\ndata: [DONE]\n\n",
                &mut emit,
            )
            .unwrap();
        parser.finish(&mut emit).unwrap();
        assert_eq!(deltas.concat(), "Uno dos");
    }

    #[test]
    fn extracts_openai_and_multimodal_content() {
        let plain = crate::json::parse(
            r#"{"choices":[{"message":{"role":"assistant","content":"Hola mundo"}}]}"#,
        )
        .unwrap();
        assert_eq!(extract_content(&plain).as_deref(), Some("Hola mundo"));
        let parts = crate::json::parse(
            r#"{"choices":[{"message":{"content":[{"type":"text","text":"Uno "},{"type":"text","text":"dos"}]}}]}"#,
        )
        .unwrap();
        assert_eq!(extract_content(&parts).as_deref(), Some("Uno dos"));
        let empty = crate::json::parse(r#"{"choices":[]}"#).unwrap();
        assert_eq!(extract_content(&empty), None);
        let gemini = crate::json::parse(
            r#"{"candidates":[{"content":{"parts":[{"text":"hidden","thought":true},{"text":"visible"}]}}]}"#,
        )
        .unwrap();
        assert_eq!(extract_gemini_content(&gemini).as_deref(), Some("visible"));
    }

    #[test]
    fn maps_auth_and_quota_errors_in_both_languages() {
        let body = r#"{"error":{"message":"API key not valid. Please pass a valid API key."}}"#;
        assert!(http_error(400, body, Language::En).contains("API key"));
        assert!(http_error(401, "{}", Language::Es).contains("clave API"));
        assert!(http_error(429, "{}", Language::Es).contains("cuota"));
        let wrapped = "[{\n  \"error\": {\n    \"code\": 400,\n    \"message\": \"Please pass a valid API key\",\n    \"status\": \"INVALID_ARGUMENT\"\n  }\n}]\n";
        let mapped = http_error(400, wrapped, Language::En);
        assert!(mapped.contains("API key was rejected"));
        assert!(!mapped.contains("INVALID_ARGUMENT"));
    }

    #[test]
    fn local_summary_picks_central_sentences_without_key() {
        let article = "Los volcanes son aberturas en la corteza terrestre que permiten la salida de magma, gases y ceniza. Muchos volcanes se forman en los límites de las placas tectónicas, donde el magma asciende desde el manto. La erupción de un volcán puede liberar lava a más de mil grados y generar nubes de ceniza que afectan al clima. Los científicos vigilan los volcanes con sismógrafos y sensores de gas para predecir erupciones. Además, los suelos volcánicos son muy fértiles y por eso muchas personas viven cerca de ellos. Las erupciones también pueden provocar lahares y tsunamis cuando el material alcanza el mar. La vigilancia continua ayuda a reducir el riesgo para las comunidades cercanas.";
        let summary = local_digest(Language::Es, "Volcanes", article, false, "").unwrap();
        assert!(summary.len() > 80);
        assert!(summary.contains("volcanes") || summary.contains("Volcanes"));
        assert!(!summary.contains("•"));
        let points = local_digest(Language::Es, "Volcanes", article, true, "").unwrap();
        assert!(points.lines().count() >= 3);
        assert!(points.lines().all(|line| line.starts_with("• ")));
        assert!(local_digest(Language::En, "Empty", "Too short.", false, "").is_none());
    }

    #[test]
    fn local_summary_prefers_selection_when_present() {
        let text = "Texto largo de la página sobre astronomía y planetas lejanos que no es tan importante para la selección.";
        let selection = "La misión espacial descubrió un exoplaneta rocoso orbitando una estrella cercana. El hallazgo fue confirmado por dos telescopios independientes y publicado esta semana.";
        let summary = local_digest(Language::Es, "Noticia", text, false, selection).unwrap();
        assert!(summary.contains("exoplaneta"));
    }

    #[test]
    fn local_summary_skips_scripts_the_ui_font_cannot_draw() {
        let article = "This domain is for use in documentation examples without needing permission. This is not a service; avoid relying on it for testing and monitoring purposes. Use this domain freely in docs and guides about web browsers. \u{0647}\u{0630}\u{0627} \u{0627}\u{0644}\u{0646}\u{0637}\u{0627}\u{0642} \u{0645}\u{062e}\u{0635}\u{0648}\u{0635} \u{0644}\u{0644}\u{0627}\u{0633}\u{062a}\u{062e}\u{062f}\u{0627}\u{0645} \u{0627}\u{0644}\u{062a}\u{0648}\u{062b}\u{064a}\u{0642} \u{062f}\u{0648}\u{0646} \u{0627}\u{0644}\u{062d}\u{0627}\u{062c}\u{0629} \u{0625}\u{0644}\u{0649} \u{0639}\u{0646}\u{0648}\u{0627}\u{0646}. \u{8fd9}\u{4e2a}\u{57df}\u{540d}\u{7528}\u{4e8e}\u{6587}\u{6863}\u{793a}\u{4f8b}\u{800c}\u{4e0d}\u{9700}\u{8981}\u{8bb8}\u{53ef}\u{3002}\u{8fd9}\u{4e0d}\u{662f}\u{4e00}\u{9879}\u{670d}\u{52a1}\u{3002}";
        let summary = local_digest(Language::En, "Example Domain", article, false, "").unwrap();
        assert!(summary.contains("documentation"));
        assert!(!summary.chars().any(|ch| has_unsupported_script(&ch.to_string())));
    }
}
