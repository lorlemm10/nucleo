//! Very small JSON helpers for reading single string fields out of trusted but
//! simple files such as browser "Local State", extension manifests, bookmark
//! exports and cookie exports.

/// A parsed JSON value. Objects keep their keys in file order.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::String(text) => Some(text.as_str()),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Number(number) => Some(*number),
            Json::String(text) => text.trim().parse().ok(),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Json::Number(number) => Some(*number as i64),
            Json::String(text) => text.trim().parse().ok(),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&[(String, Json)]> {
        match self {
            Json::Object(entries) => Some(entries),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn is_null(&self) -> bool {
        matches!(self, Json::Null)
    }
}

/// Parse a complete JSON document. Returns `None` for malformed input.
pub fn parse(text: &str) -> Option<Json> {
    let text = text.trim_start_matches('\u{feff}');
    let mut parser = Parser {
        bytes: text.as_bytes(),
        pos: 0,
    };
    let value = parser.value()?;
    parser.skip_ws();
    (parser.pos == parser.bytes.len()).then_some(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\n' | b'\r' | b'\t')
        {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn value(&mut self) -> Option<Json> {
        self.skip_ws();
        match self.peek()? {
            b'{' => self.object(),
            b'[' => self.array(),
            b'"' => self.string().map(Json::String),
            b't' => self.literal("true", Json::Bool(true)),
            b'f' => self.literal("false", Json::Bool(false)),
            b'n' => self.literal("null", Json::Null),
            b'-' | b'0'..=b'9' => self.number(),
            _ => None,
        }
    }

    fn literal(&mut self, word: &str, value: Json) -> Option<Json> {
        if self.bytes.get(self.pos..self.pos + word.len())? == word.as_bytes() {
            self.pos += word.len();
            Some(value)
        } else {
            None
        }
    }

    fn number(&mut self) -> Option<Json> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.pos == digits_start {
            return None;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        text.parse::<f64>().ok().map(Json::Number)
    }

    fn string(&mut self) -> Option<String> {
        if self.peek()? != b'"' {
            return None;
        }
        self.pos += 1;
        let start = self.pos;
        let mut escaped = false;
        while self.pos < self.bytes.len() {
            let byte = self.bytes[self.pos];
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                let raw = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
                self.pos += 1;
                return parse_string(&format!("\"{raw}\""));
            } else if byte < 0x20 {
                return None;
            }
            self.pos += 1;
        }
        None
    }

    fn array(&mut self) -> Option<Json> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Some(Json::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(Json::Array(items));
                }
                _ => return None,
            }
        }
    }

    fn object(&mut self) -> Option<Json> {
        self.pos += 1; // '{'
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(Json::Object(entries));
        }
        loop {
            self.skip_ws();
            let key = self.string()?;
            self.skip_ws();
            if self.peek()? != b':' {
                return None;
            }
            self.pos += 1;
            let value = self.value()?;
            entries.push((key, value));
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(Json::Object(entries));
                }
                _ => return None,
            }
        }
    }
}

/// Find `"key": "value"` in a JSON document and decode the string value.
/// Used for flat browser files; later occurrences are tried when an earlier
/// one is not followed by a string value.
pub fn string_field(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let bytes = text.as_bytes();
    let mut search_from = 0usize;
    while let Some(relative) = text[search_from..].find(&needle) {
        let after_key = search_from + relative + needle.len();
        let mut index = after_key;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index < bytes.len() && bytes[index] == b':' {
            index += 1;
            while index < bytes.len() && bytes[index].is_ascii_whitespace() {
                index += 1;
            }
            if index < bytes.len() && bytes[index] == b'"' {
                if let Some(value) = parse_string(&text[index..]) {
                    return Some(value);
                }
            }
        }
        search_from = after_key;
    }
    None
}

/// True when `"key": <non-null value>` appears in a JSON document. Unlike
/// [`string_field`] this also accepts numbers, booleans, objects and arrays.
pub fn has_field(text: &str, key: &str) -> bool {
    let needle = format!("\"{key}\"");
    let bytes = text.as_bytes();
    let mut search_from = 0usize;
    while let Some(relative) = text[search_from..].find(&needle) {
        let after_key = search_from + relative + needle.len();
        let mut index = after_key;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index < bytes.len() && bytes[index] == b':' {
            index += 1;
            while index < bytes.len() && bytes[index].is_ascii_whitespace() {
                index += 1;
            }
            if index < bytes.len() && !matches!(bytes[index], b',' | b'}' | b']') {
                return true;
            }
        }
        search_from = after_key;
    }
    false
}

