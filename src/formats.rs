//! Readers for package file formats: relaxed JSON (comments and trailing commas, as
//! .sublime-settings/.sublime-build use), .tmLanguage grammars (converted to the
//! .sublime-syntax shape), .tmPreferences (comment marks, indent rules) and .sublime-snippet.

use serde_json::{json, Map, Value};

/// Parses JSON that may contain // and /* */ comments and trailing commas.
pub fn parse_relaxed_json(text: &str) -> Result<Value, String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut in_str = false;
    while i < chars.len() {
        let c = chars[i];
        if in_str {
            out.push(c);
            if c == '\\' && i + 1 < chars.len() {
                out.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if c == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                out.push(c);
                i += 1;
            }
            '/' if chars.get(i + 1) == Some(&'/') => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '/' if chars.get(i + 1) == Some(&'*') => {
                i += 2;
                while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
            }
            ',' => {
                // drop a comma followed only by whitespace before } or ]
                let mut k = i + 1;
                while k < chars.len() && chars[k].is_whitespace() {
                    k += 1;
                }
                if k < chars.len() && (chars[k] == '}' || chars[k] == ']') {
                    i += 1;
                } else {
                    out.push(c);
                    i += 1;
                }
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    serde_json::from_str(&out).map_err(|e| e.to_string())
}

fn plist_from(bytes: &[u8]) -> Result<plist::Value, String> {
    plist::Value::from_reader(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())
}

fn pstr<'a>(d: &'a plist::Dictionary, k: &str) -> Option<&'a str> {
    d.get(k).and_then(|v| v.as_string())
}

fn captures(d: Option<&plist::Value>) -> Option<Value> {
    let d = d?.as_dictionary()?;
    let mut m = Map::new();
    for (k, v) in d {
        if let Some(name) = v.as_dictionary().and_then(|x| pstr(x, "name")) {
            if k.parse::<u32>().is_ok() {
                m.insert(k.clone(), Value::String(name.to_string()));
            }
        }
    }
    if m.is_empty() {
        None
    } else {
        Some(Value::Object(m))
    }
}

fn include(s: &str) -> Value {
    if s == "$self" || s == "$base" {
        json!({ "include": "main" })
    } else if let Some(r) = s.strip_prefix('#') {
        json!({ "include": r })
    } else {
        json!({ "include": format!("scope:{s}") })
    }
}

fn convert_patterns(arr: &[plist::Value]) -> Vec<Value> {
    let mut out = Vec::new();
    for p in arr {
        let Some(d) = p.as_dictionary() else { continue };
        if let Some(inc) = pstr(d, "include") {
            out.push(include(inc));
        } else if let Some(m) = pstr(d, "match") {
            let mut r = Map::new();
            r.insert("match".into(), Value::String(m.to_string()));
            if let Some(n) = pstr(d, "name") {
                r.insert("scope".into(), Value::String(n.to_string()));
            }
            if let Some(c) = captures(d.get("captures")) {
                r.insert("captures".into(), c);
            }
            out.push(Value::Object(r));
        } else if let Some(begin) = pstr(d, "begin") {
            let mut push = Vec::new();
            if let Some(n) = pstr(d, "name") {
                push.push(json!({ "meta_scope": n }));
            }
            if let Some(n) = pstr(d, "contentName") {
                push.push(json!({ "meta_content_scope": n }));
            }
            let mut end_rule = Map::new();
            let end = pstr(d, "end").or_else(|| pstr(d, "while").map(|_| "^(?=\\S)")).unwrap_or("$");
            end_rule.insert("match".into(), Value::String(end.to_string()));
            if let Some(c) = captures(d.get("endCaptures")).or_else(|| captures(d.get("captures"))) {
                end_rule.insert("captures".into(), c);
            }
            end_rule.insert("pop".into(), Value::Bool(true));
            let inner = d.get("patterns").and_then(|v| v.as_array()).map(|a| convert_patterns(a)).unwrap_or_default();
            let end_last = d.get("applyEndPatternLast").and_then(|v| v.as_signed_integer().or_else(|| v.as_boolean().map(i64::from))).unwrap_or(0) != 0;
            if end_last {
                push.extend(inner);
                push.push(Value::Object(end_rule));
            } else {
                push.push(Value::Object(end_rule));
                push.extend(inner);
            }
            let mut r = Map::new();
            r.insert("match".into(), Value::String(begin.to_string()));
            if let Some(c) = captures(d.get("beginCaptures")).or_else(|| captures(d.get("captures"))) {
                r.insert("captures".into(), c);
            }
            r.insert("push".into(), Value::Array(push));
            out.push(Value::Object(r));
        } else if let Some(inner) = d.get("patterns").and_then(|v| v.as_array()) {
            // a group of patterns: splice them in place
            out.extend(convert_patterns(inner));
        }
    }
    out
}

