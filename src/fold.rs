//! Code folding and bracket checking.
//!
//! Folding works the same way for every braced language, SQF included: a block starts on a line that ends with `{` and stops at a line that starts with `}`.

use std::rc::Rc;

use crate::syntax::{Language, Mode};

type Line = Rc<Vec<char>>;

/// What a scan of the whole file found.
#[derive(Default)]
pub struct Outline {
    /// Foldable blocks as (header line, last hidden line), by header line.
    pub regions: Vec<(usize, usize)>,
    /// Brackets with no partner, as (line, column).
    pub unmatched: Vec<(usize, usize)>,
}

impl Outline {
    pub fn region_at_header(&self, line: usize) -> Option<(usize, usize)> {
        let i = self.regions.binary_search_by_key(&line, |r| r.0).ok()?;
        Some(self.regions[i])
    }

    /// The innermost block around a line (its header and closing line included).
    pub fn region_around(&self, line: usize) -> Option<(usize, usize)> {
        self.regions.iter().rev().copied().find(|&(s, e)| s <= line && line <= e + 1)
    }
}

/// Brackets inside strings and comments are ignored.
pub fn scan(lines: &[Line], lang: &Language) -> Outline {
    let chars = |s: &str| s.chars().collect::<Vec<char>>();
    let line_comment = lang.line_comment.map(chars).unwrap_or_default();
    let block = lang.block.map(|(a, b)| (chars(a), chars(b)));
    let backslash = !matches!(lang.name, "SQF" | "PowerShell" | "Batch");
    let at = |l: &[char], i: usize, m: &[char]| !m.is_empty() && l[i..].starts_with(m);

    let mut out = Outline::default();
    // open brackets: (character, line, column, nothing but comments after it)
    let mut stack: Vec<(char, usize, usize, bool)> = Vec::new();
    let mut in_comment = false;
    // a string that runs over lines: (closing marks, backslash escapes)
    let mut in_string: Option<(Vec<char>, bool)> = None;

    for (n, line) in lines.iter().enumerate() {
        let l: &[char] = line;
        let mut i = 0;
        let mut code_seen = false;
        // the bracket that is so far the last code on this line
        let mut last_open: Option<usize> = None;
        while i < l.len() {
            if in_comment {
                match &block {
                    Some((_, end)) if at(l, i, end) => {
                        in_comment = false;
                        i += end.len();
                    }
                    _ => i += 1,
                }
                continue;
            }
            if let Some((end, escapes)) = &in_string {
                if *escapes && l[i] == '\\' {
                    i += 2;
                } else if at(l, i, end) {
                    i += end.len();
                    in_string = None;
                } else {
                    i += 1;
                }
                continue;
            }
            let c = l[i];
            if let Some((start, _)) = &block {
                if at(l, i, start) {
                    in_comment = true;
                    i += start.len();
                    continue;
                }
            }
            if at(l, i, &line_comment) {
                break;
            }
            if lang.quotes.contains(c) {
                let triple = [c, c, c];
                let verbatim = c == '"' && lang.name == "C#" && i > 0 && (l[i - 1] == '@' || (i > 1 && l[i - 1] == '$' && l[i - 2] == '@'));
                // SQF strings may run over lines; a doubled quote just closes and reopens
                let spans = if lang.name == "SQF" {
                    Some((vec![c], false))
                } else if lang.name == "Python" && at(l, i, &triple) {
                    Some((triple.to_vec(), true))
                } else if verbatim {
                    Some((vec![c], false))
                } else if c == '`' {
                    Some((vec![c], backslash))
                } else {
                    None
                };
                code_seen = true;
                last_open = None;
                if let Some(s) = spans {
                    i += s.0.len();
                    in_string = Some(s);
                    continue;
                }
                // a quote with no partner on the line is just a character (a Rust lifetime)
                let mut j = i + 1;
                while j < l.len() && l[j] != c {
                    j += if backslash && l[j] == '\\' { 2 } else { 1 };
                }
                let lifetime = lang.name == "Rust" && c == '\'';
                i = if j < l.len() && !lifetime { j + 1 } else { i + 1 };
                continue;
            }
            match c {
                '(' | '[' | '{' => {
                    stack.push((c, n, i, false));
                    last_open = Some(stack.len() - 1);
                }
                ')' | ']' | '}' => {
                    last_open = None;
                    let want = match c {
                        ')' => '(',
                        ']' => '[',
                        _ => '{',
                    };
                    match stack.iter().rposition(|o| o.0 == want) {
                        Some(k) => {
                            // anything opened since then was never closed
                            out.unmatched.extend(stack.drain(k + 1..).map(|o| (o.1, o.2)));
                            if let Some((_, open_line, _, ends_line)) = stack.pop() {
                                if c == '}' && ends_line && !code_seen && n > open_line + 1 {
                                    out.regions.push((open_line, n - 1));
                                }
                            }
                        }
                        None => out.unmatched.push((n, i)),
                    }
                }
                _ if !c.is_whitespace() => last_open = None,
                _ => {}
            }
            code_seen |= !c.is_whitespace();
            i += 1;
        }
        if let Some(o) = last_open.and_then(|k| stack.get_mut(k)) {
            o.3 = true;
        }
    }
    out.unmatched.extend(stack.iter().map(|o| (o.1, o.2)));
    if lang.mode != Mode::Code {
        out.unmatched.clear();
    }
    out.unmatched.sort_unstable();
    out.regions.sort_unstable();
    out.regions.dedup_by_key(|r| r.0);
    out
}

/// Which lines are folded away, and the mapping between lines and screen rows.
#[derive(Default)]
pub struct Folds {
    /// (header line, last hidden line), by header line. Blocks may nest.
    list: Vec<(usize, usize)>,
    /// The hidden lines merged: (first, last, hidden lines before first).
    hidden: Vec<(usize, usize, usize)>,
    /// Counts changes, so row maps know when to rebuild.
    pub generation: u64,
}

