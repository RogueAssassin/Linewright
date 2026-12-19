//! Commands: everything a menu item, shortcut or the command palette can do.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use eframe::egui::{self, Key, Modifiers};

use super::*;
use crate::buffer::Edit;
use crate::editor::KeyResult;
use crate::encoding::Encoding;
use crate::fuzzy;
use super::extras;

/// Every command: (id, label shown in menus and the palette, shortcut text).
pub const COMMANDS: &[(&str, &str, &str)] = &[
    ("new_file", "File: New File", "Ctrl+N"),
    ("open_file", "File: Open File…", "Ctrl+O"),
    ("open_folder", "File: Open Folder…", ""),
    ("save", "File: Save", "Ctrl+S"),
    ("save_as", "File: Save As…", "Ctrl+Shift+S"),
    ("save_all", "File: Save All", ""),
    ("revert", "File: Revert to Saved", ""),
    ("compare_saved", "File: Compare with Saved", ""),
    ("compare_file", "File: Compare with File…", ""),
    ("close_tab", "File: Close Tab", "Ctrl+W"),
    ("close_all", "File: Close All Tabs", "Ctrl+Shift+W"),
    ("reopen_closed", "File: Reopen Closed Tab", "Ctrl+Shift+T"),
    ("quit", "File: Exit", ""),
    ("undo", "Edit: Undo", "Ctrl+Z"),
    ("redo", "Edit: Redo", "Ctrl+Y"),
    ("cut", "Edit: Cut", "Ctrl+X"),
    ("copy", "Edit: Copy", "Ctrl+C"),
    ("paste", "Edit: Paste", "Ctrl+V"),
    ("toggle_comment", "Edit: Toggle Comment", "Ctrl+/"),
    ("toggle_block_comment", "Edit: Toggle Block Comment", "Ctrl+Shift+/"),
    ("delete_to_bol", "Edit: Delete to Start of Line", "Ctrl+Shift+Backspace"),
    ("delete_to_eol", "Edit: Delete to End of Line", "Ctrl+Shift+Delete"),
    ("duplicate_line", "Edit: Duplicate Line", "Ctrl+Shift+D"),
    ("delete_line", "Edit: Delete Line", "Ctrl+Shift+K"),
    ("move_line_up", "Edit: Move Line Up", "Ctrl+Shift+Up"),
    ("move_line_down", "Edit: Move Line Down", "Ctrl+Shift+Down"),
    ("join_lines", "Edit: Join Lines", "Ctrl+Shift+J"),
    ("indent", "Edit: Indent", "Ctrl+]"),
    ("outdent", "Edit: Unindent", "Ctrl+["),
    ("insert_line_after", "Edit: Insert Line After", "Ctrl+Enter"),
    ("insert_line_before", "Edit: Insert Line Before", "Ctrl+Shift+Enter"),
    ("format_document", "Edit: Format JSON or XML", "Ctrl+Shift+I"),
    ("sort_lines", "Edit: Sort Lines", "F9"),
    ("sort_lines_case", "Edit: Sort Lines (Case Sensitive)", "Ctrl+F9"),
    ("reverse_lines", "Edit: Reverse Lines", ""),
    ("unique_lines", "Edit: Remove Duplicate Lines", ""),
    ("upper_case", "Edit: Convert to UPPER CASE", "Ctrl+K, Ctrl+U"),
    ("lower_case", "Edit: Convert to lower case", "Ctrl+K, Ctrl+L"),
    ("title_case", "Edit: Convert to Title Case", ""),
    ("trim_trailing", "Edit: Trim Trailing Whitespace", ""),
    ("indent_spaces", "Edit: Convert Indentation to Spaces", ""),
    ("indent_tabs", "Edit: Convert Indentation to Tabs", ""),
    ("select_all", "Selection: Select All", "Ctrl+A"),
    ("select_line", "Selection: Expand to Line", "Ctrl+L"),
    ("expand_word", "Selection: Add Next Occurrence", "Ctrl+D"),
    ("skip_occurrence", "Selection: Skip This Occurrence", "Ctrl+K, Ctrl+D"),
    ("select_all_occurrences", "Selection: Select All Occurrences", "Alt+F3"),
    ("split_lines", "Selection: Split into Lines", "Ctrl+Shift+L"),
    ("caret_above", "Selection: Add Cursor Above", "Ctrl+Alt+Up"),
    ("caret_below", "Selection: Add Cursor Below", "Ctrl+Alt+Down"),
    ("single_caret", "Selection: Single Cursor", "Esc"),
    ("select_brackets", "Selection: Expand to Brackets", "Ctrl+Shift+M"),
    ("jump_bracket", "Goto: Jump to Matching Bracket", "Ctrl+M"),
    ("fold", "Fold: Fold Block or Selection", "Ctrl+Shift+["),
    ("unfold", "Fold: Unfold", "Ctrl+Shift+]"),
    ("fold_all", "Fold: Fold All", "Ctrl+K, Ctrl+1"),
    ("unfold_all", "Fold: Unfold All", "Ctrl+K, Ctrl+J"),
    ("next_unmatched", "Goto: Next Unmatched Bracket", ""),
    ("goto_definition", "Goto: Go to Definition", "F12"),
    ("jump_back", "Goto: Jump Back", "Alt+-"),
    ("next_change", "Goto: Next Change", "Alt+."),
    ("prev_change", "Goto: Previous Change", "Alt+,"),
    ("revert_change", "Edit: Revert Change at Cursor", ""),
    ("macro_record", "Tools: Record / Stop Macro", "Ctrl+Q"),
    ("macro_play", "Tools: Play Macro", "Ctrl+Shift+Q"),
    ("find", "Find: Find…", "Ctrl+F"),
    ("replace", "Find: Replace…", "Ctrl+H"),
    ("find_next", "Find: Find Next", "F3"),
    ("find_prev", "Find: Find Previous", "Shift+F3"),
    ("find_under", "Find: Find Word Under Cursor", "Ctrl+F3"),
    ("find_all", "Find: Select All Matches", "Alt+Enter"),
    ("use_selection_for_find", "Find: Use Selection for Find", "Ctrl+E"),
    ("replace_next", "Find: Replace Next", "Ctrl+Shift+H"),
    ("find_in_files", "Find: Find in Folder…", "Ctrl+Shift+F"),
    ("goto_anything", "Goto: Go to File…", "Ctrl+P"),
    ("goto_symbol", "Goto: Go to Symbol…", "Ctrl+R"),
    ("goto_line", "Goto: Go to Line…", "Ctrl+G"),
    ("command_palette", "Goto: Command Palette", "Ctrl+Shift+P"),
    ("next_tab", "Goto: Next Tab", "Ctrl+Tab"),
    ("prev_tab", "Goto: Previous Tab", "Ctrl+Shift+Tab"),
    ("toggle_bookmark", "Bookmarks: Toggle", "Ctrl+F2"),
    ("next_bookmark", "Bookmarks: Next", "F2"),
    ("prev_bookmark", "Bookmarks: Previous", "Shift+F2"),
    ("clear_bookmarks", "Bookmarks: Clear All", "Ctrl+Shift+F2"),
    ("toggle_sidebar", "View: Toggle Sidebar", "Ctrl+K, Ctrl+B"),
    ("toggle_minimap", "View: Toggle Minimap", ""),
    ("toggle_line_numbers", "View: Toggle Line Numbers", ""),
    ("toggle_indent_guides", "View: Toggle Indent Guides", ""),
    ("toggle_current_line", "View: Toggle Current Line Highlight", ""),
    ("toggle_ruler", "View: Toggle Ruler at Column 80", ""),
    ("toggle_split", "View: Split Editor", "Ctrl+\\"),
    ("toggle_word_wrap", "View: Toggle Word Wrap", "Alt+Z"),
    ("toggle_white_space", "View: Toggle Show Spaces and Tabs", ""),
    ("toggle_theme", "View: Switch Light / Dark Theme", ""),
    ("zoom_in", "View: Larger Text", "Ctrl+="),
    ("zoom_out", "View: Smaller Text", "Ctrl+-"),
    ("zoom_reset", "View: Reset Text Size", ""),
    ("fullscreen", "View: Full Screen", "F11"),
    ("distraction_free", "View: Distraction Free Mode", "Shift+F11"),
    ("toggle_output", "View: Toggle Output Panel", "Ctrl+`"),
    ("build", "Tools: Run / Build Current File", "Ctrl+B"),
    ("cancel_build", "Tools: Stop Running", "Ctrl+Alt+B"),
    ("build_with", "Tools: Build With…", "Ctrl+Shift+B"),
    ("insert_snippet", "Snippets: Insert Snippet…", ""),
    ("code_diagnostics_analyze", "Code Diagnostics: Analyze Current File", ""),
    ("code_diagnostics_clear", "Code Diagnostics: Clear Issue Markers", ""),
    ("package_manager", "Packages: Package Manager…", ""),
    ("install_package", "Packages: Install Package from File…", ""),
    ("add_package_folder", "Packages: Add Package Folder…", ""),
    ("open_packages_folder", "Packages: Open Packages Folder", ""),
    ("reload_packages", "Packages: Reload Packages", ""),
    ("toggle_auto_complete", "Preferences: Toggle Auto-Complete", ""),
    ("tab_size_2", "Indentation: Tab Width 2", ""),
    ("tab_size_4", "Indentation: Tab Width 4", ""),
    ("tab_size_8", "Indentation: Tab Width 8", ""),
    ("toggle_spaces", "Indentation: Toggle Indent Using Spaces", ""),
    ("line_endings_lf", "Line Endings: Unix (LF)", ""),
    ("line_endings_crlf", "Line Endings: Windows (CRLF)", ""),
    ("encoding_utf8", "File Encoding: UTF-8", ""),
    ("encoding_utf8_bom", "File Encoding: UTF-8 with BOM", ""),
    ("encoding_utf16le", "File Encoding: UTF-16 LE", ""),
    ("encoding_utf16be", "File Encoding: UTF-16 BE", ""),
    ("encoding_western", "File Encoding: Western (ANSI)", ""),
    ("toggle_auto_close", "Preferences: Toggle Auto-Close Brackets", ""),
    ("toggle_hot_exit", "Preferences: Toggle Remember Unsaved Work on Exit", ""),
    ("toggle_save_on_focus_lost", "Preferences: Toggle Save When Switching Away", ""),
    ("toggle_trim_on_save", "Preferences: Toggle Trim Whitespace on Save", ""),
    ("open_settings", "Preferences: Open Settings File", ""),
    ("show_welcome", "Help: Welcome & Shortcuts", ""),
    ("check_for_updates", "Help: Check for Updates…", ""),
    ("toggle_update_check", "Preferences: Toggle Update Check at Startup", ""),
    ("about", "Help: About Linewright", ""),
];

