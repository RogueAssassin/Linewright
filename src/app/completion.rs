//! Auto-complete and snippets: a list under the caret while typing (package snippets and
//! completions for the file's syntax, then words already in the file), Tab-trigger snippet
//! expansion, and Tab / Shift+Tab through a snippet's fields.

use eframe::egui::{self, Align2, FontId, Key, Modifiers, Sense, Vec2};

use super::*;
use crate::buffer::Edit;
use crate::syntax::is_word_char;

pub(crate) struct Completion {
    items: Vec<Item>,
    selected: usize,
    /// Where the word being completed starts.
    start: Pos,
}

struct Item {
    label: String,
    detail: String,
    snippet: Option<String>,
}

impl LinewrightApp {
    /// The word (or symbol run, for triggers like "/*") just before the caret.
    fn prefix(&self) -> Option<(Pos, String)> {
        let d = &self.tabs[self.active];
        if d.sels.len() != 1 || !d.primary().is_empty() {
            return None;
        }
        let c = d.primary().caret;
        let line = &d.lines[c.line];
        let mut a = c.col;
        while a > 0 && is_word_char(line[a - 1]) {
            a -= 1;
        }
        if a == c.col {
            return None;
        }
        Some((Pos::new(c.line, a), line[a..c.col].iter().collect()))
    }