/// Return every object inside the array stored under `"key": [ ... ]` as
/// text slices. Only string values are assumed; used for Firefox logins.json.
pub fn array_objects(text: &str, key: &str) -> Vec<String> {
    let needle = format!("\"{key}\"");
    let bytes = text.as_bytes();
    let Some(found) = text.find(&needle) else {
        return Vec::new();
    };
    let mut index = found + needle.len();
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    if index >= bytes.len() || bytes[index] != b':' {
        return Vec::new();
    }
    index += 1;
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    if index >= bytes.len() || bytes[index] != b'[' {
        return Vec::new();
    }
    index += 1;
    let mut objects = Vec::new();
    while index < bytes.len() {
        match bytes[index] {
            b' ' | b'\n' | b'\r' | b'\t' | b',' => index += 1,
            b']' => break,
            b'{' => {
                let start = index;
                let mut depth = 0i32;
                let mut in_string = false;
                let mut escaped = false;
                while index < bytes.len() {
                    let byte = bytes[index];
                    if in_string {
                        if escaped {
                            escaped = false;
                        } else if byte == b'\\' {
                            escaped = true;
                        } else if byte == b'"' {
                            in_string = false;
                        }
                    } else {
                        match byte {
                            b'"' => in_string = true,
                            b'{' => depth += 1,
                            b'}' => {
                                depth -= 1;
                                if depth == 0 {
                                    index += 1;
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    index += 1;
                }
                if let Ok(object) = std::str::from_utf8(&bytes[start..index.min(bytes.len())]) {
                    objects.push(object.to_string());
                }
            }
            _ => index += 1,
        }
    }
    objects
}

/// Decode a JSON string starting at the opening quote of `text`.
pub fn parse_string(text: &str) -> Option<String> {
    let mut chars = text.chars();
    if chars.next()? != '"' {
        return None;
    }
    let mut out = String::new();
    loop {
        let ch = chars.next()?;
        match ch {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'b' => out.push('\u{0008}'),
                'f' => out.push('\u{000c}'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' => {
                    let first = read_hex4(&mut chars)?;
                    if (0xd800..=0xdbff).contains(&first) {
                        // Surrogate pair.
                        if chars.next()? != '\\' || chars.next()? != 'u' {
                            return None;
                        }
                        let second = read_hex4(&mut chars)?;
                        let combined = 0x10000
                            + ((first as u32 - 0xd800) << 10)
                            + (second as u32 - 0xdc00);
                        out.push(char::from_u32(combined)?);
                    } else {
                        out.push(char::from_u32(first as u32)?);
                    }
                }
                _ => return None,
            },
            other => out.push(other),
        }
    }
}

fn read_hex4(chars: &mut std::str::Chars<'_>) -> Option<u16> {
    let mut value = 0u16;
    for _ in 0..4 {
        let digit = chars.next()?.to_digit(16)?;
        value = (value << 4) | digit as u16;
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_string_fields_and_decodes_escapes() {
        let json = r#"{"os_crypt":{"encrypted_key":"RFBBUEk="},"name":"Caf\u00e9 \"N\u00facleo\""}"#;
        assert_eq!(string_field(json, "encrypted_key").as_deref(), Some("RFBBUEk="));
        assert_eq!(string_field(json, "name").as_deref(), Some("Café \"Núcleo\""));
        assert_eq!(string_field(json, "missing"), None);
        assert!(has_field(r#"{"manifest_version": 3}"#, "manifest_version"));
        assert!(has_field(&json, "os_crypt"));
        assert!(!has_field(r#"{"manifest_version": }"#, "manifest_version"));
        assert!(!has_field(&json, "missing"));
    }

    #[test]
    fn parses_nested_json_documents() {
        let value = parse(
            "\u{feff}{\"roots\":{\"bar\":{\"children\":[{\"type\":\"url\",\"url\":\"https://a.test/\",\"name\":\"Caf\\u00e9\"}]}},\"n\":-1.5e2,\"ok\":true,\"none\":null}",
        )
        .unwrap();
        assert_eq!(value.get("ok").and_then(Json::as_bool), Some(true));
        assert!(value.get("none").map(Json::is_null).unwrap_or(false));
        assert_eq!(value.get("n").and_then(Json::as_f64), Some(-150.0));
        let url = value
            .get("roots")
            .and_then(|roots| roots.get("bar"))
            .and_then(|bar| bar.get("children"))
            .and_then(Json::as_array)
            .and_then(|items| items.first())
            .unwrap();
        assert_eq!(url.get("url").and_then(Json::as_str), Some("https://a.test/"));
        assert_eq!(url.get("name").and_then(Json::as_str), Some("Café"));
        assert!(parse("{\"a\":1} trailing").is_none());
        assert!(parse("not json").is_none());
    }

    #[test]
    fn parses_cookie_export_arrays() {
        let text = r#"[{"domain":".example.com","expirationDate":1900000000.5,"httpOnly":true,"name":"sid","path":"/","sameSite":"lax","secure":true,"session":false,"value":"abc"}]"#;
        let value = parse(text).unwrap();
        let items = value.as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].get("name").and_then(Json::as_str), Some("sid"));
        assert_eq!(items[0].get("expirationDate").and_then(Json::as_i64), Some(1_900_000_000));
        assert_eq!(items[0].get("httpOnly").and_then(Json::as_bool), Some(true));
    }
}