pub(crate) fn shortcut_label(id: &str) -> &'static str {
    COMMANDS.iter().find(|c| c.0 == id).map(|c| c.2).unwrap_or("")
}

impl LinewrightApp {
    pub(crate) fn run(&mut self, ctx: &egui::Context, id: &str) {
        if self.policy.blocks(id) {
            return self.set_status("Turned off by your organisation");
        }
        self.record_command(id);
        if let Some(name) = id.strip_prefix("syntax:") {
            let name = name.to_string();
            self.doc().set_syntax(&name);
            return;
        }
        if let Some(i) = id.strip_prefix("pkgcmd:").and_then(|i| i.parse::<usize>().ok()) {
            if let Some(c) = self.packages.commands.get(i).cloned() {
                self.package_command(ctx, &c);
            }
            return;
        }
        if let Some(p) = id.strip_prefix("open_recent:") {
            let p = PathBuf::from(p);
            if p.is_dir() {
                self.open_folder(p);
            } else {
                self.open_path(&p);
            }
            return;
        }
        let mut scroll = false;
        match id {
            "new_file" => {
                let d = self.new_doc();
                self.tabs.push(d);
                self.active = self.tabs.len() - 1;
            }
            "open_file" => {
                let mut dlg = rfd::FileDialog::new();
                if let Some(f) = &self.folder {
                    dlg = dlg.set_directory(f);
                }
                if let Some(files) = dlg.pick_files() {
                    for f in files {
                        self.open_path(&f);
                    }
                }
            }
            "open_folder" => {
                if let Some(f) = rfd::FileDialog::new().pick_folder() {
                    self.open_folder(f);
                }
            }
            "save" => {
                let i = self.active;
                self.save_tab(i, false);
            }
            "save_as" => {
                let i = self.active;
                self.save_tab(i, true);
            }
            "save_all" => {
                for i in 0..self.tabs.len() {
                    if self.tabs[i].is_dirty() && self.tabs[i].path.is_some() {
                        self.save_tab(i, false);
                    }
                }
            }
            "revert" => {
                if let Err(e) = self.doc().reload() {
                    self.set_status(format!("Couldn't reload: {e}"));
                }
                scroll = true;
            }
            "close_tab" => {
                let i = self.active;
                self.close_tab(i, false);
            }
            "close_all" => {
                for i in (0..self.tabs.len()).rev() {
                    if !self.tabs[i].is_dirty() {
                        self.close_tab(i, true);
                    }
                }
                if self.tabs.iter().any(|d| d.is_dirty()) {
                    self.set_status("Tabs with unsaved changes were kept open");
                }
            }
            "reopen_closed" => {
                if let Some(p) = self.closed.pop() {
                    self.open_path(&p);
                }
            }
            "quit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            "goto_definition" => self.goto_definition(),
            "jump_back" => self.jump_back(),
            "next_change" => self.goto_change(false),
            "prev_change" => self.goto_change(true),
            "revert_change" => {
                if self.doc().revert_change() {
                    scroll = true;
                } else {
                    self.set_status("No unsaved change on this line");
                }
            }
            "macro_record" => self.toggle_macro_recording(),
            "macro_play" => self.play_macro(ctx),
            "undo" => scroll = self.doc().undo(),
            "redo" => scroll = self.doc().redo(),
            "cut" => {
                let whole = self.settings.copy_with_empty_selection;
                if let Some(t) = editor::cut_text(self.doc(), whole) {
                    ctx.copy_text(t);
                }
                scroll = true;
            }
            "copy" => {
                let whole = self.settings.copy_with_empty_selection;
                if let Some(t) = editor::copy_text(self.doc(), whole) {
                    ctx.copy_text(t);
                }
            }
            "paste" => {
                // a menu click carries no clipboard text; read it ourselves
                if let Some(t) = read_clipboard() {
                    editor::paste_text(self.doc(), &t);
                    scroll = true;
                }
            }
            "toggle_comment" => {
                let marks = self.comment_marks();
                editor::toggle_comment(self.doc(), &marks);
                scroll = true;
            }
            "duplicate_line" => {
                editor::duplicate_line(self.doc());
                scroll = true;
            }
            "delete_line" => {
                editor::delete_line(self.doc());
                scroll = true;
            }
            "move_line_up" => {
                self.doc().move_lines(-1);
                scroll = true;
            }
            "move_line_down" => {
                self.doc().move_lines(1);
                scroll = true;
            }
            "join_lines" => {
                editor::join_lines(self.doc());
                scroll = true;
            }
            "indent" => editor::indent(self.doc()),
            "outdent" => editor::outdent(self.doc()),
            "insert_line_after" => {
                editor::insert_line_around(self.doc(), true);
                scroll = true;
            }
            "insert_line_before" => {
                editor::insert_line_around(self.doc(), false);
                scroll = true;
            }
            "sort_lines" => self.doc().rewrite_lines("sort", |mut v| {
                v.sort_by_key(|a| a.to_lowercase());
                v
            }),
            "sort_lines_case" => self.doc().rewrite_lines("sort", |mut v| {
                v.sort();
                v
            }),
            "reverse_lines" => self.doc().rewrite_lines("reverse", |mut v| {
                v.reverse();
                v
            }),
            "unique_lines" => self.doc().rewrite_lines("unique", |v| {
                let mut seen = HashSet::new();
                v.into_iter().filter(|l| seen.insert(l.clone())).collect()
            }),
            "upper_case" => editor::change_case(self.doc(), |s| s.to_uppercase()),
            "lower_case" => editor::change_case(self.doc(), |s| s.to_lowercase()),
            "title_case" => editor::change_case(self.doc(), editor::title_case),
            "trim_trailing" => editor::trim_trailing(self.doc()),
            "indent_spaces" => editor::convert_indentation(self.doc(), true),
            "indent_tabs" => editor::convert_indentation(self.doc(), false),
            "select_all" => {
                let d = self.doc();
                let end = d.doc_end();
                d.set_sels(vec![Sel::new(Pos::default(), end)]);
            }
            "select_line" => {
                self.doc().select_line();
                scroll = true;
            }
            "expand_word" => {
                self.doc().add_next_occurrence();
                scroll = true;
            }
            "select_all_occurrences" => self.doc().select_all_occurrences(),
            "split_lines" => self.doc().split_into_lines(),
            "caret_above" => {
                self.doc().add_caret_vertical(-1);
                scroll = true;
            }
            "caret_below" => {
                self.doc().add_caret_vertical(1);
                scroll = true;
            }
            "single_caret" => {
                let d = self.doc();
                let c = d.primary().caret;
                d.set_sels(vec![Sel::at(c)]);
            }
            "select_brackets" => editor::select_inside_brackets(self.doc()),
            "jump_bracket" => {
                editor::jump_to_bracket(self.doc());
                scroll = true;
            }
            "fold" => {
                if !self.doc().fold_here() {
                    self.set_status("Nothing to fold here");
                }
                scroll = true;
            }
            "unfold" => self.doc().unfold_here(),
            "fold_all" => {
                self.doc().fold_all();
                scroll = true;
            }
            "unfold_all" => {
                self.doc().folds.clear();
                scroll = true;
            }
            "next_unmatched" => {
                if self.doc().next_unmatched() {
                    let d = &mut self.tabs[self.active];
                    editor::center_on_caret(d, &self.editor, &self.settings);
                } else {
                    self.set_status("Every bracket has a partner");
                }
            }
            "toggle_block_comment" => {
                let marks = self.comment_marks();
                editor::toggle_block_comment(self.doc(), &marks);
            }
            "delete_to_bol" => {
                editor::delete_by(self.doc(), |_, p| Pos::new(p.line, 0));
                scroll = true;
            }
            "delete_to_eol" => {
                editor::delete_by(self.doc(), |d, p| Pos::new(p.line, d.line_len(p.line)));
                scroll = true;
            }
            "skip_occurrence" => {
                // drop the newest selection and move on to the next match
                let d = self.doc();
                if !d.primary().is_empty() {
                    let skipped = d.primary();
                    d.add_next_occurrence();
                    let sels: Vec<Sel> = d.sels.iter().copied().filter(|s| s.start() != skipped.start()).collect();
                    if !sels.is_empty() {
                        d.set_sels(sels);
                    }
                }
                scroll = true;
            }
            "use_selection_for_find" => {
                let d = self.doc();
                let p = d.primary();
                let text = if p.is_empty() {
                    let (a, b) = d.word_at(p.caret.line, p.caret.col);
                    d.lines[p.caret.line][a..b].iter().collect::<String>()
                } else {
                    d.sel_text(&p)
                };
                if !text.is_empty() && !text.contains('\n') {
                    self.find.query.term = text.clone();
                    self.find.last_term = text.clone();
                    self.set_status(format!("Find: {text}"));
                }
            }
            "replace_next" => self.replace_one(),
            "find" | "replace" => {
                self.find.open = true;
                self.find.in_files = false;
                self.find.replace_mode = id == "replace";
                self.find.focus = true;
                let d = self.doc();
                let p = d.primary();
                let selected = if !p.is_empty() && p.start().line == p.end().line { Some(d.sel_text(&p)) } else { None };
                let origin = p.start();
                if let Some(t) = selected {
                    self.find.query.term = t;
                    self.find.last_term = self.find.query.term.clone();
                }
                self.find.origin = origin;
            }
            "find_in_files" => {
                self.find.open = true;
                self.find.in_files = true;
                self.find.replace_mode = false;
                self.find.focus = true;
            }
            "find_next" => self.find_step(false),
            "find_prev" => self.find_step(true),
            "find_under" => {
                let d = self.doc();
                let p = d.primary();
                let (a, b) = d.word_at(p.caret.line, p.caret.col);
                let word: String = d.lines[p.caret.line][a..b].iter().collect();
                if !word.trim().is_empty() {
                    d.set_sels(vec![Sel::at(Pos::new(p.caret.line, b))]);
                    self.find.query.term = word;
                    self.find.query.regex = false;
                    self.find.last_term = self.find.query.term.clone();
                    self.find_step(false);
                }
            }
            "find_all" => {
                if let Some(rx) = self.find.query.compiled() {
                    let d = self.doc();
                    let mut sels = Vec::new();
                    for l in 0..d.line_count() {
                        for (s, n) in editor::line_matches(&rx, &d.lines[l]) {
                            sels.push(Sel::new(Pos::new(l, s), Pos::new(l, s + n)));
                        }
                    }
                    let n = sels.len();
                    if n > 0 {
                        d.set_sels(sels);
                        if self.settings.close_find_after_find_all {
                            self.find.open = false;
                        }
                    }
                    self.set_status(format!("{n} matches selected"));
                }
            }
            "goto_anything" => self.open_overlay(OverlayKind::Files, ""),
            "goto_symbol" => self.open_overlay(OverlayKind::Symbols, ""),
            "goto_line" => self.open_overlay(OverlayKind::Line, ""),
            "command_palette" => self.open_overlay(OverlayKind::Commands, ""),
            "next_tab" => {
                if !self.tabs.is_empty() {
                    self.active = (self.active + 1) % self.tabs.len();
                }
            }
            "prev_tab" => {
                if !self.tabs.is_empty() {
                    self.active = (self.active + self.tabs.len() - 1) % self.tabs.len();
                }
            }
            "toggle_bookmark" => {
                let d = self.doc();
                let lines: Vec<usize> = d.sels.iter().map(|s| s.caret.line).collect();
                for l in lines {
                    if !d.bookmarks.remove(&l) {
                        d.bookmarks.insert(l);
                    }
                }
            }
            "next_bookmark" | "prev_bookmark" => {
                let d = &mut self.tabs[self.active];
                let cur = d.primary().caret.line;
                let marks: Vec<usize> = d.bookmarks.iter().copied().collect();
                let target = if id == "next_bookmark" { marks.iter().find(|&&l| l > cur).or(marks.first()) } else { marks.iter().rev().find(|&&l| l < cur).or(marks.last()) };
                if let Some(&l) = target {
                    d.set_sels(vec![Sel::at(Pos::new(l, 0))]);
                    editor::center_on_caret(d, &self.editor, &self.settings);
                }
            }
            "clear_bookmarks" => self.doc().bookmarks.clear(),
            "toggle_sidebar" => self.settings.show_sidebar = !self.settings.show_sidebar,
            "toggle_minimap" => self.settings.show_minimap = !self.settings.show_minimap,
            "toggle_line_numbers" => self.settings.show_line_numbers = !self.settings.show_line_numbers,
            "toggle_indent_guides" => self.settings.draw_indent_guides = !self.settings.draw_indent_guides,
            "toggle_current_line" => self.settings.highlight_line = !self.settings.highlight_line,
            "format_document" => self.format_document(),
            "toggle_split" => self.toggle_split(),
            "compare_saved" => self.compare_saved(),
            "compare_file" => self.compare_with_file(),
            "toggle_word_wrap" => {
                self.settings.word_wrap = !self.settings.word_wrap;
                self.set_status(if self.settings.word_wrap { "Word wrap on" } else { "Word wrap off" });
            }
            "toggle_white_space" => self.settings.draw_white_space = !self.settings.draw_white_space,
            "toggle_ruler" => self.settings.ruler_column = if self.settings.ruler_column == 0 { 80 } else { 0 },
            "toggle_theme" => {
                self.theme = if self.theme.dark { Theme::paper() } else { Theme::ember() };
                self.settings.theme = self.theme.name.to_string();
                self.apply_visuals(ctx);
            }
            "zoom_in" => self.settings.font_size = (self.settings.font_size + 1.0).min(36.0),
            "zoom_out" => self.settings.font_size = (self.settings.font_size - 1.0).max(5.0),
            "zoom_reset" => self.settings.font_size = self.settings.default_font_size,
            "fullscreen" => {
                self.fullscreen = !self.fullscreen;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
            }
            "distraction_free" => {
                self.distraction_free = !self.distraction_free;
                self.fullscreen = self.distraction_free;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
            }
            "toggle_output" => self.output.visible = !self.output.visible,
            "build" => self.run_build(ctx, None),
            "build_with" => self.open_overlay(OverlayKind::Builds, ""),
            "cancel_build" => {
                if let Ok(mut c) = self.output.child.lock() {
                    if let Some(ch) = c.as_mut() {
                        let _ = ch.kill();
                    }
                }
            }
            "tab_size_2" | "tab_size_4" | "tab_size_8" => {
                let n: usize = id[9..].parse().unwrap_or(4);
                self.doc().tab_size = n;
                self.settings.tab_size = n;
            }
            "toggle_spaces" => {
                let d = self.doc();
                d.use_spaces = !d.use_spaces;
            }
            "line_endings_lf" | "line_endings_crlf" => {
                let crlf = id.ends_with("crlf");
                let d = self.doc();
                if d.crlf != crlf {
                    d.crlf = crlf;
                    d.saved_version = 0;
                }
            }
            "encoding_utf8" => self.set_encoding(Encoding::Utf8),
            "encoding_utf8_bom" => self.set_encoding(Encoding::Utf8Bom),
            "encoding_utf16le" => self.set_encoding(Encoding::Utf16Le),
            "encoding_utf16be" => self.set_encoding(Encoding::Utf16Be),
            "encoding_western" => self.set_encoding(Encoding::Western),
            "toggle_auto_close" => self.settings.auto_match_enabled = !self.settings.auto_match_enabled,
            "toggle_hot_exit" => {
                self.settings.hot_exit = !self.settings.hot_exit;
                let msg = if self.settings.hot_exit { "Unsaved work will be remembered on exit" } else { "You'll be asked to save unsaved work before exit" };
                self.set_status(msg);
            }
            "toggle_save_on_focus_lost" => self.settings.save_on_focus_lost = !self.settings.save_on_focus_lost,
            "toggle_trim_on_save" => self.settings.trim_trailing_white_space_on_save = !self.settings.trim_trailing_white_space_on_save,
            "open_settings" => {
                if let Err(e) = self.settings.save() {
                    self.set_status(format!("Couldn't write settings: {e}"));
                }
                let p = settings_path();
                self.open_path(&p);
                self.set_status("Edit and save this file to change settings");
            }
            "show_welcome" => {
                self.tabs.push(welcome_doc());
                self.active = self.tabs.len() - 1;
            }
            "about" => self.about_open = true,
            "check_for_updates" => self.check_for_updates(ctx, true),
            "toggle_update_check" => {
                self.settings.check_for_updates = !self.settings.check_for_updates;
                let state = if self.settings.check_for_updates { "on" } else { "off" };
                self.set_status(format!("Update check at startup is {state}"));
            }
            other => self.run_extra(ctx, other),
        }
        if scroll {
            let d = &mut self.tabs[self.active];
            editor::ensure_caret_visible(d, &self.editor, &self.settings);
        }
        self.editor.last_activity = ctx.input(|i| i.time);
    }

