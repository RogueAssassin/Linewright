//! The window's own drawn pieces: the icon strip, sidebar rows, file-type badges and pills.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};

use super::*;

pub(crate) const RAIL_W: f32 = 44.0;
pub(crate) const TAB_H: f32 = 34.0;
const ROW_H: f32 = 24.0;

/// Short label and colour for a file, from its name.
fn file_kind(name: &str) -> (String, Color32) {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    let rgb = Color32::from_rgb;
    let grey = rgb(0x5b, 0x66, 0x86);
    let (label, color) = match ext.as_str() {
        "py" | "pyw" => ("PY", rgb(0x2f, 0x6f, 0xb5)),
        "rs" => ("RS", rgb(0xb5, 0x52, 0x2b)),
        "js" | "mjs" | "cjs" | "jsx" => ("JS", rgb(0x8c, 0x6d, 0x00)),
        "ts" | "tsx" => ("TS", rgb(0x2d, 0x62, 0xc4)),
        "cs" => ("C#", rgb(0x74, 0x50, 0xb8)),
        "c" => ("C", rgb(0x3f, 0x5f, 0xa8)),
        "h" | "hpp" => ("H", rgb(0x3f, 0x5f, 0xa8)),
        "cpp" | "cc" | "cxx" => ("C++", rgb(0x3f, 0x5f, 0xa8)),
        "java" => ("JV", rgb(0xb0, 0x4a, 0x35)),
        "go" => ("GO", rgb(0x0d, 0x76, 0x8c)),
        "ps1" | "psm1" | "psd1" => ("PS", rgb(0x12, 0x78, 0x72)),
        "sh" | "bash" | "bat" | "cmd" => ("SH", rgb(0x3b, 0x7a, 0x45)),
        "sql" => ("SQL", rgb(0x8a, 0x4f, 0x9e)),
        "sqf" => ("SQF", rgb(0x5f, 0x73, 0x2c)),
        "php" => ("PHP", rgb(0x5a, 0x5f, 0xa8)),
        "html" | "htm" | "xml" | "svg" => ("<>", rgb(0xb0, 0x3f, 0x62)),
        "css" | "scss" | "less" => ("CSS", rgb(0x6a, 0x52, 0xb0)),
        "json" | "jsonc" => ("{}", rgb(0x86, 0x64, 0x1c)),
        "toml" | "yaml" | "yml" | "ini" | "cfg" | "conf" => ("CFG", grey),
        "md" | "markdown" => ("MD", grey),
        "" => ("··", grey),
        other => return (other.chars().take(3).collect::<String>().to_ascii_uppercase(), grey),
    };
    (label.to_string(), color)
}

/// Draws the badge for a file with its left edge at `left`; it is 24 wide.
pub(crate) fn badge(p: &egui::Painter, left: Pos2, name: &str) {
    let (label, color) = file_kind(name);
    let r = Rect::from_min_size(left - Vec2::new(0.0, 7.5), Vec2::new(24.0, 15.0));
    p.rect_filled(r, 4.0, color);
    p.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(9.5), Color32::WHITE);
}

pub(crate) fn heading(ui: &mut egui::Ui, text: &str, t: &Theme) {
    ui.add(egui::Label::new(egui::RichText::new(text).size(12.0).color(t.chrome_text).strong()).truncate());
}

/// Rounded label that can be clicked.
pub(crate) fn pill(ui: &mut egui::Ui, text: &str, fill: Color32, color: Color32) -> egui::Response {
    let galley = ui.fonts(|f| f.layout_no_wrap(text.to_string(), FontId::proportional(12.0), color));
    let (rect, resp) = ui.allocate_exact_size(galley.size() + Vec2::new(16.0, 2.0), Sense::click());
    ui.painter().rect_filled(rect, rect.height() / 2.0, fill);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    resp
}

/// One line in the sidebar: an open file, or a file or folder in the tree.
pub(crate) struct Row<'a> {
    pub name: &'a str,
    pub indent: f32,
    /// For folders, whether it is open.
    pub folder: Option<bool>,
    pub selected: bool,
    pub unsaved: bool,
}

