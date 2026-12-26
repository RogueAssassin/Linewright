//! The panels around the editor: menus, tabs, sidebar, status bar, find bar, output,
//! the command palette / go-to overlay and the "unsaved changes" dialog.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use eframe::egui::{self, Align2, Color32, FontId, Id, Key, RichText, Sense, Vec2};

use super::commands::shortcut_label;
use super::*;

const MENU_W: f32 = 250.0;

impl LinewrightApp {
    pub(crate) fn draw_panels(&mut self, ctx: &egui::Context) {
        let t = self.theme.clone();
        if !self.distraction_free {
            egui::TopBottomPanel::top("menu").frame(egui::Frame::default().fill(t.chrome).inner_margin(egui::Margin::symmetric(6, 2))).show(ctx, |ui| self.menu_bar(ui));
            egui::TopBottomPanel::bottom("status")
                .frame(egui::Frame::default().fill(t.status_bar).inner_margin(egui::Margin::symmetric(10, 4)))
                .show_separator_line(true)
                .show(ctx, |ui| self.status_bar(ui));
        }
        if !self.distraction_free {
            egui::SidePanel::left("rail")
                .exact_width(chrome::RAIL_W)
                .resizable(false)
                .frame(egui::Frame::default().fill(t.rail))
                .show_separator_line(false)
                .show(ctx, |ui| self.rail(ui));
        }
        if self.settings.show_sidebar && !self.distraction_free {
            let resp = egui::SidePanel::left("sidebar")
                .resizable(true)
                .default_width(self.settings.sidebar_width)
                .width_range(140.0..=520.0)
                .frame(egui::Frame::default().fill(t.sidebar).inner_margin(egui::Margin::symmetric(8, 4)))
                .show_separator_line(false)
                .show(ctx, |ui| self.sidebar(ui));
            self.settings.sidebar_width = resp.response.rect.width();
        }

        if !self.distraction_free {
            egui::TopBottomPanel::top("tabs")
                .frame(egui::Frame::default().fill(t.chrome).inner_margin(egui::Margin::ZERO))
                .show_separator_line(false)
                .show(ctx, |ui| self.tab_bar(ui));
        }
        if self.output.visible {
            egui::TopBottomPanel::bottom("output")
                .resizable(true)
                .default_height(180.0)
                .frame(egui::Frame::default().fill(t.sidebar).inner_margin(egui::Margin::symmetric(8, 4)))
                .show(ctx, |ui| self.output_panel(ui));
        }
        if self.find.open {
            egui::TopBottomPanel::bottom("find").frame(egui::Frame::default().fill(t.chrome).inner_margin(egui::Margin::symmetric(8, 2))).show(ctx, |ui| self.find_bar(ui, ctx));
        }
        let find_q = if self.find.open && !self.find.in_files { self.find.query.clone() } else { FindQuery::default() };
        let mut menu_cmd = None;
        let distraction_free = self.distraction_free;
        egui::CentralPanel::default().frame(egui::Frame::default().fill(t.background).inner_margin(egui::Margin { top: 5, ..Default::default() })).show(ctx, |ui| {
            if distraction_free {
                let pad = ((ui.available_width() - 900.0) / 2.0).max(0.0);
                let r = ui.available_rect_before_wrap().shrink2(Vec2::new(pad, 0.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
                let (_, cmd) = editor::show(&mut child, &mut self.tabs[self.active], &mut self.editor, &self.settings, &t, &find_q, self.editor_id);
                menu_cmd = cmd;
            } else {
                menu_cmd = self.editor_panes(ui, &t, &find_q);
            }
        });
        if let Some(c) = menu_cmd {
            self.pending.push(c.to_string());
        }

        self.overlay_ui(ctx);
        self.completion_ui(ctx);
        self.package_manager_ui(ctx);
        self.about_ui(ctx);
        self.update_ui(ctx);
        self.confirm_ui(ctx);
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        let cmd: RefCell<Option<String>> = RefCell::new(None);
        let s = self.settings.clone();
        let policy = self.policy;
        let (split, output, dark) = (self.split.is_some(), self.output.visible, self.theme.dark);
        let pkg_cmds = self.packages.commands.clone();
        let recent: Vec<PathBuf> = self.settings.recent_folders.iter().chain(self.settings.recent_files.iter()).take(20).cloned().collect();
        egui::menu::bar(ui, |ui| {
            ui.spacing_mut().button_padding = Vec2::new(10.0, 4.0);
            let item = |ui: &mut egui::Ui, label: &str, id: &str| {
                let button = egui::Button::new(label).shortcut_text(shortcut_label(id));
                if ui.add_enabled(!policy.blocks(id), button).on_disabled_hover_text("Turned off by your organisation").clicked() {
                    *cmd.borrow_mut() = Some(id.to_string());
                    ui.close_menu();
                }
            };
            // an on/off setting with a tick box
            let check = |ui: &mut egui::Ui, label: &str, on: bool, id: &str| {
                let mut ticked = on;
                let r = ui.add_enabled(!policy.blocks(id), egui::Checkbox::new(&mut ticked, label)).on_disabled_hover_text("Turned off by your organisation");
                let keys = shortcut_label(id);
                let r = if keys.is_empty() { r } else { r.on_hover_text(keys) };
                if r.changed() {
                    *cmd.borrow_mut() = Some(id.to_string());
                    ui.close_menu();
                }
            };
            ui.menu_button("File", |ui| {
                ui.set_min_width(MENU_W);
                item(ui, "New File", "new_file");
                item(ui, "Open File…", "open_file");
                item(ui, "Open Folder…", "open_folder");
                ui.menu_button("Open Recent", |ui| {
                    if recent.is_empty() {
                        ui.label("Nothing yet");
                    }
                    for p in &recent {
                        item(ui, &p.display().to_string(), &format!("open_recent:{}", p.display()));
                    }
                });
                item(ui, "Reopen Closed Tab", "reopen_closed");
                ui.separator();
                item(ui, "Save", "save");
                item(ui, "Save As…", "save_as");
                item(ui, "Save All", "save_all");
                item(ui, "Revert to Saved", "revert");
                ui.menu_button("Encoding", |ui| {
                    item(ui, "UTF-8", "encoding_utf8");
                    item(ui, "UTF-8 with BOM", "encoding_utf8_bom");
                    item(ui, "UTF-16 LE", "encoding_utf16le");
                    item(ui, "UTF-16 BE", "encoding_utf16be");
                    item(ui, "Western (ANSI)", "encoding_western");
                });
                item(ui, "Compare with Saved", "compare_saved");
                item(ui, "Compare with File…", "compare_file");
                ui.separator();
                item(ui, "Close Tab", "close_tab");
                item(ui, "Close All Tabs", "close_all");
                item(ui, "Exit", "quit");
            });
            ui.menu_button("Edit", |ui| {
                ui.set_min_width(MENU_W);
                item(ui, "Undo", "undo");
                item(ui, "Redo", "redo");
                ui.separator();
                item(ui, "Cut", "cut");
                item(ui, "Copy", "copy");
                item(ui, "Paste", "paste");
                ui.separator();
                ui.menu_button("Selection", |ui| {
                    item(ui, "Select All", "select_all");
                    item(ui, "Expand to Line", "select_line");
                    item(ui, "Add Next Occurrence", "expand_word");
                    item(ui, "Select All Occurrences", "select_all_occurrences");
                    item(ui, "Split into Lines", "split_lines");
                    item(ui, "Add Cursor Above", "caret_above");
                    item(ui, "Add Cursor Below", "caret_below");
                    item(ui, "Expand to Brackets", "select_brackets");
                    item(ui, "Single Cursor", "single_caret");
                });
                ui.menu_button("Line", |ui| {
                    item(ui, "Indent", "indent");
                    item(ui, "Unindent", "outdent");
                    item(ui, "Duplicate Line", "duplicate_line");
                    item(ui, "Delete Line", "delete_line");
                    item(ui, "Move Line Up", "move_line_up");
                    item(ui, "Move Line Down", "move_line_down");
                    item(ui, "Join Lines", "join_lines");
                    item(ui, "Insert Line After", "insert_line_after");
                    item(ui, "Insert Line Before", "insert_line_before");
                });
                ui.menu_button("Convert Case", |ui| {
                    item(ui, "UPPER CASE", "upper_case");
                    item(ui, "lower case", "lower_case");
                    item(ui, "Title Case", "title_case");
                });
                ui.menu_button("Sort & Tidy", |ui| {
                    item(ui, "Sort Lines", "sort_lines");
                    item(ui, "Sort Lines (Case Sensitive)", "sort_lines_case");
                    item(ui, "Reverse Lines", "reverse_lines");
                    item(ui, "Remove Duplicate Lines", "unique_lines");
                    item(ui, "Trim Trailing Whitespace", "trim_trailing");
                });
                item(ui, "Toggle Comment", "toggle_comment");
                item(ui, "Format JSON or XML", "format_document");
                ui.separator();
                ui.menu_button("Indentation", |ui| {
                    item(ui, "Tab Width 2", "tab_size_2");
                    item(ui, "Tab Width 4", "tab_size_4");
                    item(ui, "Tab Width 8", "tab_size_8");
                    item(ui, "Switch Spaces / Tabs", "toggle_spaces");
                    item(ui, "Convert Indentation to Spaces", "indent_spaces");
                    item(ui, "Convert Indentation to Tabs", "indent_tabs");
                });
                ui.menu_button("Line Endings", |ui| {
                    item(ui, "Windows (CRLF)", "line_endings_crlf");
                    item(ui, "Unix (LF)", "line_endings_lf");
                });
            });
            ui.menu_button("Find", |ui| {
                ui.set_min_width(MENU_W);
                item(ui, "Find…", "find");
                item(ui, "Replace…", "replace");
                item(ui, "Find Next", "find_next");
                item(ui, "Find Previous", "find_prev");
                item(ui, "Find Word Under Cursor", "find_under");
                item(ui, "Select All Matches", "find_all");
                ui.separator();
                item(ui, "Find in Folder…", "find_in_files");
            });
            ui.menu_button("View", |ui| {
                ui.set_min_width(MENU_W);
                check(ui, "Sidebar", s.show_sidebar, "toggle_sidebar");
                check(ui, "Minimap", s.show_minimap, "toggle_minimap");
                check(ui, "Split Editor", split, "toggle_split");
                ui.separator();
                ui.menu_button("Folding", |ui| {
                    item(ui, "Fold", "fold");
                    item(ui, "Unfold", "unfold");
                    item(ui, "Fold All", "fold_all");
                    item(ui, "Unfold All", "unfold_all");
                });
                ui.menu_button("Syntax", |ui| {
                    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        for name in crate::highlight::registry().names() {
                            item(ui, &name, &format!("syntax:{name}"));
                        }
                    });
                });
                ui.separator();
                item(ui, "Full Screen", "fullscreen");
                item(ui, "Distraction Free Mode", "distraction_free");
            });
            ui.menu_button("Go", |ui| {
                ui.set_min_width(MENU_W);
                item(ui, "Go to File…", "goto_anything");
                item(ui, "Go to Symbol…", "goto_symbol");
                item(ui, "Go to Definition", "goto_definition");
                item(ui, "Jump Back", "jump_back");
                item(ui, "Next Change", "next_change");
                item(ui, "Previous Change", "prev_change");
                item(ui, "Go to Line…", "goto_line");
                item(ui, "Jump to Matching Bracket", "jump_bracket");
                item(ui, "Next Unmatched Bracket", "next_unmatched");
                ui.separator();
                item(ui, "Next Tab", "next_tab");
                item(ui, "Previous Tab", "prev_tab");
                ui.separator();
                ui.menu_button("Bookmarks", |ui| {
                    item(ui, "Toggle Bookmark", "toggle_bookmark");
                    item(ui, "Next Bookmark", "next_bookmark");
                    item(ui, "Previous Bookmark", "prev_bookmark");
                    item(ui, "Clear Bookmarks", "clear_bookmarks");
                });
            });
            ui.menu_button("Run", |ui| {
                ui.set_min_width(MENU_W);
                item(ui, "Run / Build Current File", "build");
                item(ui, "Build With…", "build_with");
                item(ui, "Stop Running", "cancel_build");
                ui.separator();
                item(ui, "Check Current File", "code_diagnostics_analyze");
                item(ui, "Clear Problem Markers", "code_diagnostics_clear");
                ui.separator();
                check(ui, "Output Panel", output, "toggle_output");
            });
            ui.menu_button("Tools", |ui| {
                ui.set_min_width(MENU_W);
                item(ui, "Command Palette…", "command_palette");
                ui.separator();
                item(ui, "Insert Snippet…", "insert_snippet");
                item(ui, "Record / Stop Macro", "macro_record");
                item(ui, "Play Macro", "macro_play");
                ui.menu_button("Packages", |ui| {
                    item(ui, "Package Manager…", "package_manager");
                    item(ui, "Install Package from File…", "install_package");
                    item(ui, "Add Package Folder…", "add_package_folder");
                    item(ui, "Open Packages Folder", "open_packages_folder");
                    item(ui, "Reload Packages", "reload_packages");
                    let mut by_pkg: Vec<(String, Vec<(usize, String)>)> = Vec::new();
                    for (i, c) in pkg_cmds.iter().enumerate() {
                        let caption = c.caption.strip_prefix("Tools › ").unwrap_or(&c.caption).to_string();
                        match by_pkg.iter_mut().find(|(p, _)| p == &c.package) {
                            Some((_, v)) => v.push((i, caption)),
                            None => by_pkg.push((c.package.clone(), vec![(i, caption)])),
                        }
                    }
                    if !by_pkg.is_empty() {
                        ui.separator();
                    }
                    for (pkg, cmds) in by_pkg {
                        ui.menu_button(pkg, |ui| {
                            for (i, caption) in cmds {
                                item(ui, &caption, &format!("pkgcmd:{i}"));
                            }
                        });
                    }
                });
            });
            ui.menu_button("Settings", |ui| {
                ui.set_min_width(MENU_W);
                ui.menu_button("Theme", |ui| {
                    if ui.radio(dark, "Dark").clicked() && !dark {
                        *cmd.borrow_mut() = Some("toggle_theme".into());
                        ui.close_menu();
                    }
                    if ui.radio(!dark, "Light").clicked() && dark {
                        *cmd.borrow_mut() = Some("toggle_theme".into());
                        ui.close_menu();
                    }
                });
                ui.menu_button("Text Size", |ui| {
                    item(ui, "Larger", "zoom_in");
                    item(ui, "Smaller", "zoom_out");
                    item(ui, "Reset", "zoom_reset");
                });
                ui.menu_button("Editor Display", |ui| {
                    check(ui, "Line Numbers", s.show_line_numbers, "toggle_line_numbers");
                    check(ui, "Indent Guides", s.draw_indent_guides, "toggle_indent_guides");
                    check(ui, "Highlight Current Line", s.highlight_line, "toggle_current_line");
                    check(ui, "Ruler at Column 80", s.ruler_column != 0, "toggle_ruler");
                    check(ui, "Spaces and Tabs", s.draw_white_space, "toggle_white_space");
                    check(ui, "Word Wrap", s.word_wrap, "toggle_word_wrap");
                });
                ui.separator();
                check(ui, "Auto-Close Brackets", s.auto_match_enabled, "toggle_auto_close");
                check(ui, "Auto-Complete", s.auto_complete, "toggle_auto_complete");
                ui.separator();
                check(ui, "Remember Unsaved Work", s.hot_exit, "toggle_hot_exit");
                check(ui, "Save When Switching Away", s.save_on_focus_lost, "toggle_save_on_focus_lost");
                check(ui, "Trim Whitespace on Save", s.trim_trailing_white_space_on_save, "toggle_trim_on_save");
                check(ui, "Check for Updates at Startup", s.check_for_updates, "toggle_update_check");
                ui.separator();
                item(ui, "Open Settings File", "open_settings");
            });
            ui.menu_button("Help", |ui| {
                ui.set_min_width(MENU_W);
                item(ui, "Welcome & Shortcuts", "show_welcome");
                item(ui, "Check for Updates…", "check_for_updates");
                item(ui, "About Linewright", "about");
            });
        });
        if let Some(c) = cmd.into_inner() {
            self.pending.push(c);
        }
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let t = self.theme.clone();
        let mut activate = None;
        let mut close = None;
        let mut new_tab = false;
        egui::ScrollArea::horizontal().id_salt("tabs").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let hover = ui.input(|i| i.pointer.hover_pos());
                for (i, d) in self.tabs.iter().enumerate() {
                    let active = i == self.active;
                    let title = d.title();
                    let label = d.label();
                    let font = FontId::proportional(13.0);
                    let text_w = ui.fonts(|f| f.layout_no_wrap(label.clone(), font.clone(), Color32::WHITE).size().x);
                    let size = Vec2::new((text_w + 76.0).max(130.0), chrome::TAB_H);
                    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                    let p = ui.painter();
                    let fill = if active {
                        t.tab_active
                    } else if resp.hovered() {
                        t.line_highlight
                    } else {
                        t.tab_inactive
                    };
                    p.rect_filled(rect, 0.0, fill);
                    if active {
                        p.rect_filled(egui::Rect::from_min_max(egui::Pos2::new(rect.left(), rect.bottom() - 2.0), rect.max), 0.0, t.accent);
                    }
                    let color = if active { t.foreground } else { t.chrome_text };
                    chrome::badge(p, egui::Pos2::new(rect.left() + 12.0, rect.center().y), &title);
                    p.text(egui::Pos2::new(rect.left() + 42.0, rect.center().y), Align2::LEFT_CENTER, &label, font, color);
                    let close_rect = egui::Rect::from_center_size(egui::Pos2::new(rect.right() - 16.0, rect.center().y), Vec2::splat(16.0));
                    let over_close = hover.is_some_and(|h| close_rect.contains(h));
                    if resp.hovered() || active {
                        if over_close {
                            p.rect_filled(close_rect, 3.0, t.popup_selected);
                        }
                        let c = close_rect.center();
                        let s = 3.5;
                        let st = egui::Stroke::new(1.3_f32, color);
                        p.line_segment([c + Vec2::new(-s, -s), c + Vec2::new(s, s)], st);
                        p.line_segment([c + Vec2::new(-s, s), c + Vec2::new(s, -s)], st);
                    }
                    if resp.clicked() {
                        if over_close {
                            close = Some(i);
                        } else {
                            activate = Some(i);
                        }
                    }
                    if resp.middle_clicked() {
                        close = Some(i);
                    }
                    let tip = d.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "Not saved yet".into());
                    resp.on_hover_text(tip);
                }
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(chrome::TAB_H, chrome::TAB_H), Sense::click());
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, "+", FontId::proportional(18.0), t.chrome_text);
                if resp.on_hover_text("New file (Ctrl+N)").clicked() {
                    new_tab = true;
                }
            });
        });
        if new_tab {
            self.pending.push("new_file".into());
        }
        if let Some(i) = activate {
            self.active = i;
        }
        if let Some(i) = close {
            self.close_tab(i, false);
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let t = self.theme.clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(6.0);
            // with one file open the tab already says it all
            if self.tabs.len() > 1 {
                chrome::heading(ui, "Open files", &t);
                ui.spacing_mut().item_spacing.y = 1.0;
                let mut activate = None;
                let mut close = None;
                for (i, d) in self.tabs.iter().enumerate() {
                    let row = chrome::Row { name: &d.title(), indent: 0.0, folder: None, selected: i == self.active, unsaved: d.is_unsaved() };
                    let r = row.show(ui, &t);
                    if r.clicked() {
                        activate = Some(i);
                    }
                    if r.middle_clicked() {
                        close = Some(i);
                    }
                }
                if let Some(i) = activate {
                    self.active = i;
                }
                if let Some(i) = close {
                    self.close_tab(i, false);
                }
                ui.add_space(12.0);
            }
            match self.folder.clone() {
                Some(root) => {
                    let name = root.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_else(|| root.display().to_string());
                    ui.horizontal(|ui| {
                        chrome::heading(ui, &name, &t);
                        if ui.small_button("⟳").on_hover_text("Refresh").clicked() {
                            self.dir_cache.clear();
                            self.file_index = index_folder(&root, &self.settings);
                        }
                        if ui.small_button("✕").on_hover_text("Close folder").clicked() {
                            self.folder = None;
                            self.file_index.clear();
                        }
                    });
                    if self.folder.is_some() {
                        self.dir_tree(ui, &root, 0);
                    }
                }
                None => {
                    if ui.button("Open Folder…").clicked() {
                        self.pending.push("open_folder".into());
                    }
                }
            }
        });
    }

    fn dir_tree(&mut self, ui: &mut egui::Ui, dir: &Path, depth: usize) {
        if depth > 24 {
            return;
        }
        if !self.dir_cache.contains_key(dir) {
            self.dir_cache.insert(dir.to_path_buf(), read_dir_sorted(dir));
        }
        let entries = self.dir_cache.get(dir).cloned().unwrap_or_default();
        let t = self.theme.clone();
        let active_path = self.tabs.get(self.active).and_then(|d| d.path.clone());
        for (p, is_dir) in entries {
            let name = p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
            let folder = is_dir.then(|| self.expanded.contains(&p));
            let selected = !is_dir && active_path.as_ref() == Some(&p);
            let row = chrome::Row { name: &name, indent: depth as f32 * 14.0, folder, selected, unsaved: false };
            let clicked = row.show(ui, &t).clicked();
            if clicked {
                if is_dir {
                    if !self.expanded.remove(&p) {
                        self.expanded.insert(p.clone());
                    }
                } else {
                    self.open_path(&p);
                }
            }
            if is_dir && self.expanded.contains(&p) {
                self.dir_tree(ui, &p, depth + 1);
            }
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let t = self.theme.clone();
        let now = self.started.elapsed().as_secs_f64();
        let msg = self.status.as_ref().filter(|(_, at)| now - at < 6.0).map(|(m, _)| m.clone());
        let d = &self.tabs[self.active];
        let p = d.primary();
        let col = d.visual_col(p.caret.line, p.caret.col) + 1;
        let mut info = format!("Line {}, Column {}", p.caret.line + 1, col);
        if d.sels.len() > 1 {
            info = format!("{} selections", d.sels.len());
        } else if !p.is_empty() {
            let n = d.sel_text(&p).chars().count();
            info.push_str(&format!("  ({n} selected)"));
        }
        let indent = if d.use_spaces { format!("Spaces: {}", d.tab_size) } else { format!("Tab Size: {}", d.tab_size) };
        let lang = d.syntax.clone();
        let crlf = d.crlf;
        let encoding = d.encoding;
        let running = self.output.running.lock().map(|r| *r).unwrap_or(false);
        // a Code Diagnostics problem on the caret's line
        let issue = d.issues.iter().find(|i| i.line == p.caret.line).map(|i| (format!("{} (col {}): {}", i.code, i.col + 1, i.message), crate::editor::issue_color(i.severity, &t)));
        let small = |s: &str, c: Color32| RichText::new(s).color(c).size(12.0);
        ui.horizontal(|ui| {
            ui.label(small(&info, t.status_text));
            if let Some(m) = msg {
                ui.add_space(16.0);
                ui.label(small(&m, t.status_text).strong());
            }
            if let Some((text, color)) = &issue {
                ui.add_space(16.0);
                chrome::pill(ui, text, t.popup, *color);
            }
            if running {
                ui.add_space(16.0);
                ui.label(small("● Running…", t.status_text).strong());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.policy.managed {
                    if chrome::pill(ui, "Managed", t.popup_selected, t.foreground).on_hover_text(self.policy.summary()).clicked() {
                        self.pending.push("about".into());
                    }
                    ui.add_space(14.0);
                }
                if chrome::pill(ui, &lang, t.popup_selected, t.foreground).on_hover_text("Change syntax").clicked() {
                    self.pending.push("__syntax_palette".into());
                }
                ui.add_space(14.0);
                if ui.add(egui::Label::new(small(&indent, t.status_text)).sense(Sense::click())).on_hover_text("Switch between spaces and tabs").clicked() {
                    self.pending.push("toggle_spaces".into());
                }
                if self.settings.show_line_endings {
                    ui.add_space(14.0);
                    let eol = if crlf { "CRLF" } else { "LF" };
                    if ui.add(egui::Label::new(small(eol, t.status_text)).sense(Sense::click())).on_hover_text("Switch line endings").clicked() {
                        self.pending.push(if crlf { "line_endings_lf".into() } else { "line_endings_crlf".into() });
                    }
                }
                // always shown when it isn't plain UTF-8
                if self.settings.show_encoding || encoding != crate::encoding::Encoding::Utf8 {
                    ui.add_space(14.0);
                    ui.label(small(encoding.label(), t.status_text));
                }
            });
        });
    }

    fn find_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let mut close = false;
        let mut action: Option<&str> = None;
        let (enter, shift, alt) = ui.input(|i| (i.key_pressed(Key::Enter), i.modifiers.shift, i.modifiers.alt));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let q = &mut self.find.query;
            ui.toggle_value(&mut q.regex, ".*").on_hover_text("Regular expression");
            ui.toggle_value(&mut q.case, "Aa").on_hover_text("Match case");
            ui.toggle_value(&mut q.word, "\"ab\"").on_hover_text("Whole word");
            let hint = if self.find.in_files { "Find in folder" } else { "Find" };
            let r = ui.add(egui::TextEdit::singleline(&mut q.term).id(Id::new(FIND_INPUT)).hint_text(hint).desired_width(320.0));
            if self.find.focus {
                r.request_focus();
                self.find.focus = false;
            }
            if r.lost_focus() && enter {
                action = Some(if self.find.in_files {
                    "in_files"
                } else if alt {
                    "find_all"
                } else if shift {
                    "find_prev"
                } else {
                    "find_next"
                });
                r.request_focus();
            }
            if self.find.in_files {
                if ui.button("Find in Folder").clicked() {
                    action = Some("in_files");
                }
            } else {
                if ui.button("Find").clicked() {
                    action = Some("find_next");
                }
                if ui.button("Previous").clicked() {
                    action = Some("find_prev");
                }
                if ui.button("Find All").clicked() {
                    action = Some("find_all");
                }
                if ui.toggle_value(&mut self.find.replace_mode, "Replace…").changed() && self.find.replace_mode {
                    ctx.memory_mut(|m| m.request_focus(Id::new(REPLACE_INPUT)));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("✕").on_hover_text("Close (Esc)").clicked() {
                    close = true;
                }
                if let Some(rx) = self.find.query.compiled() {
                    if !self.find.in_files {
                        let d = &self.tabs[self.active];
                        let q = &self.find.query;
                        let key = (d.id, d.version, q.term.clone(), [q.regex, q.case, q.word]);
                        let n = match &self.find.count {
                            Some((k, n)) if *k == key => *n,
                            _ => {
                                let n = (0..d.line_count()).map(|l| editor::line_matches(&rx, &d.lines[l]).len()).sum();
                                self.find.count = Some((key, n));
                                n
                            }
                        };
                        ui.label(RichText::new(format!("{n} matches")).color(self.theme.chrome_text));
                    }
                } else if !self.find.query.term.is_empty() {
                    ui.label(RichText::new("invalid pattern").color(Color32::from_rgb(0xe0, 0x60, 0x60)));
                }
            });
        });
        if self.find.replace_mode && !self.find.in_files {
            ui.horizontal(|ui| {
                ui.add_space(104.0);
                let r = ui.add(egui::TextEdit::singleline(&mut self.find.replacement).id(Id::new(REPLACE_INPUT)).hint_text("Replace with").desired_width(320.0));
                if r.lost_focus() && enter {
                    action = Some("replace_one");
                    r.request_focus();
                }
                if ui.button("Replace").clicked() {
                    action = Some("replace_one");
                }
                if ui.button("Replace All").clicked() {
                    action = Some("replace_all");
                }
            });
        }
        ui.add_space(4.0);

        // incremental search: jump to the first match while typing
        if !self.find.in_files && self.find.query.term != self.find.last_term {
            self.find.last_term = self.find.query.term.clone();
            if let Some(rx) = self.find.query.compiled() {
                let origin = self.find.origin;
                let d = &mut self.tabs[self.active];
                if let Some((a, b)) = find_regex(d, &rx, origin, false) {
                    d.set_sels(vec![Sel::new(a, b)]);
                    editor::center_on_caret(d, &self.editor, &self.settings);
                }
            }
        }
        let esc = ctx.input(|i| i.key_pressed(Key::Escape));
        let focused = ctx.memory(|m| m.focused());
        if esc && (focused == Some(Id::new(FIND_INPUT)) || focused == Some(Id::new(REPLACE_INPUT))) {
            close = true;
        }
        match action {
            Some("find_next") => self.find_step(false),
            Some("find_prev") => self.find_step(true),
            Some("find_all") => self.pending.push("find_all".into()),
            Some("replace_one") => self.replace_one(),
            Some("replace_all") => self.replace_all(),
            Some("in_files") => self.find_in_folder(ctx),
            _ => {}
        }
        if close {
            self.find.open = false;
            ctx.memory_mut(|m| m.request_focus(self.editor_id));
        }
    }

    fn output_panel(&mut self, ui: &mut egui::Ui) {
        let t = self.theme.clone();
        let mut jump: Option<(PathBuf, usize)> = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.output.title).color(t.chrome_text).size(12.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("✕").clicked() {
                    self.output.visible = false;
                }
                if ui.small_button("Clear").clicked() {
                    if let Ok(mut l) = self.output.lines.lock() {
                        l.clear();
                    }
                }
            });
        });
        let lines = self.output.lines.lock().map(|l| l.clone()).unwrap_or_default();
        egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(self.output.scroll_to_end).show_rows(ui, 18.0, lines.len(), |ui, range| {
            for line in &lines[range] {
                let color = if line.error { Color32::from_rgb(0xe8, 0x7a, 0x6a) } else { t.foreground };
                let text = RichText::new(&line.text).monospace().color(color).size(12.5);
                if line.target.is_some() {
                    if ui.add(egui::Label::new(text).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        jump = line.target.clone();
                    }
                } else {
                    ui.label(text);
                }
            }
        });
        if let Some((p, line)) = jump {
            let p = if p.is_relative() {
                self.tabs[self.active].path.as_ref().and_then(|f| f.parent()).map(|d| d.join(&p)).unwrap_or(p)
            } else {
                p
            };
            if self.open_path(&p) && line > 0 {
                self.goto_line(line);
            }
        }
    }

    fn overlay_ui(&mut self, ctx: &egui::Context) {
        if self.overlay.is_none() {
            return;
        }
        let items = self.overlay_items();
        let t = self.theme.clone();
        let (down, up, enter, esc) = ctx.input(|i| (i.key_pressed(Key::ArrowDown), i.key_pressed(Key::ArrowUp), i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
        let mut accept: Option<String> = None;
        let mut cancel = esc;
        let width = (ctx.screen_rect().width() * 0.6).clamp(360.0, 680.0);
        if let Some(ov) = self.overlay.as_mut() {
            if down {
                ov.selected = (ov.selected + 1).min(items.len().saturating_sub(1));
            }
            if up {
                ov.selected = ov.selected.saturating_sub(1);
            }
            ov.selected = ov.selected.min(items.len().saturating_sub(1));
        }
        let commands_mode = self.overlay.as_ref().is_some_and(|o| o.kind == OverlayKind::Commands);
        egui::Area::new(Id::new("overlay")).order(egui::Order::Foreground).anchor(Align2::CENTER_TOP, Vec2::new(0.0, 48.0)).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).fill(t.popup).corner_radius(10.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                ui.set_width(width);
                let Some(ov) = self.overlay.as_mut() else { return };
                let hint = match ov.kind {
                    OverlayKind::Commands => "Type a command…",
                    OverlayKind::Files => "Go to file   (name:42 jumps to a line, name@thing to a symbol)",
                    OverlayKind::Line => "Line number",
                    OverlayKind::Symbols => "Go to symbol…",
                    OverlayKind::Builds => "Pick a build system…",
                    OverlayKind::Snippets => "Insert a snippet…",
                    OverlayKind::Definitions => "Defined in several places…",
                };
                let r = ui.add(egui::TextEdit::singleline(&mut ov.query).id(Id::new(OVERLAY_INPUT)).hint_text(hint).desired_width(f32::INFINITY).font(FontId::proportional(16.0)));
                if ov.focus {
                    r.request_focus();
                    ov.focus = false;
                }
                if r.changed() {
                    ov.selected = 0;
                }
                if enter {
                    match items.get(ov.selected) {
                        Some(it) => accept = Some(it.2.clone()),
                        None => cancel = true,
                    }
                }
                ui.add_space(4.0);
                let sel = ov.selected;
                egui::ScrollArea::vertical().max_height(380.0).auto_shrink([false, true]).show(ui, |ui| {
                    if items.is_empty() {
                        ui.label(RichText::new("No matches").color(t.chrome_text));
                    }
                    for (i, (label, detail, action)) in items.iter().enumerate() {
                        let two_rows = !detail.is_empty() && !commands_mode;
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), if two_rows { 40.0 } else { 28.0 }), Sense::click());
                        if i == sel {
                            ui.painter().rect_filled(rect, 6.0, t.popup_selected);
                            ui.painter().rect_filled(egui::Rect::from_min_size(rect.min + Vec2::new(0.0, 5.0), Vec2::new(3.0, rect.height() - 10.0)), 2.0, t.accent);
                            if down || up {
                                ui.scroll_to_rect(rect, None);
                            }
                        } else if resp.hovered() {
                            ui.painter().rect_filled(rect, 5.0, t.line_highlight);
                        }
                        let p = ui.painter();
                        if two_rows {
                            p.text(egui::Pos2::new(rect.left() + 10.0, rect.top() + 12.0), Align2::LEFT_CENTER, label, FontId::proportional(14.0), t.foreground);
                            p.text(egui::Pos2::new(rect.left() + 10.0, rect.top() + 29.0), Align2::LEFT_CENTER, detail, FontId::proportional(11.5), t.chrome_text);
                        } else {
                            p.text(egui::Pos2::new(rect.left() + 10.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(14.0), t.foreground);
                            if !detail.is_empty() {
                                p.text(egui::Pos2::new(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, detail, FontId::proportional(12.0), t.chrome_text);
                            }
                        }
                        if resp.clicked() {
                            accept = Some(action.clone());
                        }
                    }
                });
            });
        });

        // live preview: line and symbol jumps scroll while typing
        if let Some(ov) = &self.overlay {
            if matches!(ov.kind, OverlayKind::Line | OverlayKind::Symbols) {
                if let Some(n) = items.get(ov.selected).and_then(|it| it.2.strip_prefix("line:")).and_then(|n| n.trim().parse::<usize>().ok()) {
                    let d = &mut self.tabs[self.active];
                    let line = n.saturating_sub(1).min(d.line_count() - 1);
                    d.set_sels(vec![Sel::at(Pos::new(line, 0))]);
                    editor::center_on_caret(d, &self.editor, &self.settings);
                }
            }
        }

        if let Some(a) = accept {
            self.accept_overlay(ctx, &a);
            ctx.memory_mut(|m| m.request_focus(self.editor_id));
        } else if cancel {
            if let Some(ov) = self.overlay.take() {
                if ov.origin_tab < self.tabs.len() {
                    self.active = ov.origin_tab;
                    let d = &mut self.tabs[self.active];
                    d.set_sels(ov.origin_sels);
                    d.scroll_y = ov.origin_scroll;
                }
            }
            ctx.memory_mut(|m| m.request_focus(self.editor_id));
        }
    }

    fn confirm_ui(&mut self, ctx: &egui::Context) {
        let Some(c) = &self.confirm else { return };
        let body = match c {
            Confirm::CloseTab(i) => format!("Save changes to {} before closing?", self.tabs.get(*i).map(|d| d.title()).unwrap_or_default()),
            Confirm::Quit => "Some files have unsaved changes. Save them before exiting?".to_string(),
        };
        let mut choice: Option<u8> = None;
        egui::Window::new("Unsaved changes").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            ui.label(body);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    choice = Some(0);
                }
                if ui.button("Don't Save").clicked() {
                    choice = Some(1);
                }
                if ui.button("Cancel").clicked() {
                    choice = Some(2);
                }
            });
        });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            choice = Some(2);
        }
        let Some(choice) = choice else { return };
        let Some(c) = self.confirm.take() else { return };
        match (c, choice) {
            (Confirm::CloseTab(i), 0) => {
                if self.save_tab(i, false) {
                    self.close_tab(i, true);
                }
            }
            (Confirm::CloseTab(i), 1) => self.close_tab(i, true),
            (Confirm::Quit, 0) => {
                let mut ok = true;
                for i in 0..self.tabs.len() {
                    if self.tabs[i].is_dirty() {
                        ok &= self.save_tab(i, false);
                    }
                }
                if ok {
                    self.allow_close = true;
                    self.save_session();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            (Confirm::Quit, 1) => {
                self.allow_close = true;
                for d in &mut self.tabs {
                    d.saved_version = d.version;
                }
                self.save_session();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            _ => {}
        }
    }
}