    fn format_document(&mut self) {
        let d = self.doc();
        let text = d.text().replace("\r\n", "\n");
        let unit = d.indent_unit();
        let formatted = match d.language().name {
            "JSON" => crate::pretty::json(&text, &unit),
            _ if d.language().mode == crate::syntax::Mode::Markup => crate::pretty::xml(&text, &unit),
            _ => Err("Only JSON and XML files can be formatted".into()),
        };
        match formatted {
            Ok(mut out) => {
                if text.ends_with('\n') {
                    out.push('\n');
                }
                if out != text {
                    d.push_undo("format", true);
                    let end = d.doc_end();
                    d.replace(Pos::default(), end, &out);
                    d.set_sels(vec![Sel::at(Pos::default())]);
                }
                self.set_status("Formatted");
            }
            Err(e) => self.set_status(e),
        }
    }

    /// Takes effect when the file is next saved.
    fn set_encoding(&mut self, encoding: Encoding) {
        let d = self.doc();
        if d.encoding != encoding {
            d.encoding = encoding;
            d.saved_version = 0;
            self.set_status(format!("Will save as {}", encoding.label()));
        }
    }

    pub(crate) fn find_step(&mut self, backwards: bool) {
        let Some(rx) = self.find.query.compiled() else {
            if self.find.query.term.is_empty() {
                self.find.open = true;
                self.find.focus = true;
            } else {
                self.set_status("That pattern isn't valid");
            }
            return;
        };
        let d = &mut self.tabs[self.active];
        let p = d.primary();
        let from = if backwards { p.start() } else { p.end() };
        if let Some((a, b)) = find_regex(d, &rx, from, backwards) {
            d.set_sels(vec![Sel::new(a, b)]);
            editor::center_on_caret(d, &self.editor, &self.settings);
        } else {
            let term = self.find.query.term.clone();
            self.set_status(format!("Not found: {term}"));
        }
    }

