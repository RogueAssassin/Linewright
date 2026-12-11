//! Re-indents JSON and XML without reordering or rewriting anything inside them.

use regex::Regex;

pub fn json(text: &str, unit: &str) -> Result<String, String> {
    serde_json::from_str::<serde::de::IgnoredAny>(text).map_err(|e| format!("Not valid JSON: {e}"))?;
    let mut out = String::new();
    let mut depth = 0;
    let mut chars = text.chars().filter({
        // drop the old layout: spaces outside strings
        let (mut quoted, mut escaped) = (false, false);
        move |&c| {
            let keep = quoted || !c.is_whitespace();
            if c == '"' && !escaped {
                quoted = !quoted;
            }
            escaped = quoted && c == '\\' && !escaped;
            keep
        }
    })
    .peekable();
    let (mut quoted, mut escaped) = (false, false);
    while let Some(c) = chars.next() {
        if quoted {
            out.push(c);
            quoted = escaped || c != '"';
            escaped = !escaped && c == '\\';
            continue;
        }
        let line = |out: &mut String, depth: usize| {
            out.push('\n');
            out.push_str(&unit.repeat(depth));
        };
        match c {
            '{' | '[' => {
                out.push(c);
                let close = if c == '{' { '}' } else { ']' };
                if let Some(end) = chars.next_if_eq(&close) {
                    out.push(end);
                } else {
                    depth += 1;
                    line(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth -= 1;
                line(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(c);
                line(&mut out, depth);
            }
            ':' => out.push_str(": "),
            c => {
                out.push(c);
                quoted = c == '"';
            }
        }
    }
    Ok(out)
}

/// Refuses anything where moving whitespace could change what the document says.
pub fn xml(text: &str, unit: &str) -> Result<String, String> {
    let token = Regex::new(r#"(?s)<!--.*?-->|<!\[CDATA\[.*?\]\]>|<[?!][^>]*>|<(?:[^<>"']|"[^"]*"|'[^']*')*>|[^<]+"#).map_err(|e| e.to_string())?;
    let mut tokens = Vec::new();
    let mut end = 0;
    for m in token.find_iter(text) {
        if m.start() != end {
            return Err("Not well-formed: a stray `<`".into());
        }
        end = m.end();
        if !m.as_str().trim().is_empty() {
            tokens.push(m.as_str().trim());
        }
    }
    if end != text.len() {
        return Err("Not well-formed: a stray `<`".into());
    }
    if text.contains("xml:space") || text.contains("<pre") || text.contains("<script") || text.contains("<style") {
        return Err("Not formatted: spacing matters in this document".into());
    }
    let name = |t: &str| t.trim_start_matches(['<', '/']).split([' ', '\t', '\r', '\n', '/', '>']).next().unwrap_or("").to_string();
    let is_text = |t: &str| !t.starts_with('<') || t.starts_with("<![CDATA[");
    let is_open = |t: &str| t.starts_with('<') && !t.starts_with("</") && !t.starts_with("<!") && !t.starts_with("<?") && !t.ends_with("/>");
    let mut out: Vec<String> = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let t = tokens[i];
        let pad = unit.repeat(stack.len());
        if t.starts_with("</") {
            if stack.pop() != Some(name(t)) {
                return Err(format!("Not well-formed: unexpected {t}"));
            }
            out.push(format!("{}{t}", unit.repeat(stack.len())));
        } else if is_open(t) {
            let next = tokens.get(i + 1).copied().unwrap_or("");
            let after = tokens.get(i + 2).copied().unwrap_or("");
            let closes = |c: &str| c.starts_with("</") && name(c) == name(t);
            if closes(next) {
                out.push(format!("{pad}{t}{next}"));
                i += 1;
            } else if is_text(next) && closes(after) {
                // keep the text exactly as written, including its own spaces
                let open_end = t.as_ptr() as usize - text.as_ptr() as usize + t.len();
                let close_start = after.as_ptr() as usize - text.as_ptr() as usize;
                out.push(format!("{pad}{t}{}{after}", &text[open_end..close_start]));
                i += 2;
            } else {
                out.push(format!("{pad}{t}"));
                stack.push(name(t));
            }
        } else if is_text(t) {
            return Err("Not formatted: text mixed with tags".into());
        } else {
            out.push(format!("{pad}{t}"));
        }
        i += 1;
    }
    match stack.pop() {
        Some(open) => Err(format!("Not well-formed: <{open}> is never closed")),
        None => Ok(out.join("\n")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_keeps_order_and_values() {
        let out = json(r#"{"b":1.50,"a":[ ],"s":"x, {y} \" z"}"#, "  ").expect("valid");
        assert_eq!(out, "{\n  \"b\": 1.50,\n  \"a\": [],\n  \"s\": \"x, {y} \\\" z\"\n}");
        assert!(json("{oops}", "  ").is_err());
    }

    #[test]
    fn xml_indents_and_refuses_what_it_cannot_do_safely() {
        let out = xml("<?xml version=\"1.0\"?><a x=\">\"><b> two  words </b><c/></a>", "  ").expect("valid");
        assert_eq!(out, "<?xml version=\"1.0\"?>\n<a x=\">\">\n  <b> two  words </b>\n  <c/>\n</a>");
        assert!(xml("<p>some <b>bold</b></p>", "  ").is_err());
        assert!(xml("<a><br></a>", "  ").is_err());
    }
}
