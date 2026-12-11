//! `.editorconfig` files: per-project indentation, line endings and tidy-on-save.

use std::path::Path;

use regex::Regex;

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Rules {
    pub use_spaces: Option<bool>,
    pub tab_size: Option<usize>,
    pub crlf: Option<bool>,
    pub trim: Option<bool>,
    pub final_newline: Option<bool>,
}

/// The rules for a file, from the `.editorconfig` files above it. Nearer ones win.
pub fn for_path(path: &Path) -> Rules {
    let mut found = Vec::new();
    for dir in path.ancestors().skip(1) {
        let Ok(text) = std::fs::read_to_string(dir.join(".editorconfig")) else { continue };
        let root = text.lines().take_while(|l| !l.trim_start().starts_with('[')).any(|l| setting(l).is_some_and(|(k, v)| k == "root" && v == "true"));
        let name = path.strip_prefix(dir).unwrap_or(path).to_string_lossy().replace('\\', "/");
        found.push((text, name));
        if root {
            break;
        }
    }
    let mut rules = Rules::default();
    for (text, name) in found.iter().rev() {
        apply(&mut rules, text, name);
    }
    rules
}

fn setting(line: &str) -> Option<(String, String)> {
    let line = line.trim();
    if line.starts_with(['#', ';']) {
        return None;
    }
    let (k, v) = line.split_once('=')?;
    Some((k.trim().to_lowercase(), v.trim().to_lowercase()))
}

/// `name` is the file's path relative to the folder holding this `.editorconfig`.
fn apply(rules: &mut Rules, text: &str, name: &str) {
    let mut matching = false;
    for line in text.lines() {
        let t = line.trim();
        if let Some(pattern) = t.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
            matching = glob(pattern).is_some_and(|rx| rx.is_match(name));
            continue;
        }
        let Some((k, v)) = setting(t).filter(|_| matching) else { continue };
        let flag = || v.parse::<bool>().ok();
        match k.as_str() {
            "indent_style" => rules.use_spaces = Some(v == "space"),
            "indent_size" | "tab_width" => rules.tab_size = v.parse().ok().filter(|n| (1..=16).contains(n)).or(rules.tab_size),
            "end_of_line" => rules.crlf = Some(v == "crlf"),
            "trim_trailing_whitespace" => rules.trim = flag(),
            "insert_final_newline" => rules.final_newline = flag(),
            _ => {}
        }
    }
}

/// `*`, `**`, `?`, `[ab]` and `{a,b}`. A pattern without a slash matches in any folder.
fn glob(pattern: &str) -> Option<Regex> {
    let mut out = String::from(if pattern.trim_start_matches('/').contains('/') || pattern.starts_with('/') { "^" } else { "(^|/)" });
    let mut chars = pattern.trim_start_matches('/').chars().peekable();
    let mut braces = 0;
    while let Some(c) = chars.next() {
        match c {
            '*' if chars.next_if_eq(&'*').is_some() => out.push_str(".*"),
            '*' => out.push_str("[^/]*"),
            '?' => out.push_str("[^/]"),
            '{' => {
                braces += 1;
                out.push_str("(?:");
            }
            '}' if braces > 0 => {
                braces -= 1;
                out.push(')');
            }
            ',' if braces > 0 => out.push('|'),
            '[' | ']' => out.push(c),
            c => out.push_str(&regex::escape(&c.to_string())),
        }
    }
    out.push('$');
    Regex::new(&out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_match_and_later_ones_win() {
        let text = "root = true\n[*]\nindent_style = space\nindent_size = 4\nend_of_line = lf\n[*.{yml,json}]\nindent_size = 2\n[src/**]\ninsert_final_newline = true";
        let mut r = Rules::default();
        apply(&mut r, text, "a/b.yml");
        assert_eq!(r, Rules { use_spaces: Some(true), tab_size: Some(2), crlf: Some(false), trim: None, final_newline: None });
        let mut r = Rules::default();
        apply(&mut r, text, "src/x/main.rs");
        assert_eq!((r.tab_size, r.final_newline), (Some(4), Some(true)));
    }
}