impl Folds {
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn is_header(&self, line: usize) -> bool {
        self.list.binary_search_by_key(&line, |f| f.0).is_ok()
    }

    /// The last line hidden under a folded header.
    pub fn last_of(&self, header: usize) -> Option<usize> {
        let i = self.list.binary_search_by_key(&header, |f| f.0).ok()?;
        Some(self.list[i].1)
    }

    pub fn is_hidden(&self, line: usize) -> bool {
        let i = self.hidden.partition_point(|h| h.1 < line);
        self.hidden.get(i).is_some_and(|h| h.0 <= line)
    }

    /// The screen row of a line; a hidden line gives its header's row.
    pub fn row_of(&self, line: usize) -> usize {
        let i = self.hidden.partition_point(|h| h.1 < line);
        match self.hidden.get(i) {
            Some(&(first, _, before)) if first <= line => first - 1 - before,
            _ => line - i.checked_sub(1).map_or(0, |p| self.hidden[p].2 + self.hidden[p].1 + 1 - self.hidden[p].0),
        }
    }

    pub fn line_at(&self, row: usize) -> usize {
        // blocks whose header sits above this row
        let i = self.hidden.partition_point(|h| h.0 - 1 - h.2 < row);
        row + i.checked_sub(1).map_or(0, |p| self.hidden[p].2 + self.hidden[p].1 + 1 - self.hidden[p].0)
    }

    pub fn rows(&self, lines: usize) -> usize {
        lines - self.hidden.last().map_or(0, |h| h.2 + h.1 + 1 - h.0)
    }

    pub fn add(&mut self, header: usize, last: usize) {
        if last <= header {
            return;
        }
        match self.list.binary_search_by_key(&header, |f| f.0) {
            Ok(i) => self.list[i].1 = last,
            Err(i) => self.list.insert(i, (header, last)),
        }
        self.rebuild();
    }

    pub fn remove(&mut self, header: usize) {
        self.list.retain(|f| f.0 != header);
        self.rebuild();
    }

    pub fn clear(&mut self) {
        self.list.clear();
        self.hidden.clear();
        self.generation += 1;
    }

    /// Opens every block that hides this line.
    pub fn reveal(&mut self, line: usize) {
        self.list.retain(|f| !(f.0 < line && line <= f.1));
        self.rebuild();
    }

    /// Keeps folds on the same text after `removed` line breaks from `first` became `added`.
    /// `whole_lines` says the line the edit ended on moved down or up as a whole.
    pub fn edit(&mut self, first: usize, removed: usize, added: usize, whole_lines: bool) {
        if removed == added || self.list.is_empty() {
            return;
        }
        let end = first + removed;
        let shift = |l: usize| {
            if l > end || (l == end && whole_lines) {
                l + added - removed
            } else if l > first + added {
                first
            } else {
                l
            }
        };
        for f in self.list.iter_mut() {
            *f = (shift(f.0), shift(f.1));
        }
        self.list.retain(|f| f.1 > f.0);
        self.list.dedup_by_key(|f| f.0);
        self.rebuild();
    }

    fn rebuild(&mut self) {
        self.generation += 1;
        self.hidden.clear();
        let mut before = 0;
        for &(header, last) in &self.list {
            let first = header + 1;
            match self.hidden.last_mut() {
                Some(h) if first <= h.1 + 1 => {
                    if last > h.1 {
                        before += last - h.1;
                        h.1 = last;
                    }
                }
                _ => {
                    self.hidden.push((first, last, before));
                    before += last + 1 - first;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(s: &str) -> Vec<Line> {
        s.split('\n').map(|l| Rc::new(l.chars().collect())).collect()
    }

    fn lang(name: &str) -> &'static Language {
        crate::syntax::languages().iter().find(|l| l.name == name).unwrap()
    }

    #[test]
    fn csharp_block_folds_like_sqf() {
        let src = "string[] Hooks =\n{\n    a(), // }\n    \"{\", @\"c:\\\"\n};\nvar x = new[] { 1 };";
        let o = scan(&lines(src), lang("C#"));
        assert_eq!(o.regions, vec![(1, 3)]);
        assert!(o.unmatched.is_empty());
    }

    #[test]
    fn a_missing_bracket_is_reported() {
        let o = scan(&lines("void f()\n{\n    g(1;\n}"), lang("C / C++"));
        assert_eq!(o.unmatched, vec![(2, 5)]);
        assert_eq!(o.regions, vec![(1, 2)]);
        assert_eq!(scan(&lines("if (a) {\n  b = 1;"), lang("SQF")).unmatched, vec![(0, 7)]);
        assert!(scan(&lines("1) (unfinished"), lang("Plain Text")).unmatched.is_empty());
    }

    #[test]
    fn rows_skip_folded_lines() {
        let mut f = Folds::default();
        f.add(1, 4);
        f.add(2, 3); // nested inside the first
        f.add(7, 8);
        assert_eq!(f.rows(12), 8);
        let shown: Vec<usize> = (0..8).map(|r| f.line_at(r)).collect();
        assert_eq!(shown, vec![0, 1, 5, 6, 7, 9, 10, 11]);
        for (row, &line) in shown.iter().enumerate() {
            assert_eq!(f.row_of(line), row);
        }
        assert_eq!(f.row_of(3), 1);
        f.edit(0, 0, 2, false); // two lines typed at the end of line 0
        assert!(f.is_header(3) && f.is_hidden(6) && !f.is_hidden(7));
        f.reveal(5);
        assert!(!f.is_header(3) && f.is_header(9));
    }
}
