//! Two files side by side, and comparing them.

use eframe::egui::{self, Id, Stroke, Vec2};

use super::*;

const LEFT: &str = "linewright-editor";
const RIGHT: &str = "linewright-editor-right";

impl LinewrightApp {
    pub(crate) fn toggle_split(&mut self) {
        if self.split.take().is_some() {
            self.editor_id = Id::new(LEFT);
            return;
        }
        // show the neighbouring tab beside this one, or a new one
        if self.tabs.len() < 2 {
            let d = self.new_doc();
            self.tabs.push(d);
        }
        let other = if self.active + 1 < self.tabs.len() { self.active + 1 } else { self.active - 1 };
        self.split = Some(self.tabs[other].id);
        self.split_on_right = true;
        self.last_active = self.tabs[self.active].id;
        self.editor_id = Id::new(LEFT);
    }

    /// The keyboard moves to the other pane; both files stay where they are.
    fn swap_panes(&mut self) {
        self.split_on_right = !self.split_on_right;
        self.editor_id = Id::new(if self.split_on_right { LEFT } else { RIGHT });
        std::mem::swap(&mut self.editor, &mut self.other_editor);
    }

    /// Keeps the split sensible after tabs are switched or closed.
    pub(crate) fn sync_split(&mut self) {
        let Some(other) = self.split else { return };
        let active = self.tabs[self.active].id;
        if other == active {
            // the tab bar picked the file in the other pane: go there
            self.split = Some(self.last_active);
            self.swap_panes();
        }
        if !self.tabs.iter().any(|d| Some(d.id) == self.split && d.id != active) {
            self.split = None;
            self.editor_id = Id::new(LEFT);
        }
        self.last_active = active;
    }

    /// The editor area: one pane, or two. Returns a command from a right-click menu.
    pub(crate) fn editor_panes(&mut self, ui: &mut egui::Ui, theme: &Theme, find: &FindQuery) -> Option<&'static str> {
        let Some(other) = self.split.and_then(|id| self.tabs.iter().position(|d| d.id == id)) else {
            return editor::show(ui, &mut self.tabs[self.active], &mut self.editor, &self.settings, theme, find, self.editor_id).1;
        };
        let all = ui.available_rect_before_wrap();
        let half = Vec2::new((all.width() / 2.0).floor() - 1.0, all.height());
        let left = egui::Rect::from_min_size(all.min, half);
        let right = egui::Rect::from_min_size(egui::pos2(left.right() + 2.0, all.top()), half);
        ui.painter().line_segment([egui::pos2(left.right() + 1.0, all.top()), egui::pos2(left.right() + 1.0, all.bottom())], Stroke::new(1.0_f32, theme.indent_guide));
        let (mine, theirs) = if self.split_on_right { (left, right) } else { (right, left) };
        let their_id = Id::new(if self.split_on_right { RIGHT } else { LEFT });

        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(mine));
        let (_, mut cmd) = editor::show(&mut child, &mut self.tabs[self.active], &mut self.editor, &self.settings, theme, find, self.editor_id);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(theirs));
        let (response, their_cmd) = editor::show(&mut child, &mut self.tabs[other], &mut self.other_editor, &self.settings, theme, &FindQuery::default(), their_id);
        cmd = cmd.or(their_cmd);
        if response.is_pointer_button_down_on() || response.clicked() || response.secondary_clicked() {
            self.split = Some(self.tabs[self.active].id);
            self.active = other;
            self.last_active = self.tabs[other].id;
            self.swap_panes();
        }
        cmd
    }

    /// Opens the differences between two sets of lines in a new tab.
    fn show_differences(&mut self, title: String, diff: String) {
        if diff.is_empty() {
            self.set_status("No differences");
            return;
        }
        let mut d = Document::from_text(&diff, "Diff");
        d.untitled_name = title;
        self.tabs.push(d);
        self.active = self.tabs.len() - 1;
    }

    pub(crate) fn compare_saved(&mut self) {
        let d = &self.tabs[self.active];
        let (title, diff) = (format!("changes to {}", d.title()), crate::diff::unified(d.saved_lines(), &d.lines));
        self.show_differences(title, diff);
    }

    pub(crate) fn compare_with_file(&mut self) {
        let Some(path) = rfd::FileDialog::new().set_title("Compare with").pick_file() else { return };
        match Document::load(&path) {
            Ok(other) => {
                let d = &self.tabs[self.active];
                let (title, diff) = (format!("{} → {}", d.title(), other.title()), crate::diff::unified(&d.lines, &other.lines));
                self.show_differences(title, diff);
            }
            Err(e) => self.set_status(format!("Couldn't open: {e}")),
        }
    }
}
