//! Very small JSON helpers for reading single string fields out of trusted but
//! simple files such as browser "Local State" and extension manifests.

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
}