    pub(crate) fn replace_one(&mut self) {
        let Some(rx) = self.find.query.compiled() else { return };
        let rep = self.find.replacement.clone();
        let regex_mode = self.find.query.regex;
        let d = &mut self.tabs[self.active];
        let p = d.primary();
        let sel = d.sel_text(&p);
        let whole = rx.find(&sel).is_some_and(|m| m.start() == 0 && m.end() == sel.len());
        if !p.is_empty() && whole {
            let new = if regex_mode { rx.replace(&sel, rep.as_str()).into_owned() } else { rep };
            d.edit_each("replace", |_, s| Some(Edit::new(s.start(), s.end(), new.clone())));
        }
        self.find_step(false);
    }

    pub(crate) fn replace_all(&mut self) {
        let Some(rx) = self.find.query.compiled() else { return };
        let rep = self.find.replacement.clone();
        let regex_mode = self.find.query.regex;
        let d = &mut self.tabs[self.active];
        d.push_undo("replace_all", true);
        let mut count = 0;
        for l in 0..d.line_count() {
            let s = d.line_string(l);
            let n = rx.find_iter(&s).filter(|m| m.start() != m.end()).count();
            if n == 0 {
                continue;
            }
            count += n;
            let new = if regex_mode { rx.replace_all(&s, rep.as_str()).into_owned() } else { rx.replace_all(&s, regex::NoExpand(&rep)).into_owned() };
            let len = d.line_len(l);
            d.replace(Pos::new(l, 0), Pos::new(l, len), &new.replace('\n', " "));
        }
        d.normalize();
        self.set_status(format!("Replaced {count} occurrences"));
    }