impl Row<'_> {
    pub(crate) fn show(&self, ui: &mut egui::Ui, t: &Theme) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), Sense::click());
        let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        if self.selected {
            p.rect_filled(rect, 6.0, t.accent.gamma_multiply(0.16));
        } else if resp.hovered() {
            p.rect_filled(rect, 6.0, t.popup_selected.gamma_multiply(0.5));
        }
        let x = rect.left() + 6.0 + self.indent;
        let y = rect.center().y;
        let color = if self.selected { t.foreground } else { t.sidebar_text };
        let text_x = match self.folder {
            Some(open) => {
                let c = Pos2::new(x + 6.0, y);
                let s = Stroke::new(1.5_f32, t.chrome_text);
                let points = if open { [Vec2::new(-4.0, -2.0), Vec2::new(0.0, 2.0), Vec2::new(4.0, -2.0)] } else { [Vec2::new(-2.0, -4.0), Vec2::new(2.0, 0.0), Vec2::new(-2.0, 4.0)] };
                p.line_segment([c + points[0], c + points[1]], s);
                p.line_segment([c + points[1], c + points[2]], s);
                x + 18.0
            }
            None => {
                badge(&p, Pos2::new(x, y), self.name);
                x + 31.0
            }
        };
        p.text(Pos2::new(text_x, y), Align2::LEFT_CENTER, self.name, FontId::proportional(13.0), color);
        if self.unsaved {
            p.circle_filled(Pos2::new(rect.right() - 9.0, y), 3.5, t.warm);
        }
        resp
    }
}

#[derive(Clone, Copy)]
enum Icon {
    Files,
    Search,
    Packages,
    Settings,
}

fn draw_icon(p: &egui::Painter, c: Pos2, icon: Icon, color: Color32) {
    let s = Stroke::new(1.6_f32, color);
    let at = |x: f32, y: f32| c + Vec2::new(x, y);
    let path = |points: &[(f32, f32)]| {
        for w in points.windows(2) {
            p.line_segment([at(w[0].0, w[0].1), at(w[1].0, w[1].1)], s);
        }
    };
    match icon {
        Icon::Files => {
            // a page in front of another
            path(&[(-4.0, -9.0), (4.0, -9.0), (8.0, -5.0), (8.0, 5.0), (-4.0, 5.0), (-4.0, -9.0)]);
            path(&[(-4.0, -5.0), (-8.0, -5.0), (-8.0, 9.0), (4.0, 9.0), (4.0, 5.0)]);
        }
        Icon::Search => {
            p.circle_stroke(at(-2.0, -2.0), 6.0, s);
            path(&[(2.5, 2.5), (8.0, 8.0)]);
        }
        Icon::Packages => {
            path(&[(0.0, -9.0), (8.0, -4.5), (8.0, 4.5), (0.0, 9.0), (-8.0, 4.5), (-8.0, -4.5), (0.0, -9.0)]);
            path(&[(-8.0, -4.5), (0.0, 0.0), (8.0, -4.5)]);
            path(&[(0.0, 0.0), (0.0, 9.0)]);
        }
        Icon::Settings => {
            // three sliders
            for (y, knob) in [(-6.0, 3.0), (0.0, -3.0), (6.0, 1.0)] {
                path(&[(-8.0, y), (8.0, y)]);
                p.circle_filled(at(knob, y), 2.8, color);
            }
        }
    }
}

impl LinewrightApp {
    /// The icon strip on the far left.
    pub(crate) fn rail(&mut self, ui: &mut egui::Ui) {
        let t = self.theme.clone();
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.add_space(6.0);
        let buttons = [
            (Icon::Files, "toggle_sidebar", "Files (Ctrl+K, Ctrl+B)", self.settings.show_sidebar),
            (Icon::Search, "find_in_files", "Find in folder (Ctrl+Shift+F)", self.find.open && self.find.in_files),
            (Icon::Packages, "package_manager", "Packages", self.package_manager),
            (Icon::Settings, "open_settings", "Settings", false),
        ];
        for (icon, command, tip, on) in buttons {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(RAIL_W, 38.0), Sense::click());
            let p = ui.painter();
            if on {
                p.rect_filled(Rect::from_min_size(rect.min + Vec2::new(0.0, 7.0), Vec2::new(3.0, 24.0)), 2.0, t.accent);
            }
            let color = if on {
                t.accent
            } else if resp.hovered() {
                t.foreground
            } else {
                t.chrome_text
            };
            draw_icon(p, rect.center(), icon, color);
            if resp.on_hover_text(tip).clicked() {
                self.pending.push(command.to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::file_kind;

    #[test]
    fn badges_follow_the_file_extension() {
        assert_eq!(file_kind("deploy.PS1").0, "PS");
        assert_eq!(file_kind("a.tar.gz").0, "GZ");
        assert_eq!(file_kind("Makefile").0, "··");
    }
}
