//! Go to Definition, jumping between unsaved changes, and keyboard macros.

use std::path::PathBuf;

use eframe::egui::{Key, Modifiers};

use super::*;
use crate::syntax::{is_word_char, languages};

/// One recorded action.
#[derive(Clone)]
pub(crate) enum Step {
    Key(Key, Modifiers),
    Text(String),
    Command(String),
    Cut,
    Paste(String),
}

/// A place a symbol is defined: an open or closed file, and a line.
pub(crate) struct Definition {
    pub path: Option<PathBuf>,
    pub tab: Option<usize>,
    pub line: usize,
    pub name: String,
}

/// Folder search limits, so one key press can't stall on a huge tree.
const MAX_FILES: usize = 5000;
const MAX_BYTES: u64 = 1024 * 1024;

/// Commands a macro can replay: those that only move or edit text.
fn recordable(id: &str) -> bool {
    const IDS: &[&str] = &[
        "undo", "redo", "toggle_comment", "toggle_block_comment", "delete_to_bol", "delete_to_eol", "duplicate_line",
        "delete_line", "move_line_up", "move_line_down", "join_lines", "indent", "outdent", "insert_line_after",
        "insert_line_before", "sort_lines", "sort_lines_case", "reverse_lines", "unique_lines", "upper_case",
        "lower_case", "title_case", "trim_trailing", "select_all", "select_line", "expand_word", "skip_occurrence",
        "select_all_occurrences", "split_lines", "caret_above", "caret_below", "single_caret", "select_brackets",
        "jump_bracket", "find_next", "find_prev", "find_under",
    ];
    IDS.contains(&id)
}

impl LinewrightApp {
    pub(crate) fn record(&mut self, step: Step) {
        if let Some(steps) = &mut self.recording {
            steps.push(step);
        }
    }

    pub(crate) fn record_command(&mut self, id: &str) {
        if self.recording.is_some() && recordable(id) {
            self.record(Step::Command(id.to_string()));
        }
    }

    pub(crate) fn toggle_macro_recording(&mut self) {
        match self.recording.take() {
            Some(steps) => {
                self.set_status(format!("Macro recorded, {} step(s). Ctrl+Shift+Q plays it", steps.len()));
                self.macro_steps = steps;
            }
            None => {
                self.completion = None;
                self.recording = Some(Vec::new());
                self.set_status("Recording macro (Ctrl+Q stops)");
            }
        }
    }

    pub(crate) fn play_macro(&mut self, ctx: &egui::Context) {
        if self.recording.is_some() {
            return self.set_status("Stop recording before playing the macro");
        }
        if self.macro_steps.is_empty() {
            return self.set_status("No macro yet (Ctrl+Q records one)");
        }
        for step in self.macro_steps.clone() {
            match step {
                Step::Command(id) => self.run(ctx, &id),
                Step::Key(key, mods) => {
                    if !(key == Key::Tab && mods.is_none() && self.tab_key()) {
                        let d = &mut self.tabs[self.active];
                        editor::handle_key(d, &self.settings, &self.editor, key, mods);
                    }
                }
                Step::Text(t) => {
                    let d = &mut self.tabs[self.active];
                    let mut chars = t.chars();
                    match (chars.next(), chars.next()) {
                        (Some(ch), None) => editor::type_char(d, &self.settings, ch),
                        _ => editor::insert_text(d, &t),
                    }
                }
                Step::Cut => {
                    if let Some(t) = editor::cut_text(&mut self.tabs[self.active], self.settings.copy_with_empty_selection) {
                        ctx.copy_text(t);
                    }
                }
                Step::Paste(t) => editor::paste_text(&mut self.tabs[self.active], &t),
            }
        }
        editor::ensure_caret_visible(&mut self.tabs[self.active], &self.editor, &self.settings);
    }