    pub(crate) fn find_in_folder(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.find.query.compiled() else { return };
        let Some(folder) = self.folder.clone() else {
            self.set_status("Open a folder first (File > Open Folder)");
            return;
        };
        if self.file_index.is_empty() {
            self.file_index = index_folder(&folder, &self.settings);
        }
        let files = self.file_index.clone();
        let max_size = self.settings.find_in_files_max_file_size;
        let lines = self.output.lines.clone();
        self.output.visible = true;
        self.output.scroll_to_end = false;
        self.output.title = format!("Find in folder: {}", self.find.query.term);
        if let Ok(mut l) = lines.lock() {
            l.clear();
        }
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let (mut hits, mut files_hit) = (0, 0);
            for f in files {
                let Ok(meta) = std::fs::metadata(&f) else { continue };
                if meta.len() > max_size {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&f) else { continue };
                let mut first = true;
                for (i, line) in text.lines().enumerate() {
                    if !rx.is_match(line) {
                        continue;
                    }
                    if first {
                        push_line(&lines, OutLine { text: f.display().to_string(), target: Some((f.clone(), 0)), error: false });
                        first = false;
                        files_hit += 1;
                    }
                    let shown: String = line.trim().chars().take(200).collect();
                    push_line(&lines, OutLine { text: format!("  {:>5}: {}", i + 1, shown), target: Some((f.clone(), i + 1)), error: false });
                    hits += 1;
                    if hits >= 5000 {
                        break;
                    }
                }
                if hits >= 5000 {
                    push_line(&lines, OutLine { text: "Stopped after 5000 matches".into(), target: None, error: true });
                    break;
                }
            }
            push_line(&lines, OutLine { text: format!("{hits} matches in {files_hit} files"), target: None, error: false });
            ctx.request_repaint();
        });
    }

    // ------------------------------------------------------------ overlay

    pub(crate) fn open_overlay(&mut self, kind: OverlayKind, query: &str) {
        let active = self.active;
        let (sels, scroll) = {
            let d = self.doc();
            (d.sels.clone(), d.scroll_y)
        };
        if kind == OverlayKind::Files && self.file_index.is_empty() {
            if let Some(f) = self.folder.clone() {
                self.file_index = index_folder(&f, &self.settings);
            }
        }
        self.overlay = Some(Overlay { kind, query: query.into(), selected: 0, focus: true, origin_sels: sels, origin_scroll: scroll, origin_tab: active });
    }

    /// Rows for the overlay: (label, detail, action).
    pub(crate) fn overlay_items(&self) -> Vec<(String, String, String)> {
        let Some(ov) = &self.overlay else { return Vec::new() };
        let q = ov.query.clone();
        let mut items: Vec<(i32, String, String, String)> = Vec::new();
        let mut keep_order = q.trim().is_empty();
        match ov.kind {
            OverlayKind::Commands => {
                for (id, label, keys) in COMMANDS {
                    if let Some(s) = fuzzy::score(&q, label) {
                        items.push((s, label.to_string(), keys.to_string(), id.to_string()));
                    }
                }
                for name in crate::highlight::registry().names() {
                    let label = format!("Set Syntax: {name}");
                    if let Some(s) = fuzzy::score(&q, &label) {
                        items.push((s - 5, label, String::new(), format!("syntax:{name}")));
                    }
                }
                for (i, c) in self.packages.commands.iter().enumerate() {
                    let label = format!("{}: {}", c.package, c.caption);
                    if let Some(s) = fuzzy::score(&q, &label) {
                        items.push((s - 3, label, String::new(), format!("pkgcmd:{i}")));
                    }
                }
                if q.starts_with("Set Syntax") {
                    keep_order = false;
                }
            }
            OverlayKind::Files => {
                let (file_q, suffix) = split_goto_query(&q);
                keep_order = file_q.trim().is_empty();
                let base = self.folder.clone();
                let mut seen = HashSet::new();
                for (i, d) in self.tabs.iter().enumerate() {
                    let label = d.title();
                    let detail = d.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "open tab".into());
                    if let Some(s) = fuzzy::score(file_q, &label) {
                        items.push((s + 15, label, detail, format!("tab:{i}{suffix}")));
                    }
                    if let Some(p) = &d.path {
                        seen.insert(p.clone());
                    }
                }
                for p in &self.file_index {
                    if seen.contains(p) {
                        continue;
                    }
                    let rel = base.as_ref().and_then(|b| p.strip_prefix(b).ok()).map(|r| r.display().to_string()).unwrap_or_else(|| p.display().to_string());
                    if let Some(s) = fuzzy::score(file_q, &rel) {
                        let name = p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                        items.push((s, name, rel, format!("file:{}{suffix}", p.display())));
                    }
                }
                for p in &self.settings.recent_files {
                    if seen.contains(p) || self.file_index.contains(p) || !p.is_file() {
                        continue;
                    }
                    let label = p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                    if let Some(s) = fuzzy::score(file_q, &label) {
                        items.push((s - 2, label, format!("recent: {}", p.display()), format!("file:{}{suffix}", p.display())));
                    }
                }
            }
            OverlayKind::Symbols => {
                let d = &self.tabs[self.active];
                for (line, name) in d.language().symbols(&d.lines) {
                    if let Some(s) = fuzzy::score(&q, &name) {
                        items.push((s, name, format!("line {}", line + 1), format!("line:{}", line + 1)));
                    }
                }
            }
            OverlayKind::Line => {
                let n = self.tabs[self.active].line_count();
                let label = match q.trim().parse::<usize>() {
                    Ok(v) => format!("Go to line {v}"),
                    Err(_) => format!("Type a line number between 1 and {n}"),
                };
                return vec![(label, String::new(), format!("line:{}", q.trim()))];
            }
            OverlayKind::Builds => {
                for b in self.builds_for_active() {
                    if let Some(s) = fuzzy::score(&q, &b.name) {
                        items.push((s, b.name.clone(), format!("from {}", b.package), format!("build:{}", b.name)));
                    }
                }
                let lang = self.tabs[self.active].language();
                if let Some(cmd) = lang.build {
                    let label = format!("{} (run with {})", lang.name, cmd.split_whitespace().next().unwrap_or(cmd));
                    if let Some(s) = fuzzy::score(&q, &label) {
                        items.push((s, label, "built in".into(), "build:".into()));
                    }
                }
            }
            OverlayKind::Definitions => {
                for (i, def) in self.definitions.iter().enumerate() {
                    let place = match &def.path {
                        Some(p) => p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
                        None => crate::buffer::UNTITLED.into(),
                    };
                    let label = format!("{} — {place}", def.name);
                    if let Some(s) = fuzzy::score(&q, &label) {
                        items.push((s, label, format!("line {}", def.line + 1), format!("def:{i}")));
                    }
                }
            }
            OverlayKind::Snippets => {
                let scope = self.tabs[self.active].scope();
                for (i, sn) in self.packages.snippets.iter().enumerate() {
                    if !crate::highlight::selector_matches(&sn.scope, &scope) {
                        continue;
                    }
                    let label = if sn.description.is_empty() { sn.trigger.clone() } else { format!("{} — {}", sn.trigger, sn.description) };
                    if let Some(s) = fuzzy::score(&q, &label) {
                        items.push((s, label, sn.package.clone(), format!("snippet:{i}")));
                    }
                }
            }
        }
        if !keep_order {
            items.sort_by(|a, b| b.0.cmp(&a.0));
        }
        items.truncate(300);
        items.into_iter().map(|x| (x.1, x.2, x.3)).collect()
    }

    pub(crate) fn accept_overlay(&mut self, ctx: &egui::Context, action: &str) {
        let kind = self.overlay.as_ref().map(|o| o.kind);
        self.overlay = None;
        let (target, suffix) = match action.find('#') {
            Some(i) => (&action[..i], &action[i + 1..]),
            None => (action, ""),
        };
        if let Some(i) = target.strip_prefix("tab:") {
            if let Ok(i) = i.parse::<usize>() {
                self.active = i.min(self.tabs.len().saturating_sub(1));
            }
        } else if let Some(p) = target.strip_prefix("file:") {
            self.open_path(Path::new(p));
        } else if let Some(i) = target.strip_prefix("def:").and_then(|i| i.parse::<usize>().ok()) {
            self.open_definition(i);
            return;
        } else if let Some(l) = target.strip_prefix("line:") {
            if let Ok(n) = l.trim().parse::<usize>() {
                self.goto_line(n);
            }
            return;
        } else if let Some(name) = target.strip_prefix("build:") {
            let choice = name.to_string();
            self.run_build(ctx, Some(choice));
            return;
        } else if let Some(i) = target.strip_prefix("snippet:").and_then(|i| i.parse::<usize>().ok()) {
            if let Some(sn) = self.packages.snippets.get(i).cloned() {
                self.insert_snippet(&sn.contents, None);
            }
            return;
        } else if kind == Some(OverlayKind::Commands) {
            let id = action.to_string();
            self.run(ctx, &id);
            return;
        }
        // "name:12" jumps to a line, "name@symbol" to a symbol
        if let Some(n) = suffix.strip_prefix(':') {
            if let Ok(n) = n.parse::<usize>() {
                self.goto_line(n);
            }
        } else if let Some(sym) = suffix.strip_prefix('@') {
            let d = &self.tabs[self.active];
            let best = d.language().symbols(&d.lines).into_iter().filter_map(|(l, name)| fuzzy::score(sym, &name).map(|s| (s, l))).max();
            if let Some((_, l)) = best {
                self.goto_line(l + 1);
            }
        }
    }

    // ------------------------------------------------------------ keyboard

    fn shortcut(&mut self, key: Key, m: Modifiers, editor_focus: bool) -> Option<&'static str> {
        let (c, s, a) = (m.command, m.shift, m.alt);
        // Ctrl+K chords, as in the original's Windows key map
        if self.chord {
            self.chord = false;
            return match key {
                Key::B => Some("toggle_sidebar"),
                Key::U => Some("upper_case"),
                Key::L => Some("lower_case"),
                Key::G => Some("clear_bookmarks"),
                Key::K => Some("delete_to_eol"),
                Key::Backspace => Some("delete_to_bol"),
                Key::D => Some("skip_occurrence"),
                Key::Num1 => Some("fold_all"),
                Key::J => Some("unfold_all"),
                _ => None,
            };
        }
        let global = match (key, c, s, a) {
            (Key::N, true, false, false) => Some("new_file"),
            (Key::O, true, false, false) => Some("open_file"),
            (Key::S, true, false, false) => Some("save"),
            (Key::S, true, true, false) => Some("save_as"),
            (Key::W, true, false, false) | (Key::F4, true, false, false) => Some("close_tab"),
            (Key::E, true, false, false) => Some("use_selection_for_find"),
            (Key::H, true, true, false) => Some("replace_next"),
            (Key::F7, false, false, false) => Some("build"),
            (Key::B, true, true, false) => Some("build_with"),
            (Key::W, true, true, false) => Some("close_all"),
            (Key::T, true, true, false) => Some("reopen_closed"),
            (Key::P, true, false, false) => Some("goto_anything"),
            (Key::P, true, true, false) => Some("command_palette"),
            (Key::R, true, false, false) => Some("goto_symbol"),
            (Key::G, true, false, false) => Some("goto_line"),
            (Key::F, true, false, false) => Some("find"),
            (Key::H, true, false, false) => Some("replace"),
            (Key::F, true, true, false) => Some("find_in_files"),
            (Key::F3, false, false, false) => Some("find_next"),
            (Key::F3, false, true, false) => Some("find_prev"),
            (Key::F3, true, false, false) => Some("find_under"),
            (Key::Tab, true, false, false) | (Key::PageDown, true, false, false) => Some("next_tab"),
            (Key::Tab, true, true, false) | (Key::PageUp, true, false, false) => Some("prev_tab"),
            (Key::Equals, true, _, false) | (Key::Plus, true, _, false) => Some("zoom_in"),
            (Key::Minus, true, false, false) => Some("zoom_out"),
            (Key::F11, false, false, false) => Some("fullscreen"),
            (Key::F12, false, false, false) => Some("goto_definition"),
            (Key::Q, true, false, false) => Some("macro_record"),
            (Key::Q, true, true, false) => Some("macro_play"),
            (Key::F11, false, true, false) => Some("distraction_free"),
            (Key::Backtick, true, false, false) => Some("toggle_output"),
            (Key::B, true, false, false) => Some("build"),
            (Key::B, true, false, true) => Some("cancel_build"),
            (Key::K, true, false, false) => {
                self.chord = true;
                None
            }
            _ => None,
        };
        if global.is_some() || !editor_focus {
            return global;
        }
        match (key, c, s, a) {
            (Key::A, true, false, false) => Some("select_all"),
            (Key::Minus, false, false, true) => Some("jump_back"),
            (Key::Period, false, false, true) => Some("next_change"),
            (Key::Comma, false, false, true) => Some("prev_change"),
            (Key::Z, true, false, false) => Some("undo"),
            (Key::Y, true, false, false) | (Key::Z, true, true, false) => Some("redo"),
            (Key::D, true, false, false) => Some("expand_word"),
            (Key::F3, false, false, true) => Some("select_all_occurrences"),
            (Key::L, true, false, false) => Some("select_line"),
            (Key::L, true, true, false) => Some("split_lines"),
            (Key::Slash, true, false, false) => Some("toggle_comment"),
            (Key::Slash, true, true, false) | (Key::Questionmark, true, _, false) => Some("toggle_block_comment"),
            (Key::D, true, true, false) => Some("duplicate_line"),
            (Key::K, true, true, false) => Some("delete_line"),
            (Key::J, true, true, false) => Some("join_lines"),
            (Key::Backspace, true, true, false) => Some("delete_to_bol"),
            (Key::Delete, true, true, false) => Some("delete_to_eol"),
            (Key::F9, false, false, false) => Some("sort_lines"),
            (Key::F9, true, false, false) => Some("sort_lines_case"),
            (Key::OpenBracket | Key::OpenCurlyBracket, true, true, false) => Some("fold"),
            (Key::CloseBracket | Key::CloseCurlyBracket, true, true, false) => Some("unfold"),
            (Key::Z, false, false, true) => Some("toggle_word_wrap"),
            (Key::I, true, true, false) => Some("format_document"),
            (Key::Backslash, true, false, false) => Some("toggle_split"),
            (Key::M, true, false, false) => Some("jump_bracket"),
            (Key::M, true, true, false) => Some("select_brackets"),
            (Key::F2, false, false, false) => Some("next_bookmark"),
            (Key::F2, false, true, false) => Some("prev_bookmark"),
            (Key::F2, true, false, false) => Some("toggle_bookmark"),
            (Key::F2, true, true, false) => Some("clear_bookmarks"),
            _ => None,
        }
    }

    pub(crate) fn process_input(&mut self, ctx: &egui::Context, editor_focus: bool) {
        let events = ctx.input(|i| i.events.clone());
        let now = ctx.input(|i| i.time);
        for ev in events {
            match ev {
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    if self.confirm.is_some() {
                        continue;
                    }
                    // the completion list and snippet fields get first say over their keys
                    if editor_focus && self.completion_key(key, modifiers) {
                        continue;
                    }
                    if let Some(cmd) = self.shortcut(key, modifiers, editor_focus) {
                        self.run(ctx, cmd);
                        continue;
                    }
                    if !editor_focus || self.chord {
                        continue;
                    }
                    if key == Key::Tab && modifiers.is_none() && self.tab_key() {
                        continue;
                    }
                    if key == Key::Escape {
                        self.tabs[self.active].snippet_fields.clear();
                    }
                    self.record(extras::Step::Key(key, modifiers));
                    let d = &mut self.tabs[self.active];
                    match editor::handle_key(d, &self.settings, &self.editor, key, modifiers) {
                        KeyResult::Ignored => {}
                        KeyResult::Moved | KeyResult::Edited => {
                            editor::ensure_caret_visible(d, &self.editor, &self.settings);
                            self.editor.last_activity = now;
                            self.refresh_completion(matches!(key, Key::Backspace));
                        }
                    }
                }
                egui::Event::Text(t) if editor_focus && self.confirm.is_none() && !self.chord => {
                    self.record(extras::Step::Text(t.clone()));
                    let d = &mut self.tabs[self.active];
                    let mut chars = t.chars();
                    match (chars.next(), chars.next()) {
                        (Some(ch), None) => editor::type_char(d, &self.settings, ch),
                        _ => editor::insert_text(d, &t),
                    }
                    editor::ensure_caret_visible(d, &self.editor, &self.settings);
                    self.editor.last_activity = now;
                    self.refresh_completion(true);
                }
                egui::Event::Copy if editor_focus => {
                    if let Some(t) = editor::copy_text(&mut self.tabs[self.active], self.settings.copy_with_empty_selection) {
                        ctx.copy_text(t);
                    }
                }
                egui::Event::Cut if editor_focus => {
                    self.record(extras::Step::Cut);
                    if let Some(t) = editor::cut_text(&mut self.tabs[self.active], self.settings.copy_with_empty_selection) {
                        ctx.copy_text(t);
                    }
                    editor::ensure_caret_visible(&mut self.tabs[self.active], &self.editor, &self.settings);
                }
                egui::Event::Paste(t) if editor_focus => {
                    self.record(extras::Step::Paste(t.clone()));
                    editor::paste_text(&mut self.tabs[self.active], &t);
                    editor::ensure_caret_visible(&mut self.tabs[self.active], &self.editor, &self.settings);
                }
                egui::Event::Zoom(z) if self.overlay.is_none() => {
                    if z > 1.0 {
                        self.settings.font_size = (self.settings.font_size + 1.0).min(36.0);
                    } else if z < 1.0 {
                        self.settings.font_size = (self.settings.font_size - 1.0).max(5.0);
                    }
                }
                _ => {}
            }
        }
    }
}

pub(super) fn shell_command(cmdline: &str) -> std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("cmd");
        c.arg("/C").raw_arg(cmdline);
        c.creation_flags(0x0800_0000); // no console window
        c
    }
    #[cfg(not(windows))]
    {
        let mut c = std::process::Command::new("sh");
        c.arg("-c").arg(cmdline);
        c
    }
}

fn read_clipboard() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok().filter(|t| !t.is_empty())
}

/// "name:12" → ("name", "#:12"), "name@sym" → ("name", "#@sym").
fn split_goto_query(q: &str) -> (&str, String) {
    match q.rfind([':', '@']) {
        Some(i) => {
            let (a, b) = q.split_at(i);
            (a, format!("#{b}"))
        }
        None => (q, String::new()),
    }
}
