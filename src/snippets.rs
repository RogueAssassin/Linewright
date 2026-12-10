//! Snippet bodies in the Sublime/TextMate form: `$1`, `${2:default}`, `$0`, nested fields,
//! `\$` escapes and `$SELECTION`. Expansion gives the text and the field ranges in Tab order.

use std::collections::BTreeMap;

pub struct Expanded {
    pub text: String,
    /// Character ranges of the fields, in Tab order ($1, $2, ... then $0).
    pub fields: Vec<(usize, usize)>,
}

struct Parser<'a> {
    chars: Vec<char>,
    i: usize,
    out: Vec<char>,
    fields: BTreeMap<u32, (usize, usize)>,
    indent: &'a str,
    unit: &'a str,
    selection: &'a str,
}

impl Parser<'_> {
    fn push_str(&mut self, s: &str) {
        self.out.extend(s.chars());
    }

    /// Parses until the end, or until an unmatched '}' when `nested`.
    fn run(&mut self, nested: bool) {
        while self.i < self.chars.len() {
            let c = self.chars[self.i];
            match c {
                '\\' if self.i + 1 < self.chars.len() && matches!(self.chars[self.i + 1], '$' | '}' | '\\') => {
                    self.out.push(self.chars[self.i + 1]);
                    self.i += 2;
                }
                '}' if nested => return,
                '$' => self.dollar(),
                '\n' => {
                    self.out.push('\n');
                    let ind = self.indent.to_string();
                    self.push_str(&ind);
                    self.i += 1;
                }
                '\t' => {
                    let u = self.unit.to_string();
                    self.push_str(&u);
                    self.i += 1;
                }
                _ => {
                    self.out.push(c);
                    self.i += 1;
                }
            }
        }
    }

    fn number(&mut self) -> Option<u32> {
        let start = self.i;
        while self.i < self.chars.len() && self.chars[self.i].is_ascii_digit() {
            self.i += 1;
        }
        self.chars[start..self.i].iter().collect::<String>().parse().ok()
    }

    fn name(&mut self) -> String {
        let start = self.i;
        while self.i < self.chars.len() && (self.chars[self.i].is_ascii_alphanumeric() || self.chars[self.i] == '_') {
            self.i += 1;
        }
        self.chars[start..self.i].iter().collect()
    }

    fn variable(&mut self, name: &str) {
        let v = match name {
            "SELECTION" | "TM_SELECTED_TEXT" => self.selection.to_string(),
            _ => String::new(),
        };
        self.push_str(&v);
    }

    fn dollar(&mut self) {
        self.i += 1; // '$'
        match self.chars.get(self.i) {
            Some(d) if d.is_ascii_digit() => {
                let n = self.number().unwrap_or(0);
                let at = self.out.len();
                self.fields.entry(n).or_insert((at, at));
            }
            Some('{') => {
                self.i += 1;
                if self.chars.get(self.i).is_some_and(|c| c.is_ascii_digit()) {
                    let n = self.number().unwrap_or(0);
                    let start = self.out.len();
                    if self.chars.get(self.i) == Some(&':') {
                        self.i += 1;
                        self.run(true);
                    } else {
                        // ${1/regex/format/} transforms and unknown forms: skip to the brace
                        self.skip_to_brace();
                    }
                    self.i += 1; // '}'
                    let end = self.out.len();
                    self.fields.entry(n).or_insert((start, end));
                } else {
                    let name = self.name();
                    if self.chars.get(self.i) == Some(&':') {
                        self.i += 1;
                        let before = self.out.len();
                        self.run(true);
                        if name == "SELECTION" && !self.selection.is_empty() {
                            self.out.truncate(before);
                            self.variable(&name);
                        }
                    } else {
                        self.skip_to_brace();
                        self.variable(&name);
                    }
                    self.i += 1;
                }
            }
            Some(c) if c.is_ascii_alphabetic() || *c == '_' => {
                let name = self.name();
                self.variable(&name);
            }
            _ => self.out.push('$'),
        }
    }

    fn skip_to_brace(&mut self) {
        let mut depth = 0;
        while self.i < self.chars.len() {
            match self.chars[self.i] {
                '\\' => self.i += 1,
                '{' => depth += 1,
                '}' if depth == 0 => return,
                '}' => depth -= 1,
                _ => {}
            }
            self.i += 1;
        }
    }
}

/// Expands a snippet body. `indent` is added after each newline; `unit` replaces tabs.
pub fn expand(body: &str, indent: &str, unit: &str, selection: &str) -> Expanded {
    let mut p = Parser { chars: body.chars().collect(), i: 0, out: Vec::new(), fields: BTreeMap::new(), indent, unit, selection };
    p.run(false);
    let end = p.out.len();
    let zero = p.fields.remove(&0).unwrap_or((end, end));
    let mut fields: Vec<(usize, usize)> = p.fields.into_values().collect();
    fields.push(zero);
    Expanded { text: p.out.into_iter().collect(), fields }
}

#[cfg(test)]
mod tests {
    use super::expand;

    #[test]
    fn fields_in_tab_order() {
        let e = expand("try\n{\n\t${1}\n}\ncatch (${2:Exception} ex)\n{\n\t${0:throw;}\n}", "", "    ", "");
        assert!(e.text.starts_with("try\n{\n    \n}"));
        assert_eq!(e.fields.len(), 3);
        let (s, t) = e.fields[1];
        assert_eq!(&e.text.chars().collect::<Vec<_>>()[s..t].iter().collect::<String>(), "Exception");
        let (s0, t0) = e.fields[2];
        assert_eq!(&e.text.chars().collect::<Vec<_>>()[s0..t0].iter().collect::<String>(), "throw;");
    }

    #[test]
    fn escapes_and_nested() {
        let e = expand("\\$${1:a ${2:b}}", "", "\t", "");
        assert_eq!(e.text, "$a b");
        assert_eq!(e.fields[0], (1, 4));
        assert_eq!(e.fields[1], (3, 4));
    }
}