    /// The selected word, or the word the caret touches.
    fn word_at_caret(&self) -> String {
        let d = &self.tabs[self.active];
        let sel = d.primary();
        if !sel.is_empty() {
            return d.sel_text(&sel);
        }
        let line = &d.lines[sel.caret.line];
        let at = sel.caret.col.min(line.len());
        let start = at - line[..at].iter().rev().take_while(|c| is_word_char(**c)).count();
        let end = at + line[at..].iter().take_while(|c| is_word_char(**c)).count();
        line[start..end].iter().collect()
    }

    /// Definitions of `word`: this file first, then other tabs, then the open folder.
    fn find_definitions(&mut self, word: &str) -> Vec<Definition> {
        let mut out = Vec::new();
        let order = std::iter::once(self.active).chain((0..self.tabs.len()).filter(|i| *i != self.active));
        for i in order {
            let d = &self.tabs[i];
            for (line, name) in d.language().symbols(&d.lines) {
                if name == word {
                    out.push(Definition { path: d.path.clone(), tab: Some(i), line, name });
                }
            }
        }
        let Some(folder) = self.folder.clone() else { return out };
        if self.file_index.is_empty() {
            self.file_index = index_folder(&folder, &self.settings);
        }
        let lang = self.tabs[self.active].language();
        let same_language = |p: &&PathBuf| {
            let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            lang.extensions.contains(&ext.as_str()) && languages().iter().any(|l| l.symbol.is_some() && l.name == lang.name)
        };
        for p in self.file_index.iter().filter(same_language).take(MAX_FILES) {
            if self.tab_for_path(p).is_some() || std::fs::metadata(p).map_or(true, |m| m.len() > MAX_BYTES) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(p) else { continue };
            if !text.contains(word) {
                continue;
            }
            let lines: Vec<_> = text.lines().map(|l| std::rc::Rc::new(l.chars().collect())).collect();
            for (line, name) in lang.symbols(&lines) {
                if name == word {
                    out.push(Definition { path: Some(p.clone()), tab: None, line, name });
                }
            }
        }
        out
    }

    pub(crate) fn goto_definition(&mut self) {
        let word = self.word_at_caret();
        if word.is_empty() {
            return self.set_status("Put the caret on a name first");
        }
        self.definitions = self.find_definitions(&word);
        match self.definitions.len() {
            0 => self.set_status(format!("No definition of \"{word}\" found")),
            1 => self.open_definition(0),
            _ => self.open_overlay(OverlayKind::Definitions, ""),
        }
    }

    pub(crate) fn open_definition(&mut self, i: usize) {
        let Some(d) = self.definitions.get(i) else { return };
        let (path, tab, line) = (d.path.clone(), d.tab, d.line);
        let here = &self.tabs[self.active];
        self.jumps.push((here.path.clone(), self.active, here.primary().caret));
        match (tab, path) {
            (Some(t), _) => self.active = t.min(self.tabs.len() - 1),
            (None, Some(p)) => {
                if !self.open_path(&p) {
                    return;
                }
            }
            (None, None) => return,
        }
        self.goto_line(line + 1);
    }

    pub(crate) fn jump_back(&mut self) {
        let Some((path, tab, pos)) = self.jumps.pop() else { return self.set_status("Nothing to jump back to") };
        match path {
            Some(p) => {
                if !self.open_path(&p) {
                    return;
                }
            }
            None => self.active = tab.min(self.tabs.len() - 1),
        }
        let d = &mut self.tabs[self.active];
        let line = pos.line.min(d.line_count() - 1);
        d.set_sels(vec![Sel::at(Pos::new(line, pos.col.min(d.line_len(line))))]);
        editor::center_on_caret(d, &self.editor, &self.settings);
    }

    pub(crate) fn goto_change(&mut self, back: bool) {
        let d = &mut self.tabs[self.active];
        let here = d.primary().caret.line;
        let last = d.line_count() - 1;
        let starts: Vec<usize> = d.changes().iter().map(|h| h.start.min(last)).collect();
        let next = if back {
            starts.iter().rev().find(|l| **l < here).or(starts.last())
        } else {
            starts.iter().find(|l| **l > here).or(starts.first())
        };
        match next {
            Some(&l) => self.goto_line(l + 1),
            None => self.set_status("No unsaved changes"),
        }
    }
}