    /// Recomputes the list after typing (or closes it when nothing fits).
    pub(crate) fn refresh_completion(&mut self, typed: bool) {
        if !self.settings.auto_complete || self.recording.is_some() || (!typed && self.completion.is_none()) {
            self.completion = None;
            return;
        }
        let Some((start, prefix)) = self.prefix() else {
            self.completion = None;
            return;
        };
        if prefix.chars().count() < 2 {
            self.completion = None;
            return;
        }
        let lower = prefix.to_lowercase();
        let d = &self.tabs[self.active];
        let scope = d.scope();
        let mut items = Vec::new();
        for sn in self.packages.snippets_for(&scope) {
            if sn.trigger.to_lowercase().starts_with(&lower) {
                items.push(Item { label: sn.trigger.clone(), detail: if sn.description.is_empty() { sn.package.clone() } else { sn.description.clone() }, snippet: Some(sn.contents.clone()) });
            }
        }
        // words already in the file, nearest lines first
        let c = d.primary().caret;
        let mut seen = std::collections::HashSet::new();
        seen.insert(prefix.clone());
        let lo = c.line.saturating_sub(2000);
        let hi = (c.line + 2000).min(d.line_count() - 1);
        let order = (0..=(hi - lo)).map(|k| if k % 2 == 0 { c.line.saturating_sub(k / 2).max(lo) } else { (c.line + k / 2 + 1).min(hi) });
        'outer: for l in order {
            let s = &d.lines[l];
            let mut i = 0;
            while i < s.len() {
                if !is_word_char(s[i]) {
                    i += 1;
                    continue;
                }
                let st = i;
                while i < s.len() && is_word_char(s[i]) {
                    i += 1;
                }
                if l == c.line && st == start.col {
                    continue;
                }
                let w: String = s[st..i].iter().collect();
                if w.len() > prefix.len() && w.to_lowercase().starts_with(&lower) && seen.insert(w.clone()) {
                    items.push(Item { label: w, detail: String::new(), snippet: None });
                    if items.len() >= 40 {
                        break 'outer;
                    }
                }
            }
        }
        self.completion = if items.is_empty() { None } else { Some(Completion { items, selected: 0, start }) };
    }

    /// Keys for the open list, snippet fields and Escape. True when the key was used.
    pub(crate) fn completion_key(&mut self, key: Key, m: Modifiers) -> bool {
        if let Some(c) = &mut self.completion {
            match key {
                Key::ArrowDown if m.is_none() => {
                    c.selected = (c.selected + 1) % c.items.len();
                    return true;
                }
                Key::ArrowUp if m.is_none() => {
                    c.selected = (c.selected + c.items.len() - 1) % c.items.len();
                    return true;
                }
                Key::Enter | Key::Tab if m.is_none() => {
                    let i = c.selected;
                    self.accept_completion(i);
                    return true;
                }
                Key::Escape => {
                    self.completion = None;
                    return true;
                }
                _ => {
                    if !matches!(key, Key::Backspace | Key::Delete) {
                        self.completion = None;
                    }
                }
            }
        }
        if key == Key::Tab && m.shift && !m.command && !self.tabs[self.active].snippet_fields.is_empty() {
            // Shift+Tab inside a snippet: back to the start of the current field
            let d = &mut self.tabs[self.active];
            let p = d.primary().start();
            d.set_sels(vec![Sel::at(p)]);
            return true;
        }
        false
    }

    fn accept_completion(&mut self, i: usize) {
        let Some(c) = self.completion.take() else { return };
        let Some(item) = c.items.into_iter().nth(i) else { return };
        match item.snippet {
            Some(body) => self.insert_snippet(&body, Some(c.start)),
            None => {
                let d = &mut self.tabs[self.active];
                let caret = d.primary().caret;
                d.edit_each("complete", |_, _| Some(Edit::new(c.start, caret, item.label.clone())));
                d.break_undo_group();
            }
        }
        editor::ensure_caret_visible(&mut self.tabs[self.active], &self.editor, &self.settings);
    }

    /// Tab: next snippet field, or expand a snippet whose trigger is just before the caret.
    pub(crate) fn tab_key(&mut self) -> bool {
        let d = &mut self.tabs[self.active];
        if !d.snippet_fields.is_empty() {
            let (a, b) = d.snippet_fields.remove(0);
            d.set_sels(vec![Sel::new(a, b)]);
            editor::ensure_caret_visible(d, &self.editor, &self.settings);
            return true;
        }
        if d.sels.len() != 1 || !d.primary().is_empty() {
            return false;
        }
        let c = d.primary().caret;
        let before: String = d.lines[c.line][..c.col].iter().collect();
        let scope = d.scope();
        let best = self
            .packages
            .snippets_for(&scope)
            .into_iter()
            .filter(|s| !s.trigger.is_empty() && before.ends_with(&s.trigger))
            .filter(|s| {
                // a word trigger must start at a word boundary
                let start = before.chars().count() - s.trigger.chars().count();
                let first = s.trigger.chars().next().is_some_and(is_word_char);
                !first || start == 0 || !before.chars().nth(start - 1).is_some_and(is_word_char)
            })
            .max_by_key(|s| s.trigger.chars().count())
            .cloned();
        let Some(sn) = best else { return self.expand_abbreviation() };
        let start = Pos::new(c.line, c.col - sn.trigger.chars().count());
        self.insert_snippet(&sn.contents, Some(start));
        true
    }

    fn expand_abbreviation(&mut self) -> bool {
        let d = &self.tabs[self.active];
        if d.language().mode != crate::syntax::Mode::Markup {
            return false;
        }
        let c = d.primary().caret;
        let before: String = d.lines[c.line][..c.col].iter().collect();
        let Some(abbr) = crate::abbrev::find(&before) else { return false };
        let Some(body) = crate::abbrev::expand(abbr) else { return false };
        let start = Pos::new(c.line, c.col - abbr.chars().count());
        self.insert_snippet(&body, Some(start));
        true
    }

    /// Inserts a snippet at the primary caret (replacing from `from`, or the selection),
    /// selects its first field and remembers the rest for Tab.
    pub(crate) fn insert_snippet(&mut self, body: &str, from: Option<Pos>) {
        let d = &mut self.tabs[self.active];
        let p = d.primary();
        let (a, b) = match from {
            Some(f) => (f, p.caret),
            None => (p.start(), p.end()),
        };
        let selection = if from.is_none() { d.sel_text(&p) } else { String::new() };
        let indent = Document::leading_ws(&d.lines[a.line]);
        let unit = d.indent_unit();
        let ex = crate::snippets::expand(body, &indent, &unit, &selection);
        d.set_sels(vec![Sel::new(a, b)]);
        d.edit_each("snippet", |_, _| Some(Edit::new(a, b, ex.text.clone()).with_caret(a)));
        d.break_undo_group();
        // field character offsets -> positions
        let chars: Vec<char> = ex.text.chars().collect();
        let to_pos = |off: usize| {
            let mut line = a.line;
            let mut col = a.col;
            for &ch in &chars[..off.min(chars.len())] {
                if ch == '\n' {
                    line += 1;
                    col = 0;
                } else {
                    col += 1;
                }
            }
            Pos::new(line, col)
        };
        let mut fields: Vec<(Pos, Pos)> = ex.fields.iter().map(|&(s, e)| (to_pos(s), to_pos(e))).collect();
        let (fa, fb) = fields.remove(0);
        d.set_sels(vec![Sel::new(fa, fb)]);
        d.snippet_fields = fields;
        editor::ensure_caret_visible(d, &self.editor, &self.settings);
    }

    pub(crate) fn completion_ui(&mut self, ctx: &egui::Context) {
        let Some(c) = &self.completion else { return };
        let Some(at) = self.editor.caret_screen else { return };
        // close it when the caret has moved away from the word
        let caret = self.tabs[self.active].primary().caret;
        if caret.line != c.start.line || caret.col < c.start.col {
            self.completion = None;
            return;
        }
        let t = self.theme.clone();
        let mut clicked = None;
        let shown = c.items.len().min(10);
        let first = c.selected.saturating_sub(shown - 1);
        egui::Area::new(egui::Id::new("completion")).order(egui::Order::Foreground).fixed_pos(at + Vec2::new(-4.0, 2.0)).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).fill(t.popup).corner_radius(6.0).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
                ui.set_min_width(260.0);
                for (i, it) in c.items.iter().enumerate().skip(first).take(shown) {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(260.0), 22.0), Sense::click());
                    if i == c.selected {
                        ui.painter().rect_filled(rect, 4.0, t.popup_selected);
                    }
                    let mark = if it.snippet.is_some() { "◆ " } else { "" };
                    ui.painter().text(rect.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, format!("{mark}{}", it.label), FontId::monospace(13.0), t.foreground);
                    if !it.detail.is_empty() {
                        ui.painter().text(rect.right_center() - Vec2::new(8.0, 0.0), Align2::RIGHT_CENTER, &it.detail, FontId::proportional(11.5), t.chrome_text);
                    }
                    if resp.clicked() {
                        clicked = Some(i);
                    }
                }
            });
        });
        if let Some(i) = clicked {
            self.accept_completion(i);
        }
    }
}