/// Converts a .tmLanguage grammar into .sublime-syntax text that syntect can load.
pub fn tmlanguage_to_syntax(bytes: &[u8], fallback_name: &str) -> Result<String, String> {
    let v = plist_from(bytes)?;
    let d = v.as_dictionary().ok_or("not a grammar (no top-level dictionary)")?;
    let name = pstr(d, "name").unwrap_or(fallback_name);
    let scope = pstr(d, "scopeName").ok_or("grammar has no scopeName")?;
    let exts: Vec<Value> = d.get("fileTypes").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_string()).map(|s| Value::String(s.to_string())).collect()).unwrap_or_default();
    let mut contexts = Map::new();
    let main = d.get("patterns").and_then(|v| v.as_array()).map(|a| convert_patterns(a)).unwrap_or_default();
    contexts.insert("main".into(), Value::Array(main));
    if let Some(repo) = d.get("repository").and_then(|v| v.as_dictionary()) {
        for (k, v) in repo {
            let Some(rd) = v.as_dictionary() else { continue };
            let rules = if rd.contains_key("match") || rd.contains_key("begin") || rd.contains_key("include") {
                convert_patterns(std::slice::from_ref(v))
            } else {
                rd.get("patterns").and_then(|p| p.as_array()).map(|a| convert_patterns(a)).unwrap_or_default()
            };
            contexts.insert(k.clone(), Value::Array(rules));
        }
    }
    let doc = json!({ "name": name, "file_extensions": exts, "scope": scope, "contexts": contexts });
    let text = serde_json::to_string(&doc).map_err(|e| e.to_string())?;
    // YAML capture keys must be numbers, not strings: {"1": x} -> {1: x}
    let rx = regex::Regex::new(r#"([{,])"(\d+)":"#).map_err(|e| e.to_string())?;
    Ok(format!("%YAML 1.2\n---\n{}\n", rx.replace_all(&text, "$1$2:")))
}

/// Comment marks and indent rules from a .tmPreferences file.
#[derive(Default, Clone)]
pub struct Preferences {
    pub scope: String,
    pub line_comment: Option<String>,
    pub block_comment: Option<(String, String)>,
    pub increase_indent: Option<String>,
    pub decrease_indent: Option<String>,
}

pub fn read_tmpreferences(bytes: &[u8]) -> Result<Preferences, String> {
    let v = plist_from(bytes)?;
    let d = v.as_dictionary().ok_or("not a preferences file")?;
    let mut p = Preferences { scope: pstr(d, "scope").unwrap_or("").to_string(), ..Default::default() };
    let Some(s) = d.get("settings").and_then(|v| v.as_dictionary()) else { return Ok(p) };
    p.increase_indent = pstr(s, "increaseIndentPattern").map(str::to_string);
    p.decrease_indent = pstr(s, "decreaseIndentPattern").map(str::to_string);
    let (mut start, mut end) = (None, None);
    if let Some(vars) = s.get("shellVariables").and_then(|v| v.as_array()) {
        for var in vars.iter().filter_map(|v| v.as_dictionary()) {
            let (Some(n), Some(val)) = (pstr(var, "name"), pstr(var, "value")) else { continue };
            match n {
                "TM_COMMENT_START" => start = Some(val.to_string()),
                "TM_COMMENT_END" => end = Some(val.to_string()),
                _ => {}
            }
        }
    }
    match (start, end) {
        (Some(s), Some(e)) if !s.trim().is_empty() && !e.trim().is_empty() => p.block_comment = Some((s.trim().to_string(), e.trim().to_string())),
        (Some(s), None) if !s.trim().is_empty() => p.line_comment = Some(s.trim().to_string()),
        _ => {}
    }
    Ok(p)
}

/// (trigger, description, contents, scope) of a .sublime-snippet.
pub fn read_snippet(text: &str) -> Option<(String, String, String, String)> {
    let grab = |tag: &str| -> Option<String> {
        let rx = regex::Regex::new(&format!(r"(?s)<{tag}>(.*?)</{tag}>")).ok()?;
        let raw = rx.captures(text)?.get(1)?.as_str().to_string();
        let raw = raw.trim();
        if let Some(inner) = raw.strip_prefix("<![CDATA[").and_then(|r| r.strip_suffix("]]>")) {
            return Some(inner.to_string());
        }
        Some(raw.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&"))
    };
    let content = grab("content")?;
    let trigger = grab("tabTrigger").unwrap_or_default();
    Some((trigger, grab("description").unwrap_or_default(), content, grab("scope").unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relaxed_json_allows_comments_and_trailing_commas() {
        let v = parse_relaxed_json("{\n // hi\n \"a\": [1, 2,], /* x */ \"b\": \"//not a comment\",\n}").expect("parses");
        assert_eq!(v["a"], json!([1, 2]));
        assert_eq!(v["b"], json!("//not a comment"));
    }

    #[test]
    fn snippet_reads_cdata() {
        let s = "<snippet><content><![CDATA[a ${1:b}]]></content><tabTrigger>/*</tabTrigger><scope>source.sqf</scope></snippet>";
        let (t, _, c, sc) = read_snippet(s).expect("reads");
        assert_eq!((t.as_str(), c.as_str(), sc.as_str()), ("/*", "a ${1:b}", "source.sqf"));
    }
}
