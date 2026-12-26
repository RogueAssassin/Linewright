//! The editing surface: draws a document and turns keys and mouse into edits.

use eframe::egui::{self, text::LayoutJob, Align2, Color32, FontId, Key, Modifiers, Pos2, Rect, Sense, Stroke, StrokeKind, TextFormat, Vec2};
use regex::Regex;

use crate::buffer::{Document, Edit, Pos, Sel};
use crate::settings::Settings;
use crate::syntax::{is_word_char, Mode};
use crate::theme::Theme;
use crate::wrap::Seg;

pub const MINIMAP_WIDTH: f32 = 110.0;
const MINIMAP_LINE_H: f32 = 2.0;
const MINIMAP_CHAR_W: f32 = 1.0;
const SCROLLBAR_W: f32 = 10.0;
/// Height of the sideways scroll bar, shown only when a line is wider than the view.
const HSCROLL_H: f32 = 12.0;

/// What the find bar wants highlighted.
#[derive(Default, Clone)]
pub struct FindQuery {
    pub term: String,
    pub case: bool,
    pub word: bool,
    pub regex: bool,
}

impl FindQuery {
    pub fn compiled(&self) -> Option<Regex> {
        if self.term.is_empty() {
            return None;
        }
        let pat = if self.regex { self.term.clone() } else { regex::escape(&self.term) };
        let pat = if self.word { format!(r"\b(?:{pat})\b") } else { pat };
        let pat = if self.case { pat } else { format!("(?i){pat}") };
        Regex::new(&pat).ok()
    }
}

/// Matches of a regex in a line, as (start col, length) in characters.
pub fn line_matches(rx: &Regex, line: &[char]) -> Vec<(usize, usize)> {
    let s: String = line.iter().collect();
    let mut out = Vec::new();
    for m in rx.find_iter(&s) {
        if m.start() == m.end() {
            continue;
        }
        let start = s[..m.start()].chars().count();
        let len = s[m.start()..m.end()].chars().count();
        out.push((start, len));
    }
    out
}

/// Remembered between frames: sizes, mouse drags, caret blink.
pub struct EditorState {
    pub char_w: f32,
    pub line_h: f32,
    pub view_h: f32,
    pub view_w: f32,
    dragging: bool,
    drag_origin: Sel,
    drag_unit: u8,
    box_anchor: Option<(Pos, usize)>,
    minimap_drag: bool,
    scrollbar_drag: Option<f32>,
    hscroll_drag: Option<f32>,
    /// How far the text can scroll sideways; 0 when every line fits.
    max_x: f32,
    last_click: f64,
    last_click_pos: Pos2,
    click_count: u8,
    pub last_activity: f64,
    /// Screen position just under the primary caret, when it's visible.
    pub caret_screen: Option<Pos2>,
    pub force_caret: bool,
    pub row_h: f32,
    /// Half a blink cycle in seconds (the system caret blink time), or None for a steady caret.
    pub blink_half: Option<f64>,
    hovered: bool,
}

impl Default for EditorState {
    fn default() -> Self {
        EditorState {
            char_w: 8.0,
            line_h: 18.0,
            view_h: 600.0,
            view_w: 800.0,
            dragging: false,
            drag_origin: Sel::at(Pos::default()),
            drag_unit: 1,
            box_anchor: None,
            minimap_drag: false,
            scrollbar_drag: None,
            hscroll_drag: None,
            max_x: 0.0,
            last_click: -10.0,
            last_click_pos: Pos2::ZERO,
            click_count: 0,
            last_activity: 0.0,
            caret_screen: None,
            force_caret: false,
            row_h: 16.0,
            blink_half: crate::settings::caret_blink_half_period(),
            hovered: false,
        }
    }
}

pub struct Layout {
    rect: Rect,
    gutter_w: f32,
    text_left: f32,
    text_right: f32,
    map_left: f32,
    char_w: f32,
    line_h: f32,
}

impl Layout {
    fn x_for_vis(&self, doc: &Document, vis: usize) -> f32 {
        self.text_left + vis as f32 * self.char_w - doc.scroll_x
    }
    fn y_for_row(&self, doc: &Document, row: usize) -> f32 {
        self.rect.top() + row as f32 * self.line_h - doc.scroll_y
    }
    /// Top left of the character cell at a position.
    fn point(&self, doc: &Document, p: Pos) -> Pos2 {
        Pos2::new(self.x_for_vis(doc, doc.row_col(p)), self.y_for_row(doc, doc.row_of(p)))
    }
    fn x_in(&self, doc: &Document, seg: &Seg, col: usize) -> f32 {
        self.x_for_vis(doc, doc.visual_col(seg.line, col).saturating_sub(doc.visual_col(seg.line, seg.start)))
    }
    /// The part of a line's `from..to` that is on this row.
    fn span_rect(&self, doc: &Document, seg: &Seg, from: usize, to: usize) -> Option<Rect> {
        let (a, z) = (from.max(seg.start), to.min(seg.end));
        (a < z).then(|| {
            let y = self.y_for_row(doc, seg.row);
            let x0 = self.x_in(doc, seg, a);
            Rect::from_min_max(Pos2::new(x0, y), Pos2::new(self.x_in(doc, seg, z).max(x0 + 2.0), y + self.line_h))
        })
    }
    fn pos_at(&self, doc: &Document, pt: Pos2) -> Pos {
        let line = ((pt.y - self.rect.top() + doc.scroll_y) / self.line_h).floor();
        if line < 0.0 {
            return Pos::default();
        }
        let row = line as usize;
        if row >= doc.rows() {
            return doc.doc_end();
        }
        doc.pos_on_row(row, self.vis_at(doc, pt))
    }
    fn vis_at(&self, doc: &Document, pt: Pos2) -> usize {
        ((pt.x - self.text_left + doc.scroll_x) / self.char_w).round().max(0.0) as usize
    }
}

/// How far the view can scroll: to the end of the text, plus `scroll_past_end`
/// (0..1) of a view height less one line, so 1.0 lets the last line reach the top.
pub fn max_scroll_y(doc: &Document, st: &EditorState, settings: &Settings) -> f32 {
    let content = doc.rows() as f32 * st.line_h;
    let past = settings.scroll_past_end.clamp(0.0, 1.0) * (st.view_h - st.line_h).max(0.0);
    (content - st.view_h + past).max(0.0)
}

/// How far the view can scroll sideways. A line that fits needs none; otherwise its end
/// can come a third of the way in from the right, as following the caret does.
fn max_scroll_x(widest: usize, char_w: f32, view_w: f32) -> f32 {
    let content = widest as f32 * char_w;
    if content <= view_w - 2.0 * char_w {
        0.0
    } else {
        content - view_w + view_w / 3.0
    }
}

pub fn ensure_caret_visible(doc: &mut Document, st: &EditorState, settings: &Settings) {
    doc.sync_folds();
    doc.refresh_rows();
    let c = doc.primary().caret;
    let top = doc.row_of(c) as f32 * st.line_h;
    // the original keeps `scroll_context_lines` (default 0) lines around the caret
    let margin = (settings.scroll_context_lines as f32 * st.line_h).min(st.view_h / 4.0);
    if top - margin < doc.scroll_y {
        doc.scroll_y = (top - margin).max(0.0);
    } else if top + st.line_h + margin > doc.scroll_y + st.view_h {
        doc.scroll_y = (top + st.line_h + margin - st.view_h).min(max_scroll_y(doc, st, settings)).max(0.0);
    }
    // wrapped text never scrolls sideways
    if doc.wrap.cols > 0 {
        doc.scroll_x = 0.0;
        return;
    }
    let x = doc.visual_col(c.line, c.col) as f32 * st.char_w;
    let w = st.view_w;
    if x - doc.scroll_x < 0.0 {
        doc.scroll_x = (x - w / 3.0).max(0.0);
    } else if x - doc.scroll_x > w - 2.0 * st.char_w {
        doc.scroll_x = x - w + w / 3.0;
    }
}

pub fn center_on_caret(doc: &mut Document, st: &EditorState, settings: &Settings) {
    doc.sync_folds();
    doc.refresh_rows();
    let c = doc.primary().caret;
    doc.scroll_y = (doc.row_of(c) as f32 * st.line_h - st.view_h / 2.0 + st.line_h).clamp(0.0, max_scroll_y(doc, st, settings));
    ensure_caret_visible(doc, st, settings);
}

// ======================================================================== drawing

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    st: &mut EditorState,
    settings: &Settings,
    theme: &Theme,
    find: &FindQuery,
    id: egui::Id,
) -> (egui::Response, Option<&'static str>) {
    let rect = ui.available_rect_before_wrap();
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let font = FontId::monospace(settings.font_px());
    // measure a laid-out run so per-glyph pixel rounding is included
    let (char_w, row_h) = ui.ctx().fonts(|f| {
        let run = f.layout_no_wrap("M".repeat(100), font.clone(), Color32::WHITE);
        (run.size().x / 100.0, f.row_height(&font))
    });
    st.char_w = char_w.max(1.0);
    // padding is floored, as the original does when it reads it
    st.line_h = (row_h + settings.line_padding_top.floor().max(0.0) + settings.line_padding_bottom.floor().max(0.0)).round().max(8.0);
    st.row_h = row_h;

    let digits = doc.line_count().to_string().len().max(3) as f32;
    let gutter_w = if settings.show_line_numbers { digits * st.char_w + 46.0 } else { 34.0 };
    let map_w = if settings.show_minimap { MINIMAP_WIDTH } else { 0.0 };
    let lay = Layout {
        rect,
        gutter_w,
        text_left: rect.left() + gutter_w + settings.margin.max(0.0),
        text_right: rect.right() - map_w - SCROLLBAR_W,
        map_left: rect.right() - map_w - SCROLLBAR_W,
        char_w: st.char_w,
        line_h: st.line_h,
    };
    st.view_h = rect.height();
    st.view_w = lay.text_right - lay.text_left;

    doc.wrap.cols = if settings.word_wrap { ((st.view_w / st.char_w) as usize).saturating_sub(2).max(10) } else { 0 };
    if settings.word_wrap {
        doc.scroll_x = 0.0;
    }
    doc.sync_folds();
    doc.refresh_rows();
    let outline = doc.outline();
    st.max_x = if settings.word_wrap { 0.0 } else { max_scroll_x(doc.widest_line(), st.char_w, st.view_w) };
    // the bar takes its own strip, so it never covers the last line
    let bar_h = if st.max_x > 0.0 { HSCROLL_H } else { 0.0 };
    st.view_h = rect.height() - bar_h;
    let mut menu_cmd = None;
    handle_mouse(ui, &response, doc, st, settings, &lay);
    st.hovered = response.hovered() && ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| p.x >= lay.map_left && p.x < lay.rect.right() - SCROLLBAR_W);
    response.context_menu(|ui| {
        for (label, cmd) in [
            ("Cut", "cut"),
            ("Copy", "copy"),
            ("Paste", "paste"),
            ("Select All", "select_all"),
            ("Toggle Comment", "toggle_comment"),
            ("Toggle Bookmark", "toggle_bookmark"),
            ("Fold", "fold"),
            ("Unfold", "unfold"),
        ] {
            if ui.button(label).clicked() {
                menu_cmd = Some(cmd);
                ui.close_menu();
            }
        }
    });

    doc.scroll_x = doc.scroll_x.clamp(0.0, st.max_x);

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, theme.background);

    doc.refresh_rows();
    let max = max_scroll_y(doc, st, settings);
    doc.scroll_y = doc.scroll_y.clamp(0.0, max);
    let first_row = (doc.scroll_y / st.line_h).floor().max(0.0) as usize;
    let visible = (rect.height() / st.line_h).ceil() as usize + 1;
    let last_row = (first_row + visible).min(doc.rows().saturating_sub(1));
    let shown: Vec<Seg> = (first_row..=last_row).map(|r| doc.segment(r)).collect();
    let first = shown.first().map_or(0, |s| s.line);
    let last = shown.last().map_or(0, |s| s.line);
    let caret_lines: Vec<usize> = doc.sels.iter().map(|s| s.caret.line).collect();

    let text_clip = Rect::from_min_max(Pos2::new(rect.left() + gutter_w, rect.top()), Pos2::new(lay.text_right, rect.bottom() - bar_h));
    let tp = painter.with_clip_rect(text_clip);

    if settings.highlight_line {
        for seg in shown.iter().filter(|s| caret_lines.contains(&s.line)) {
            let y = lay.y_for_row(doc, seg.row);
            tp.rect_filled(Rect::from_min_size(Pos2::new(text_clip.left(), y), Vec2::new(text_clip.width(), st.line_h)), 0.0, theme.line_highlight);
        }
    }

    // find highlights
    if let Some(rx) = find.compiled() {
        for seg in &shown {
            for (start, len) in line_matches(&rx, &doc.lines[seg.line]) {
                if let Some(r) = lay.span_rect(doc, seg, start, start + len) {
                    tp.rect_filled(r, 2.0, theme.find_highlight);
                }
            }
        }
    }

    // selections
    for s in &doc.sels {
        if s.is_empty() {
            continue;
        }
        let (a, z) = (s.start(), s.end());
        for seg in shown.iter().filter(|g| g.line >= a.line && g.line <= z.line) {
            let c0 = if seg.line == a.line { a.col.max(seg.start) } else { seg.start };
            let c1 = if seg.line == z.line { z.col.min(seg.end) } else { seg.end };
            // a selection running past the end of a line shows its line break
            let past = seg.last && seg.line != z.line;
            if c0 < c1 || (past && c0 <= c1) {
                let x0 = lay.x_in(doc, seg, c0);
                let x1 = lay.x_in(doc, seg, c1) + if past { st.char_w * 0.6 } else { 0.0 };
                let y = lay.y_for_row(doc, seg.row);
                tp.rect_filled(Rect::from_min_max(Pos2::new(x0, y), Pos2::new(x1, y + st.line_h)), 2.0, theme.selection);
            }
        }
    }

    // other places the selected word appears
    let p = doc.primary();
    if !p.is_empty() && p.start().line == p.end().line && doc.sels.len() == 1 {
        let word: Vec<char> = doc.sel_text(&p).chars().collect();
        if word.len() >= 2 && !word.iter().any(|c| c.is_whitespace()) {
            let whole = word.iter().all(|c| is_word_char(*c));
            for seg in &shown {
                let s = &doc.lines[seg.line];
                let mut i = 0;
                while let Some(h) = Document::find_in_line(s, &word, i, true) {
                    if (!whole || Document::is_whole_word(s, h, word.len())) && !(seg.line == p.start().line && h == p.start().col) {
                        if let Some(r) = lay.span_rect(doc, seg, h, h + word.len()) {
                            tp.rect_stroke(r, 2.0, Stroke::new(1.0_f32, theme.selection_border), StrokeKind::Inside);
                        }
                    }
                    i = h + word.len();
                }
            }
        }
    }

    // indent guides and ruler
    if settings.draw_indent_guides {
        let mut prev = 0;
        for seg in shown.iter().filter(|s| s.start == 0) {
            let line = &doc.lines[seg.line];
            let blank = line.iter().all(|c| c.is_whitespace());
            let indent = if blank { prev } else { doc.indent_width(line) };
            prev = indent;
            let mut v = doc.tab_size;
            while v < indent {
                let x = lay.x_for_vis(doc, v) + 1.0;
                let y = lay.y_for_row(doc, seg.row);
                tp.line_segment([Pos2::new(x, y), Pos2::new(x, y + st.line_h)], Stroke::new(1.0_f32, theme.indent_guide));
                v += doc.tab_size;
            }
        }
    }
    if settings.ruler_column > 0 {
        let x = lay.x_for_vis(doc, settings.ruler_column);
        tp.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.0_f32, theme.indent_guide));
    }

    // text
    let first_vis = ((doc.scroll_x / st.char_w).floor() as usize).saturating_sub(1);
    let span = (st.view_w / st.char_w).ceil() as usize + 3;
    for seg in &shown {
        let colors = doc.line_colors(seg.line, theme);
        let line = doc.lines[seg.line].clone();
        let base = doc.visual_col(seg.line, seg.start);
        let part = &line[seg.start..seg.end];
        let part_colors = colors.get(seg.start..).unwrap_or(&[]);
        let job = line_job(doc, part, part_colors, base, base + first_vis, span, &font, theme);
        let y = lay.y_for_row(doc, seg.row);
        // dots for spaces and arrows for tabs
        if settings.draw_white_space {
            let mut v = base;
            for &ch in part {
                let next = if ch == '\t' { (v / doc.tab_size + 1) * doc.tab_size } else { v + 1 };
                let x = lay.x_for_vis(doc, v - base);
                let mid = y + st.line_h / 2.0;
                if x > lay.text_right {
                    break;
                }
                if ch == ' ' {
                    tp.circle_filled(Pos2::new(x + st.char_w / 2.0, mid), 1.0, theme.gutter_text);
                } else if ch == '\t' {
                    let end = x + (next - v) as f32 * st.char_w - 2.0;
                    let stroke = Stroke::new(1.0_f32, theme.gutter_text);
                    tp.line_segment([Pos2::new(x + 2.0, mid), Pos2::new(end, mid)], stroke);
                    tp.line_segment([Pos2::new(end - 3.0, mid - 3.0), Pos2::new(end, mid)], stroke);
                    tp.line_segment([Pos2::new(end - 3.0, mid + 3.0), Pos2::new(end, mid)], stroke);
                }
                v = next;
            }
        }
        if job.text.is_empty() {
            continue;
        }
        let galley = ui.ctx().fonts(|f| f.layout_job(job));
        let x = lay.x_for_vis(doc, first_vis);
        tp.galley(Pos2::new(x, y + (st.line_h - row_h) / 2.0), galley, theme.foreground);
    }

    // Code Diagnostics: a wavy-looking underline under each problem's line
    for issue in &doc.issues {
        for seg in shown.iter().filter(|s| s.line == issue.line) {
            let color = issue_color(issue.severity, theme);
            let lead = doc.lines[issue.line].iter().take_while(|c| c.is_whitespace()).count().clamp(seg.start, seg.end);
            let x0 = lay.x_in(doc, seg, lead);
            let x1 = lay.x_in(doc, seg, seg.end).max(x0 + st.char_w);
            let y = lay.y_for_row(doc, seg.row) + st.line_h - 1.5;
            let mut x = x0;
            let mut up = true;
            while x < x1 {
                let nx = (x + 3.0).min(x1);
                let (ya, yb) = if up { (y, y - 2.0) } else { (y - 2.0, y) };
                tp.line_segment([Pos2::new(x, ya), Pos2::new(nx, yb)], Stroke::new(1.0_f32, color));
                x = nx;
                up = !up;
            }
        }
    }

    // a box after a folded line, standing for what's hidden
    for seg in shown.iter().filter(|s| s.last) {
        if let Some(end) = doc.folds.last_of(seg.line) {
            let r = fold_box(doc, &lay, seg.line);
            // red when a bracket with no partner is folded away inside
            let stray = outline.unmatched.iter().any(|&(n, _)| n > seg.line && n <= end);
            tp.rect_filled(r, 3.0, if stray { theme.error.gamma_multiply(0.25) } else { theme.line_highlight });
            tp.rect_stroke(r, 3.0, Stroke::new(1.0_f32, if stray { theme.error } else { theme.gutter_text }), StrokeKind::Inside);
            for k in -1..=1 {
                tp.circle_filled(r.center() + Vec2::new(k as f32 * 4.0, 0.0), 1.3, theme.gutter_text_active);
            }
        }
    }
    // brackets with no partner
    for &(l, c) in &outline.unmatched {
        if l >= first && l <= last && !doc.folds.is_hidden(l) {
            let min = lay.point(doc, Pos::new(l, c)) + Vec2::new(-0.5, 1.0);
            let r = Rect::from_min_size(min, Vec2::new(st.char_w + 1.0, st.line_h - 2.0));
            tp.rect_filled(r, 2.0, theme.error.gamma_multiply(0.25));
            tp.rect_stroke(r, 2.0, Stroke::new(1.0_f32, theme.error), StrokeKind::Inside);
        }
    }

    // where the primary caret is on screen (for the completion list)
    let pc = doc.primary().caret;
    let pc_row = doc.row_of(pc);
    st.caret_screen = (pc_row >= first_row && pc_row <= last_row && !doc.folds.is_hidden(pc.line)).then(|| lay.point(doc, pc) + Vec2::new(0.0, st.line_h));

    // bracket pair: the one next to the caret (match_brackets), otherwise the one the
    // caret is inside (match_brackets_content)
    if let Some((a, b)) = highlight_brackets(doc, p.caret, settings) {
        for q in [a, b].into_iter().filter(|q| !doc.folds.is_hidden(q.line)) {
            let at = lay.point(doc, q);
            let r = Rect::from_min_size(at + Vec2::new(-0.5, 1.0), Vec2::new(st.char_w + 1.0, st.line_h - 2.0));
            tp.rect_filled(r, 2.0, theme.bracket_fill);
            tp.line_segment([at + Vec2::new(0.0, st.line_h - 2.0), at + Vec2::new(st.char_w, st.line_h - 2.0)], Stroke::new(2.0_f32, theme.bracket));
        }
    }

    // carets (blinking)
    let now = ui.input(|i| i.time);
    let focused = response.has_focus() || st.force_caret;
    // blink: on for the system caret blink time, then off for the same time
    let blink_on = match (st.force_caret, st.blink_half) {
        (true, _) | (false, None) => true,
        (false, Some(h)) => ((now - st.last_activity) % (2.0 * h)) < h,
    };
    if focused && blink_on {
        // the text box (estimated as 3/4 of the font size, centred) grown by
        // caret_extra_top / caret_extra_bottom; width 1 px + caret_extra_width
        let (et, eb, ew) = settings.caret_extras();
        let glyph_h = settings.font_px() * 0.75;
        let width = 1.0 + ew;
        for s in &doc.sels {
            if s.caret.line < first || s.caret.line > last || doc.folds.is_hidden(s.caret.line) {
                continue;
            }
            let at = lay.point(doc, s.caret);
            let mid = at.y + st.line_h / 2.0;
            let top = (mid - glyph_h / 2.0 - et).max(at.y);
            let bottom = (mid + glyph_h / 2.0 + eb).min(at.y + st.line_h);
            tp.rect_filled(Rect::from_min_max(Pos2::new(at.x, top), Pos2::new(at.x + width, bottom)), 0.0, theme.caret);
        }
    }
    if focused {
        if let Some(h) = st.blink_half {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(h));
        }
    }

    // gutter
    let changes: Vec<crate::diff::Hunk> = doc.changes().to_vec();
    let gutter = Rect::from_min_size(rect.min, Vec2::new(gutter_w, rect.height()));
    painter.rect_filled(gutter, 0.0, theme.background);
    let small = FontId::monospace(settings.font_px() * 0.92);
    for seg in &shown {
        let l = seg.line;
        let y = lay.y_for_row(doc, seg.row);
        // added lines in green, edited ones in the accent colour, a red tick where lines were removed
        for h in &changes {
            let x = rect.left() + gutter_w - 6.0;
            if h.len > 0 && (h.start..h.start + h.len).contains(&l) {
                let color = if h.old_len == 0 { Color32::from_rgb(0x5c, 0xc8, 0x78) } else { theme.warm };
                painter.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::new(3.0, st.line_h)), 0.0, color);
            } else if h.len == 0 && h.start.min(doc.line_count() - 1) == l && seg.start == 0 {
                painter.rect_filled(Rect::from_min_size(Pos2::new(x - 2.0, y), Vec2::new(7.0, 2.0)), 0.0, theme.error);
            }
        }
        // the rest only on the first row of a wrapped line
        if seg.start != 0 {
            continue;
        }
        // the fold arrow: right when closed, down when open
        let closed = doc.folds.is_header(l);
        if closed || outline.region_at_header(l).is_some() {
            let c = Pos2::new(rect.left() + gutter_w - FOLD_ARROW_X, y + st.line_h / 2.0);
            let (points, color) = if closed {
                (vec![c + Vec2::new(-2.0, -4.0), c + Vec2::new(3.0, 0.0), c + Vec2::new(-2.0, 4.0)], theme.accent)
            } else {
                (vec![c + Vec2::new(-4.0, -2.0), c + Vec2::new(4.0, -2.0), c + Vec2::new(0.0, 3.0)], theme.gutter_text)
            };
            painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
        }
        if doc.bookmarks.contains(&l) {
            painter.circle_filled(Pos2::new(rect.left() + 9.0, y + st.line_h / 2.0), 3.5, theme.accent);
        }
        // the most serious Code Diagnostics problem on this line
        if let Some(sev) = doc.issues.iter().filter(|i| i.line == l).map(|i| i.severity).min_by_key(|s| *s as u8) {
            painter.circle_filled(Pos2::new(rect.left() + 19.0, y + st.line_h / 2.0), 3.5, issue_color(sev, theme));
        }
        if settings.show_line_numbers {
            let color = if settings.highlight_line_number && caret_lines.contains(&l) { theme.gutter_text_active } else { theme.gutter_text };
            painter.text(Pos2::new(rect.left() + gutter_w - 24.0, y + st.line_h / 2.0), Align2::RIGHT_CENTER, (l + 1).to_string(), small.clone(), color);
        }
    }

    if settings.show_minimap {
        draw_minimap(&painter, doc, st, &lay, theme, settings);
    }
    draw_scrollbar(&painter, doc, st, &lay, theme, settings);
    draw_hscrollbar(&painter, doc, st, &lay, theme);

    (response, menu_cmd)
}

pub fn issue_color(s: crate::diagnostics::Severity, theme: &Theme) -> Color32 {
    match s {
        crate::diagnostics::Severity::Error => theme.error,
        crate::diagnostics::Severity::Warning => Color32::from_rgb(0xe8, 0xb3, 0x39),
        crate::diagnostics::Severity::Info => Color32::from_rgb(0x5f, 0x9e, 0xe8),
    }
}

/// One laid-out line, coloured per character, with tabs expanded to spaces.
#[allow(clippy::too_many_arguments)]
fn line_job(doc: &Document, line: &[char], colors: &[Color32], base: usize, first_vis: usize, span: usize, font: &FontId, theme: &Theme) -> LayoutJob {
    let mut job = LayoutJob::default();
    // tab stops count from the start of the line, not of the row
    let mut vis = base;
    let mut run = String::new();
    let mut run_color = theme.foreground;
    let end_vis = first_vis + span;
    let fmt = |c: Color32| TextFormat { font_id: font.clone(), color: c, ..Default::default() };
    for (i, &ch) in line.iter().enumerate() {
        let width = if ch == '\t' { (vis / doc.tab_size + 1) * doc.tab_size - vis } else { 1 };
        for k in 0..width {
            let v = vis + k;
            if v < first_vis || v >= end_vis {
                continue;
            }
            let shown = if ch == '\t' { ' ' } else { ch };
            let c = colors.get(i).copied().unwrap_or(theme.foreground);
            if c != run_color && !run.is_empty() {
                job.append(&run, 0.0, fmt(run_color));
                run.clear();
            }
            run_color = c;
            run.push(shown);
        }
        vis += width;
        if vis >= end_vis {
            break;
        }
    }
    if !run.is_empty() {
        job.append(&run, 0.0, fmt(run_color));
    }
    if vis < first_vis {
        job.text.clear();
        job.sections.clear();
    }
    job
}

fn minimap_scroll(doc: &Document, st: &EditorState, settings: &Settings, h: f32) -> f32 {
    let total = doc.rows() as f32 * MINIMAP_LINE_H;
    if total <= h {
        return 0.0;
    }
    let max = max_scroll_y(doc, st, settings);
    let frac = if max <= 0.0 { 0.0 } else { doc.scroll_y / max };
    frac * (total - h)
}

fn draw_minimap(painter: &egui::Painter, doc: &mut Document, st: &mut EditorState, lay: &Layout, theme: &Theme, settings: &Settings) {
    let r = Rect::from_min_max(Pos2::new(lay.map_left, lay.rect.top()), Pos2::new(lay.map_left + MINIMAP_WIDTH, lay.rect.bottom()));
    let p = painter.with_clip_rect(r);
    p.rect_filled(r, 0.0, theme.background);
    let ms = minimap_scroll(doc, st, settings, r.height());
    let first = (ms / MINIMAP_LINE_H) as usize;
    let last = (first + (r.height() / MINIMAP_LINE_H) as usize + 1).min(doc.rows().saturating_sub(1));
    for row in first..=last {
        let seg = doc.segment(row);
        let l = seg.line;
        let full = doc.lines[l].clone();
        let line = &full[seg.start..seg.end];
        if line.is_empty() {
            continue;
        }
        let all = doc.line_colors(l, theme);
        let colors = all.get(seg.start..).unwrap_or(&[]);
        let y = r.top() + row as f32 * MINIMAP_LINE_H - ms;
        let mut i = 0;
        let mut vis = 0usize;
        while i < line.len() {
            if line[i].is_whitespace() {
                vis = if line[i] == '\t' { (vis / doc.tab_size + 1) * doc.tab_size } else { vis + 1 };
                i += 1;
                continue;
            }
            let c = colors.get(i).copied().unwrap_or(theme.foreground);
            let start_vis = vis;
            while i < line.len() && !line[i].is_whitespace() && colors.get(i).copied().unwrap_or(theme.foreground) == c {
                i += 1;
                vis += 1;
            }
            let x = r.left() + 4.0 + start_vis as f32 * MINIMAP_CHAR_W;
            if x > r.right() {
                break;
            }
            let w = (vis - start_vis) as f32 * MINIMAP_CHAR_W;
            p.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, MINIMAP_LINE_H - 0.6)), 0.0, c.gamma_multiply(0.75));
        }
    }
    let vy = r.top() + doc.scroll_y / st.line_h * MINIMAP_LINE_H - ms;
    let vh = (st.view_h / st.line_h) * MINIMAP_LINE_H;
    // the visible-area box only shows while the pointer is over the minimap
    if settings.always_show_minimap_viewport || st.hovered {
        p.rect_filled(Rect::from_min_size(Pos2::new(r.left(), vy), Vec2::new(MINIMAP_WIDTH, vh)), 0.0, theme.minimap_view);
    }
}

fn scroll_thumb(doc: &Document, st: &EditorState, settings: &Settings, h: f32) -> (f32, f32) {
    let visible = h / st.line_h;
    let content = (doc.rows() as f32 + visible) * st.line_h;
    let th = (h * h / content.max(h)).max(24.0);
    let max = max_scroll_y(doc, st, settings);
    let y = if max <= 0.0 { 0.0 } else { doc.scroll_y / max * (h - th) };
    (y, th)
}

/// The strip under the text, from the gutter to the minimap.
fn hscroll_track(st: &EditorState, lay: &Layout) -> Rect {
    Rect::from_min_max(Pos2::new(lay.rect.left() + lay.gutter_w, lay.rect.bottom() - HSCROLL_H), Pos2::new(lay.text_right, lay.rect.bottom()))
        .intersect(if st.max_x > 0.0 { lay.rect } else { Rect::NOTHING })
}

/// Where the sideways thumb starts in its track, and how long it is.
fn hscroll_thumb(doc: &Document, st: &EditorState, track: f32) -> (f32, f32) {
    let w = (track * st.view_w / (st.view_w + st.max_x)).max(32.0).min(track);
    let x = if st.max_x <= 0.0 { 0.0 } else { (doc.scroll_x / st.max_x).clamp(0.0, 1.0) * (track - w) };
    (x, w)
}

fn draw_hscrollbar(painter: &egui::Painter, doc: &Document, st: &EditorState, lay: &Layout, theme: &Theme) {
    if st.max_x <= 0.0 {
        return;
    }
    let r = hscroll_track(st, lay);
    painter.rect_filled(r, 0.0, theme.background);
    let (x, w) = hscroll_thumb(doc, st, r.width());
    let color = theme.gutter_text.gamma_multiply(if st.hscroll_drag.is_some() { 1.0 } else { 0.7 });
    painter.rect_filled(Rect::from_min_size(Pos2::new(r.left() + x, r.top() + 2.0), Vec2::new(w, HSCROLL_H - 4.0)), 4.0, color);
}

fn draw_scrollbar(painter: &egui::Painter, doc: &Document, st: &EditorState, lay: &Layout, theme: &Theme, settings: &Settings) {
    let r = Rect::from_min_max(Pos2::new(lay.rect.right() - SCROLLBAR_W, lay.rect.top()), lay.rect.max);
    painter.rect_filled(r, 0.0, theme.background);
    if max_scroll_y(doc, st, settings) <= 0.0 {
        return;
    }
    let (y, h) = scroll_thumb(doc, st, settings, r.height());
    painter.rect_filled(Rect::from_min_size(Pos2::new(r.left() + 2.0, r.top() + y), Vec2::new(SCROLLBAR_W - 4.0, h)), 3.0, theme.gutter_text.gamma_multiply(0.5));
    let total = doc.rows().max(1) as f32;
    for s in &doc.sels {
        let my = r.top() + doc.row_of(s.caret) as f32 / total * r.height();
        painter.rect_filled(Rect::from_min_size(Pos2::new(r.left(), my), Vec2::new(SCROLLBAR_W, 2.0)), 0.0, theme.accent);
    }
}

const OPENS: &str = "([{";
const CLOSES: &str = ")]}";

pub fn matching_bracket(doc: &Document, caret: Pos) -> Option<(Pos, Pos)> {
    let line = &doc.lines[caret.line];
    let is_br = |c: char| OPENS.contains(c) || CLOSES.contains(c);
    let at = if caret.col < line.len() && is_br(line[caret.col]) {
        caret
    } else if caret.col > 0 && is_br(line[caret.col - 1]) {
        Pos::new(caret.line, caret.col - 1)
    } else {
        return None;
    };
    let c = doc.lines[at.line][at.col];
    let forward = OPENS.contains(c);
    let (open, close) = if forward {
        (c, CLOSES.chars().nth(OPENS.find(c)?)?)
    } else {
        (OPENS.chars().nth(CLOSES.find(c)?)?, c)
    };
    let mut depth: i64 = 0;
    let (mut l, mut col) = (at.line as isize, at.col as isize);
    let mut budget = 300_000;
    while budget > 0 {
        budget -= 1;
        let s = &doc.lines[l as usize];
        if col >= 0 && (col as usize) < s.len() {
            let ch = s[col as usize];
            if ch == open {
                depth += if forward { 1 } else { -1 };
            } else if ch == close {
                depth += if forward { -1 } else { 1 };
            }
            if depth == 0 {
                return Some((at, Pos::new(l as usize, col as usize)));
            }
        }
        if forward {
            col += 1;
            if col as usize >= s.len() {
                l += 1;
                col = 0;
                if l as usize >= doc.line_count() {
                    return None;
                }
                if doc.lines[l as usize].is_empty() {
                    col = -1;
                }
            }
        } else {
            col -= 1;
            if col < 0 {
                l -= 1;
                if l < 0 {
                    return None;
                }
                col = doc.lines[l as usize].len() as isize - 1;
            }
        }
    }
    None
}

// ======================================================================== mouse

/// Distance of the fold arrow's centre from the gutter's right edge.
const FOLD_ARROW_X: f32 = 15.0;

/// Where the "…" box of a folded line sits.
fn fold_box(doc: &Document, lay: &Layout, line: usize) -> Rect {
    let at = lay.point(doc, Pos::new(line, doc.line_len(line))) + Vec2::new(lay.char_w, 2.0);
    Rect::from_min_size(at, Vec2::new(20.0, lay.line_h - 4.0))
}

fn word_sel(doc: &Document, p: Pos) -> Sel {
    let (a, b) = doc.word_at(p.line, p.col);
    Sel::new(Pos::new(p.line, a), Pos::new(p.line, b))
}

fn line_sel(doc: &Document, line: usize) -> Sel {
    if line + 1 < doc.line_count() {
        Sel::new(Pos::new(line, 0), Pos::new(line + 1, 0))
    } else {
        Sel::new(Pos::new(line, 0), Pos::new(line, doc.line_len(line)))
    }
}

fn handle_mouse(ui: &egui::Ui, resp: &egui::Response, doc: &mut Document, st: &mut EditorState, settings: &Settings, lay: &Layout) {
    let (mods, time, zoom, scroll, primary_down, primary_pressed, pointer) = ui.input(|i| {
        (i.modifiers, i.time, i.zoom_delta(), i.smooth_scroll_delta, i.pointer.primary_down(), i.pointer.primary_pressed(), i.pointer.interact_pos())
    });
    let _ = zoom; // zoom is handled by the app (it changes the font for every tab)

    if resp.hovered() && (scroll.x != 0.0 || scroll.y != 0.0) {
        doc.scroll_y -= scroll.y;
        doc.scroll_x = (doc.scroll_x - scroll.x).max(0.0);
    }

    let Some(pt) = pointer else { return };
    let in_scrollbar = pt.x >= lay.rect.right() - SCROLLBAR_W;
    let in_map = settings.show_minimap && pt.x >= lay.map_left && !in_scrollbar;

    let track = hscroll_track(st, lay);
    let in_hscroll = st.max_x > 0.0 && track.contains(pt);

    if resp.hovered() {
        let icon = if in_map || in_scrollbar || in_hscroll || pt.x < lay.rect.left() + lay.gutter_w { egui::CursorIcon::Default } else { egui::CursorIcon::Text };
        ui.ctx().set_cursor_icon(icon);
    }

    if primary_pressed && resp.hovered() {
        resp.request_focus();
        st.last_activity = time;
        if in_scrollbar {
            let (ty, th) = scroll_thumb(doc, st, settings, lay.rect.height());
            let y = pt.y - lay.rect.top();
            st.scrollbar_drag = Some(if y >= ty && y <= ty + th { y - ty } else { th / 2.0 });
        } else if in_map {
            st.minimap_drag = true;
        } else if in_hscroll {
            // grab the thumb where it was pressed, or jump its middle to the pointer
            let (tx, tw) = hscroll_thumb(doc, st, track.width());
            let x = pt.x - track.left();
            st.hscroll_drag = Some(if x >= tx && x <= tx + tw { x - tx } else { tw / 2.0 });
        } else {
            let near = (pt - st.last_click_pos).length() < 5.0;
            st.click_count = if time - st.last_click < 0.4 && near { st.click_count % 3 + 1 } else { 1 };
            st.last_click = time;
            st.last_click_pos = pt;
            let pos = lay.pos_at(doc, pt);
            let in_gutter = pt.x < lay.rect.left() + lay.gutter_w;
            // the fold arrow, or the box standing for folded lines
            let on_arrow = (pt.x - (lay.rect.left() + lay.gutter_w - FOLD_ARROW_X)).abs() <= 7.0;
            let on_box = doc.folds.is_header(pos.line) && fold_box(doc, lay, pos.line).contains(pt);
            let below = pt.y - lay.rect.top() + doc.scroll_y >= doc.rows() as f32 * lay.line_h;
            if !below && (on_box || (on_arrow && (doc.folds.is_header(pos.line) || doc.outline().region_at_header(pos.line).is_some()))) {
                doc.toggle_fold(pos.line);
                st.click_count = 0;
            } else if mods.alt {
                st.box_anchor = Some((pos, lay.vis_at(doc, pt)));
                doc.set_sels(vec![Sel::at(pos)]);
            } else {
                let count = if in_gutter { 3 } else { st.click_count };
                let sel = match count {
                    2 => word_sel(doc, pos),
                    3 => line_sel(doc, pos.line),
                    _ => Sel::at(pos),
                };
                st.drag_unit = count;
                st.drag_origin = sel;
                if mods.shift && count == 1 {
                    let mut sels = doc.sels.clone();
                    let last = sels.last_mut().expect("one selection");
                    last.caret = pos;
                    st.drag_origin = Sel::at(last.anchor);
                    doc.set_sels(sels);
                } else if mods.command {
                    let mut sels = doc.sels.clone();
                    sels.push(sel);
                    doc.set_sels(sels);
                } else {
                    doc.set_sels(vec![sel]);
                }
                st.dragging = true;
            }
            doc.break_undo_group();
        }
    }

    if !primary_down {
        st.dragging = false;
        st.box_anchor = None;
        st.minimap_drag = false;
        st.scrollbar_drag = None;
        st.hscroll_drag = None;
        return;
    }

    if let Some(grab) = st.scrollbar_drag {
        let (_, th) = scroll_thumb(doc, st, settings, lay.rect.height());
        let frac = ((pt.y - lay.rect.top() - grab) / (lay.rect.height() - th).max(1.0)).clamp(0.0, 1.0);
        doc.scroll_y = frac * max_scroll_y(doc, st, settings);
        return;
    }
    if let Some(grab) = st.hscroll_drag {
        let (_, tw) = hscroll_thumb(doc, st, track.width());
        let frac = ((pt.x - track.left() - grab) / (track.width() - tw).max(1.0)).clamp(0.0, 1.0);
        doc.scroll_x = frac * st.max_x;
        return;
    }
    if st.minimap_drag {
        let ms = minimap_scroll(doc, st, settings, lay.rect.height());
        let line = (pt.y - lay.rect.top() + ms) / MINIMAP_LINE_H;
        doc.scroll_y = (line * st.line_h - lay.rect.height() / 2.0).clamp(0.0, max_scroll_y(doc, st, settings));
        return;
    }
    if let Some((anchor, anchor_vis)) = st.box_anchor {
        let pos = lay.pos_at(doc, pt);
        let vis = lay.vis_at(doc, pt);
        let (l0, l1) = (anchor.line.min(pos.line), anchor.line.max(pos.line));
        let sels = (l0..=l1)
            .map(|l| Sel::new(Pos::new(l, doc.col_from_visual(l, anchor_vis)), Pos::new(l, doc.col_from_visual(l, vis))))
            .collect();
        doc.set_sels(sels);
        st.last_activity = time;
        return;
    }
    if st.dragging && resp.dragged() {
        if pt.y < lay.rect.top() {
            doc.scroll_y -= st.line_h;
        } else if pt.y > lay.rect.bottom() {
            doc.scroll_y += st.line_h;
        }
        // selecting past either side scrolls that way
        if st.max_x > 0.0 && pt.x > lay.text_right {
            doc.scroll_x = (doc.scroll_x + 2.0 * st.char_w).min(st.max_x);
        } else if pt.x < lay.text_left && doc.scroll_x > 0.0 {
            doc.scroll_x = (doc.scroll_x - 2.0 * st.char_w).max(0.0);
        }
        let clamped = Pos2::new(pt.x, pt.y.clamp(lay.rect.top(), lay.rect.bottom() - 1.0));
        let p = lay.pos_at(doc, clamped);
        let unit = match st.drag_unit {
            2 => word_sel(doc, p),
            3 => line_sel(doc, p.line),
            _ => Sel::at(p),
        };
        let o = st.drag_origin;
        let result = if p < o.start() { Sel::new(o.end(), unit.start()) } else { Sel::new(o.start(), unit.end().max(o.end())) };
        let mut sels = doc.sels.clone();
        *sels.last_mut().expect("one selection") = result;
        doc.set_sels(sels);
        st.last_activity = time;
    }
}

// ======================================================================== keyboard

pub enum KeyResult {
    Ignored,
    Moved,
    Edited,
}

/// Handles one editing key. Returns what happened so the caller can scroll and redraw.
pub fn handle_key(doc: &mut Document, settings: &Settings, st: &EditorState, key: Key, m: Modifiers) -> KeyResult {
    use KeyResult::*;
    let ctrl = m.command;
    let shift = m.shift;
    let alt = m.alt;
    let page = ((st.view_h / st.line_h) as isize - 1).max(1);
    match (key, ctrl, shift, alt) {
        (Key::ArrowLeft, false, _, false) => move_by(doc, |d, p| d.left(p), shift, -1),
        (Key::ArrowRight, false, _, false) => move_by(doc, |d, p| d.right(p), shift, 1),
        (Key::ArrowLeft, true, _, false) => move_by(doc, |d, p| d.word_left(p), shift, 0),
        (Key::ArrowRight, true, _, false) => move_by(doc, |d, p| d.word_right(p), shift, 0),
        (Key::ArrowUp, false, _, false) => move_vertical(doc, -1, shift, settings.move_to_limit_on_up_down),
        (Key::ArrowDown, false, _, false) => move_vertical(doc, 1, shift, settings.move_to_limit_on_up_down),
        (Key::ArrowUp, true, false, true) => {
            doc.add_caret_vertical(-1);
            Moved
        }
        (Key::ArrowDown, true, false, true) => {
            doc.add_caret_vertical(1);
            Moved
        }
        (Key::ArrowUp, true, true, false) => {
            doc.move_lines(-1);
            Edited
        }
        (Key::ArrowDown, true, true, false) => {
            doc.move_lines(1);
            Edited
        }
        (Key::ArrowUp, true, false, false) => {
            doc.scroll_y = (doc.scroll_y - st.line_h).max(0.0);
            Ignored
        }
        (Key::ArrowDown, true, false, false) => {
            doc.scroll_y += st.line_h;
            Ignored
        }
        (Key::PageUp, false, _, false) => {
            doc.scroll_y = (doc.scroll_y - page as f32 * st.line_h).max(0.0);
            move_vertical(doc, -page, shift, true)
        }
        (Key::PageDown, false, _, false) => {
            doc.scroll_y += page as f32 * st.line_h;
            move_vertical(doc, page, shift, true)
        }
        (Key::Home, false, _, false) => move_by(doc, smart_home, shift, 0),
        (Key::End, false, _, false) => move_by(doc, |d, p| Pos::new(p.line, d.line_len(p.line)), shift, 0),
        (Key::Home, true, _, false) => move_by(doc, |_, _| Pos::default(), shift, 0),
        (Key::End, true, _, false) => move_by(doc, |d, _| d.doc_end(), shift, 0),
        (Key::Backspace, false, _, false) => {
            backspace(doc, settings);
            Edited
        }
        (Key::Backspace, true, false, false) => {
            delete_by(doc, |d, p| d.word_left(p));
            Edited
        }
        (Key::Delete, false, false, false) => {
            delete_by(doc, |d, p| d.right(p));
            Edited
        }
        (Key::Delete, true, false, false) => {
            delete_by(doc, |d, p| d.word_right(p));
            Edited
        }
        (Key::Enter, false, _, false) => {
            newline(doc, settings);
            Edited
        }
        (Key::Enter, true, false, false) => {
            insert_line_around(doc, true);
            Edited
        }
        (Key::Enter, true, true, false) => {
            insert_line_around(doc, false);
            Edited
        }
        (Key::Tab, false, false, false) => {
            tab(doc);
            Edited
        }
        (Key::Tab, false, true, false) => {
            outdent(doc);
            Edited
        }
        (Key::CloseBracket, true, false, false) => {
            indent(doc);
            Edited
        }
        (Key::OpenBracket, true, false, false) => {
            outdent(doc);
            Edited
        }
        (Key::Escape, false, false, false) => {
            let c = doc.primary().caret;
            doc.set_sels(vec![Sel::at(c)]);
            Moved
        }
        _ => Ignored,
    }
}

fn smart_home(doc: &Document, p: Pos) -> Pos {
    let first = doc.lines[p.line].iter().take_while(|c| **c == ' ' || **c == '\t').count();
    Pos::new(p.line, if p.col == first { 0 } else { first })
}

fn move_by(doc: &mut Document, f: impl Fn(&Document, Pos) -> Pos, extend: bool, collapse: i8) -> KeyResult {
    let sels = doc
        .sels
        .iter()
        .map(|s| {
            if !extend && !s.is_empty() && collapse != 0 {
                return Sel::at(if collapse < 0 { s.start() } else { s.end() });
            }
            let c = f(doc, s.caret);
            if extend {
                Sel::new(s.anchor, c)
            } else {
                Sel::at(c)
            }
        })
        .collect();
    doc.set_sels(sels);
    doc.break_undo_group();
    KeyResult::Moved
}

/// `to_limit` false (the original's default `move_to_limit_on_up_down`) keeps the caret
/// where it is when Up/Down would leave the first/last line.
fn move_vertical(doc: &mut Document, lines: isize, extend: bool, to_limit: bool) -> KeyResult {
    doc.refresh_rows();
    let sels = doc
        .sels
        .iter()
        .map(|s| {
            let want = s.want_col.unwrap_or_else(|| doc.row_col(s.caret));
            let row = doc.row_of(s.caret) as isize + lines;
            let c = if row < 0 {
                if to_limit { Pos::default() } else { s.caret }
            } else if row as usize >= doc.rows() {
                if to_limit { doc.doc_end() } else { s.caret }
            } else {
                doc.pos_on_row(row as usize, want)
            };
            let mut ns = if extend { Sel::new(s.anchor, c) } else { Sel::at(c) };
            ns.want_col = Some(want);
            ns
        })
        .collect();
    doc.set_sels(sels);
    doc.break_undo_group();
    KeyResult::Moved
}

// ======================================================================== edit commands

const PAIR_OPEN: &str = "([{\"'`";
const PAIR_CLOSE: &str = ")]}\"'`";

fn next_char(doc: &Document, p: Pos) -> Option<char> {
    doc.lines[p.line].get(p.col).copied()
}

fn prev_char(doc: &Document, p: Pos) -> Option<char> {
    if p.col > 0 {
        doc.lines[p.line].get(p.col - 1).copied()
    } else {
        None
    }
}

fn can_auto_close(doc: &Document, p: Pos, ch: char) -> bool {
    let next_ok = match next_char(doc, p) {
        None => true,
        Some(n) => n.is_whitespace() || ")]};,".contains(n),
    };
    if !next_ok {
        return false;
    }
    if "\"'`".contains(ch) {
        if let Some(prev) = prev_char(doc, p) {
            if prev.is_alphanumeric() || prev == ch {
                return false;
            }
        }
        let lang = doc.language();
        if ch == '`' && !lang.quotes.contains('`') {
            return false;
        }
        if ch == '\'' && (lang.mode == Mode::Plain || lang.mode == Mode::Markdown || lang.name == "Rust") {
            return false;
        }
    }
    true
}

pub fn type_char(doc: &mut Document, settings: &Settings, ch: char) {
    if settings.auto_match_enabled {
        let pi = PAIR_OPEN.find(ch);
        let ci = PAIR_CLOSE.find(ch);
        let any_sel = doc.sels.iter().any(|s| !s.is_empty());
        if let Some(pi) = pi {
            let close = PAIR_CLOSE.chars().nth(pi).unwrap_or(ch);
            if any_sel {
                // wrap each selection, keeping it selected
                let sels_before = doc.sels.clone();
                doc.edit_each("wrap", |d, s| Some(Edit::new(s.start(), s.end(), format!("{ch}{}{close}", d.sel_text(s)))));
                let _ = sels_before;
                return;
            }
        }
        if let Some(_ci) = ci {
            if doc.sels.iter().all(|s| s.is_empty() && next_char(doc, s.caret) == Some(ch)) && (")]}".contains(ch) || "\"'`".contains(ch)) {
                move_by(doc, |_, p| Pos::new(p.line, p.col + 1), false, 0);
                return;
            }
        }
        if let Some(pi) = pi {
            let close = PAIR_CLOSE.chars().nth(pi).unwrap_or(ch);
            if doc.sels.iter().all(|s| s.is_empty() && can_auto_close(doc, s.caret, ch)) {
                doc.edit_each("type", |_, s| Some(Edit::new(s.caret, s.caret, format!("{ch}{close}")).with_caret(Pos::new(s.caret.line, s.caret.col + 1))));
                return;
            }
        }
    }
    let text = ch.to_string();
    doc.edit_each("type", |_, s| Some(Edit::new(s.start(), s.end(), text.clone())));
}

pub fn insert_text(doc: &mut Document, text: &str) {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    doc.edit_each("paste", |_, s| Some(Edit::new(s.start(), s.end(), text.clone())));
    doc.break_undo_group();
}

pub fn backspace(doc: &mut Document, settings: &Settings) {
    doc.edit_each("delete", |d, s| {
        if !s.is_empty() {
            return Some(Edit::new(s.start(), s.end(), ""));
        }
        let c = s.caret;
        if c.col == 0 {
            return if c.line == 0 { None } else { Some(Edit::new(d.left(c), c, "")) };
        }
        let line = &d.lines[c.line];
        if settings.auto_match_enabled {
            if let Some(pi) = PAIR_OPEN.find(line[c.col - 1]) {
                if line.get(c.col).copied() == PAIR_CLOSE.chars().nth(pi) {
                    return Some(Edit::new(Pos::new(c.line, c.col - 1), Pos::new(c.line, c.col + 1), ""));
                }
            }
        }
        if d.use_spaces && line[..c.col].iter().all(|ch| *ch == ' ') {
            let back = (c.col - 1) % d.tab_size + 1;
            return Some(Edit::new(Pos::new(c.line, c.col - back), c, ""));
        }
        Some(Edit::new(Pos::new(c.line, c.col - 1), c, ""))
    });
}

pub fn delete_by(doc: &mut Document, f: impl Fn(&Document, Pos) -> Pos) {
    doc.edit_each("delete", |d, s| if s.is_empty() { Some(Edit::new(s.caret, f(d, s.caret), "")) } else { Some(Edit::new(s.start(), s.end(), "")) });
}

pub fn newline(doc: &mut Document, settings: &Settings) {
    doc.edit_each("newline", |d, s| {
        let line = &d.lines[s.start().line];
        let mut indent = if settings.auto_indent { Document::leading_ws(line) } else { String::new() };
        if indent.chars().count() > s.start().col {
            indent = indent.chars().take(s.start().col).collect();
        }
        let before: String = line[..s.start().col].iter().collect();
        let before = before.trim_end();
        let last = before.chars().last();
        let lang = d.language();
        let markup_open = lang.mode == Mode::Markup && before.ends_with('>') && !before.ends_with("/>") && !before.trim_start().starts_with("</");
        let opens = settings.auto_indent && (matches!(last, Some('{' | '[' | '(')) || (last == Some(':') && lang.name == "Python") || markup_open);
        if !opens {
            return Some(Edit::new(s.start(), s.end(), format!("\n{indent}")));
        }
        let inner = format!("{indent}{}", d.indent_unit());
        let next = next_char(d, s.end());
        if matches!(next, Some('}' | ']' | ')')) || (lang.mode == Mode::Markup && next == Some('<')) {
            let caret = Pos::new(s.start().line + 1, inner.chars().count());
            return Some(Edit::new(s.start(), s.end(), format!("\n{inner}\n{indent}")).with_caret(caret));
        }
        Some(Edit::new(s.start(), s.end(), format!("\n{inner}")))
    });
    doc.break_undo_group();
}

pub fn insert_line_around(doc: &mut Document, after: bool) {
    doc.edit_each("newline", |d, s| {
        let l = s.caret.line;
        let indent = Document::leading_ws(&d.lines[l]);
        if after {
            let end = Pos::new(l, d.line_len(l));
            Some(Edit::new(end, end, format!("\n{indent}")))
        } else {
            let start = Pos::new(l, 0);
            let n = indent.chars().count();
            Some(Edit::new(start, start, format!("{indent}\n")).with_caret(Pos::new(l, n)))
        }
    });
}

pub fn tab(doc: &mut Document) {
    if doc.sels.iter().any(|s| s.start().line != s.end().line) {
        indent(doc);
        return;
    }
    doc.edit_each("type", |d, s| {
        let unit = if d.use_spaces { " ".repeat(d.tab_size - d.visual_col(s.start().line, s.start().col) % d.tab_size) } else { "\t".into() };
        Some(Edit::new(s.start(), s.end(), unit))
    });
}

pub fn indent(doc: &mut Document) {
    let multi = doc.sels.iter().any(|s| s.start().line != s.end().line);
    doc.edit_lines("indent", |d, _, s| {
        if s.is_empty() && multi {
            None
        } else {
            Some(format!("{}{}", d.indent_unit(), s.iter().collect::<String>()))
        }
    });
}

pub fn outdent(doc: &mut Document) {
    doc.edit_lines("outdent", |d, _, s| {
        if s.first() == Some(&'\t') {
            return Some(s[1..].iter().collect());
        }
        let n = s.iter().take(d.tab_size).take_while(|c| **c == ' ').count();
        Some(s[n..].iter().collect())
    });
}

/// Comment marks for a buffer: from package preferences when they give some,
/// otherwise from the language table.
pub struct CommentMarks {
    pub line: Option<String>,
    pub block: Option<(String, String)>,
}

impl CommentMarks {
    pub fn for_doc(doc: &Document, from_packages: (Option<String>, Option<(String, String)>)) -> CommentMarks {
        let lang = doc.language();
        let (pl, pb) = from_packages;
        if pl.is_some() || pb.is_some() {
            return CommentMarks { line: pl, block: pb.or_else(|| lang.block.map(|(a, b)| (a.to_string(), b.to_string()))) };
        }
        let mut line = lang.line_comment.map(str::to_string);
        let block = lang.block.map(|(a, b)| (a.to_string(), b.to_string()));
        if line.is_none() && block.is_none() && doc.scope().starts_with("source.") {
            line = Some("//".into());
        }
        CommentMarks { line, block }
    }
}

pub fn toggle_comment(doc: &mut Document, marks: &CommentMarks) {
    let lc = match (&marks.line, &marks.block) {
        (Some(lc), _) => lc.clone(),
        (None, Some(_)) => return toggle_block_comment(doc, marks),
        (None, None) => "#".to_string(),
    };
    let lc = lc.as_str();
    let lines: Vec<usize> = doc.selected_lines().into_iter().filter(|&l| doc.lines[l].iter().any(|c| !c.is_whitespace())).collect();
    if lines.is_empty() {
        return;
    }
    let lc_chars: Vec<char> = lc.chars().collect();
    let commented = |s: &[char]| {
        let t: Vec<char> = s.iter().copied().skip_while(|c| c.is_whitespace()).collect();
        t.starts_with(&lc_chars)
    };
    let all = lines.iter().all(|&l| commented(&doc.lines[l]));
    let min_indent = lines.iter().map(|&l| Document::leading_ws(&doc.lines[l]).chars().count()).min().unwrap_or(0);
    doc.edit_lines("comment", |_, _, s| {
        if s.iter().all(|c| c.is_whitespace()) {
            return None;
        }
        let mut v: Vec<char> = s.to_vec();
        if all {
            let i = (0..v.len()).find(|&i| v[i..].starts_with(&lc_chars))?;
            let mut len = lc_chars.len();
            if v.get(i + len) == Some(&' ') {
                len += 1;
            }
            v.drain(i..i + len);
        } else {
            let at = min_indent.min(v.len());
            let mut ins = lc_chars.clone();
            ins.push(' ');
            v.splice(at..at, ins);
        }
        Some(v.into_iter().collect())
    });
}

pub fn toggle_block_comment(doc: &mut Document, marks: &CommentMarks) {
    let Some((bs, be)) = marks.block.clone() else { return };
    let (bs, be) = (bs.as_str(), be.as_str());
    let lines = doc.selected_lines();
    let (l0, l1) = (lines[0], *lines.last().unwrap_or(&lines[0]));
    let first = doc.line_string(l0);
    let last = doc.line_string(l1);
    doc.push_undo("comment", true);
    if first.trim_start().starts_with(bs) && last.trim_end().ends_with(be) {
        let e = last.rfind(be).map(|b| last[..b].chars().count()).unwrap_or(0);
        let mut e0 = e;
        if e0 > 0 && last.chars().nth(e0 - 1) == Some(' ') {
            e0 -= 1;
        }
        doc.replace(Pos::new(l1, e0), Pos::new(l1, e + be.chars().count()), "");
        let f = doc.line_string(l0);
        let st = f.find(bs).map(|b| f[..b].chars().count()).unwrap_or(0);
        let mut len = bs.chars().count();
        if f.chars().nth(st + len) == Some(' ') {
            len += 1;
        }
        doc.replace(Pos::new(l0, st), Pos::new(l0, st + len), "");
    } else {
        let end = doc.line_len(l1);
        doc.replace(Pos::new(l1, end), Pos::new(l1, end), &format!(" {be}"));
        let ind = Document::leading_ws(&doc.lines[l0]).chars().count();
        doc.replace(Pos::new(l0, ind), Pos::new(l0, ind), &format!("{bs} "));
    }
    doc.normalize();
}

pub fn duplicate_line(doc: &mut Document) {
    doc.edit_each("duplicate", |d, s| {
        if !s.is_empty() {
            let t = d.sel_text(s);
            return Some(Edit::new(s.end(), s.end(), t));
        }
        let l = s.caret.line;
        let end = Pos::new(l, d.line_len(l));
        Some(Edit::new(end, end, format!("\n{}", d.line_string(l))).with_caret(Pos::new(l + 1, s.caret.col)))
    });
}

pub fn delete_line(doc: &mut Document) {
    let mut lines = doc.selected_lines();
    lines.reverse();
    doc.push_undo("deleteline", true);
    let caret_col = doc.primary().caret.col;
    let mut caret_line = *lines.last().unwrap_or(&0);
    for l in lines {
        if doc.line_count() == 1 {
            let n = doc.line_len(0);
            doc.replace(Pos::new(0, 0), Pos::new(0, n), "");
        } else if l + 1 < doc.line_count() {
            doc.replace(Pos::new(l, 0), Pos::new(l + 1, 0), "");
        } else {
            let prev = doc.line_len(l - 1);
            let n = doc.line_len(l);
            doc.replace(Pos::new(l - 1, prev), Pos::new(l, n), "");
        }
    }
    caret_line = caret_line.min(doc.line_count() - 1);
    let col = caret_col.min(doc.line_len(caret_line));
    doc.set_sels(vec![Sel::at(Pos::new(caret_line, col))]);
}

pub fn join_lines(doc: &mut Document) {
    doc.edit_each("join", |d, s| {
        let l0 = s.start().line;
        let l1 = s.end().line.max(l0 + 1);
        if l1 >= d.line_count() {
            return None;
        }
        let head = d.line_string(l0).trim_end().to_string();
        let mut out = head.clone();
        for l in l0 + 1..=l1 {
            let t = d.line_string(l);
            let t = t.trim();
            if !t.is_empty() {
                out.push(' ');
                out.push_str(t);
            }
        }
        let n = d.line_len(l1);
        Some(Edit::new(Pos::new(l0, 0), Pos::new(l1, n), out).with_caret(Pos::new(l0, head.chars().count())))
    });
}

pub fn change_case(doc: &mut Document, f: fn(&str) -> String) {
    doc.edit_each("case", |d, s| {
        let sel = if s.is_empty() {
            let (a, b) = d.word_at(s.caret.line, s.caret.col);
            Sel::new(Pos::new(s.caret.line, a), Pos::new(s.caret.line, b))
        } else {
            *s
        };
        Some(Edit::new(sel.start(), sel.end(), f(&d.sel_text(&sel))))
    });
}

pub fn title_case(s: &str) -> String {
    let mut out = String::new();
    let mut start = true;
    for c in s.chars() {
        if c.is_alphanumeric() {
            if start {
                out.extend(c.to_uppercase());
            } else {
                out.extend(c.to_lowercase());
            }
            start = false;
        } else {
            out.push(c);
            start = true;
        }
    }
    out
}

pub fn trim_trailing(doc: &mut Document) {
    doc.push_undo("trim", true);
    for l in 0..doc.line_count() {
        let n = doc.line_len(l);
        let keep = n - doc.lines[l].iter().rev().take_while(|c| **c == ' ' || **c == '\t').count();
        if keep != n {
            doc.replace(Pos::new(l, keep), Pos::new(l, n), "");
        }
    }
    doc.normalize();
}

pub fn convert_indentation(doc: &mut Document, to_spaces: bool) {
    doc.push_undo("indentation", true);
    for l in 0..doc.line_count() {
        let lead = Document::leading_ws(&doc.lines[l]);
        if lead.is_empty() {
            continue;
        }
        let w = doc.indent_width(&doc.lines[l]);
        let new = if to_spaces { " ".repeat(w) } else { format!("{}{}", "\t".repeat(w / doc.tab_size), " ".repeat(w % doc.tab_size)) };
        if new != lead {
            doc.replace(Pos::new(l, 0), Pos::new(l, lead.chars().count()), &new);
        }
    }
    doc.use_spaces = to_spaces;
    doc.normalize();
}

/// The innermost bracket pair around a position: (opening bracket, closing bracket).
pub fn enclosing_brackets(doc: &Document, p: Pos) -> Option<(Pos, Pos)> {
    let mut depth = 0i32;
    let (mut line, mut col) = (p.line as isize, p.col as isize - 1);
    let mut budget = 300_000;
    while budget > 0 {
        budget -= 1;
        if col < 0 {
            line -= 1;
            if line < 0 {
                return None;
            }
            col = doc.line_len(line as usize) as isize - 1;
            continue;
        }
        let ch = doc.lines[line as usize][col as usize];
        if CLOSES.contains(ch) {
            depth += 1;
        } else if OPENS.contains(ch) {
            if depth == 0 {
                let open = Pos::new(line as usize, col as usize);
                let (_, close) = matching_bracket(doc, open)?;
                return (close >= p).then_some((open, close));
            }
            depth -= 1;
        }
        col -= 1;
    }
    None
}

/// Which bracket pair to highlight for the caret, following the match_brackets settings.
pub fn highlight_brackets(doc: &Document, caret: Pos, s: &Settings) -> Option<(Pos, Pos)> {
    if !s.match_brackets {
        return None;
    }
    let allowed = |p: Pos| match doc.lines[p.line].get(p.col) {
        Some('[' | ']') => s.match_brackets_square,
        Some('{' | '}') => s.match_brackets_braces,
        Some(_) => true,
        None => false,
    };
    if let Some((a, b)) = matching_bracket(doc, caret) {
        if allowed(a) {
            return Some((a, b));
        }
    }
    if s.match_brackets_content {
        if let Some((a, b)) = enclosing_brackets(doc, caret) {
            if allowed(a) {
                return Some((a, b));
            }
        }
    }
    None
}

/// Ctrl+M: next to a bracket, jump to its partner (and back again); inside a pair,
/// jump to its closing bracket.
pub fn jump_to_bracket(doc: &mut Document) {
    let c = doc.primary().caret;
    let target = if let Some((a, b)) = matching_bracket(doc, c) {
        if b > a {
            Pos::new(b.line, b.col + 1)
        } else {
            b
        }
    } else if let Some((_, close)) = enclosing_brackets(doc, c) {
        close
    } else {
        return;
    };
    doc.set_sels(vec![Sel::at(target)]);
}

/// Ctrl+Shift+M: select what's inside the brackets around the selection; again to take
/// the brackets too; again for the next pair out.
pub fn select_inside_brackets(doc: &mut Document) {
    let s = doc.primary();
    let (start, end) = (s.start(), s.end());
    let Some((open, close)) = enclosing_brackets(doc, start) else { return };
    let inner = (Pos::new(open.line, open.col + 1), close);
    let sel = if (start, end) == inner { Sel::new(open, Pos::new(close.line, close.col + 1)) } else { Sel::new(inner.0, inner.1) };
    doc.set_sels(vec![sel]);
}

/// Copy: the selections, or whole lines when nothing is selected and
/// `copy_with_empty_selection` is on (on by default).
/// Returns None when there is nothing to copy.
pub fn copy_text(doc: &mut Document, whole_lines: bool) -> Option<String> {
    if doc.sels.iter().all(|s| s.is_empty()) {
        if !whole_lines {
            return None;
        }
        let mut text = doc.sels.iter().map(|s| doc.line_string(s.caret.line)).collect::<Vec<_>>().join("\n");
        text.push('\n');
        doc.line_copy = Some(text.clone());
        Some(text)
    } else {
        doc.line_copy = None;
        Some(doc.sels.iter().filter(|s| !s.is_empty()).map(|s| doc.sel_text(s)).collect::<Vec<_>>().join("\n"))
    }
}

pub fn cut_text(doc: &mut Document, whole_lines: bool) -> Option<String> {
    let text = copy_text(doc, whole_lines)?;
    if doc.sels.iter().all(|s| s.is_empty()) {
        delete_line(doc);
    } else {
        doc.edit_each("cut", |_, s| Some(Edit::new(s.start(), s.end(), "")));
        doc.break_undo_group();
    }
    Some(text)
}

pub fn paste_text(doc: &mut Document, text: &str) {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    if text.is_empty() {
        return;
    }
    let n = doc.sels.len();
    // whole-line paste goes above the caret line
    if doc.line_copy.as_deref() == Some(text.as_str()) && doc.sels.iter().all(|s| s.is_empty()) {
        let parts: Vec<String> = text.trim_end_matches('\n').split('\n').map(String::from).collect();
        let per = parts.len() == n && n > 1;
        let mut order: Vec<Pos> = doc.sels.iter().map(|s| s.start()).collect();
        order.sort();
        doc.edit_each("paste", |_, s| {
            let start = Pos::new(s.caret.line, 0);
            let line = if per { format!("{}\n", parts[order.iter().position(|p| *p == s.start()).unwrap_or(0)]) } else { text.clone() };
            let added = line.matches('\n').count();
            Some(Edit::new(start, start, line).with_caret(Pos::new(s.caret.line + added, s.caret.col)))
        });
        doc.break_undo_group();
        return;
    }
    let pieces: Vec<&str> = text.split('\n').collect();
    if n > 1 && pieces.len() == n {
        let mut order: Vec<Pos> = doc.sels.iter().map(|s| s.start()).collect();
        order.sort();
        doc.edit_each("paste", |_, s| {
            let k = order.iter().position(|p| *p == s.start()).unwrap_or(0);
            Some(Edit::new(s.start(), s.end(), pieces[k]))
        });
        doc.break_undo_group();
        return;
    }
    insert_text(doc, &text);
}


#[cfg(test)]
mod tests {
    use super::*;

    fn doc(text: &str) -> Document {
        Document::from_text(text, "Plain Text")
    }

    #[test]
    fn brackets_around_the_caret() {
        let d = doc("fn a() {\n    let v = [1, 2];\n}");
        // inside [ ]: the square pair
        assert_eq!(enclosing_brackets(&d, Pos::new(1, 14)), Some((Pos::new(1, 12), Pos::new(1, 17))));
        // inside { } but outside [ ]: the curly pair
        assert_eq!(enclosing_brackets(&d, Pos::new(1, 4)), Some((Pos::new(0, 7), Pos::new(2, 0))));
        let s = Settings::default();
        // next to "[" the adjacent pair wins
        assert_eq!(highlight_brackets(&d, Pos::new(1, 12), &s), Some((Pos::new(1, 12), Pos::new(1, 17))));
    }

    #[test]
    fn jump_goes_there_and_back() {
        let mut d = doc("x { y }");
        d.set_sels(vec![Sel::at(Pos::new(0, 2))]);
        jump_to_bracket(&mut d);
        assert_eq!(d.primary().caret, Pos::new(0, 7));
        jump_to_bracket(&mut d);
        assert_eq!(d.primary().caret, Pos::new(0, 2));
    }

    #[test]
    fn expand_to_brackets_then_include_them() {
        let mut d = doc("a(b[c]d)");
        d.set_sels(vec![Sel::at(Pos::new(0, 5))]);
        select_inside_brackets(&mut d);
        assert_eq!(d.sel_text(&d.primary()), "c");
        select_inside_brackets(&mut d);
        assert_eq!(d.sel_text(&d.primary()), "[c]");
        select_inside_brackets(&mut d);
        assert_eq!(d.sel_text(&d.primary()), "b[c]d");
    }
}
#[cfg(test)]
mod fold_tests {
    use super::*;

    #[test]
    fn cursor_steps_over_a_fold_and_editing_inside_opens_it() {
        let mut d = Document::from_text("x =\n{\n    a,\n    b\n};\nend", "Plain Text");
        d.set_sels(vec![Sel::at(Pos::new(2, 4))]);
        assert!(d.fold_here());
        assert_eq!(d.primary().caret, Pos::new(1, 1));
        assert!(d.folds.is_hidden(3) && !d.folds.is_hidden(4));
        move_vertical(&mut d, 1, false, false);
        assert_eq!(d.primary().caret.line, 4);
        d.sync_folds();
        assert!(d.folds.is_header(1));
        // a search or jump landing inside opens the block
        d.set_sels(vec![Sel::at(Pos::new(3, 0))]);
        d.sync_folds();
        assert!(d.folds.is_empty());
    }
}

#[cfg(test)]
mod scroll_tests {
    use super::*;

    #[test]
    fn sideways_scrolling_covers_the_longest_line_and_no_more() {
        assert_eq!(max_scroll_x(50, 8.0, 800.0), 0.0);
        let max = max_scroll_x(300, 8.0, 800.0);
        assert!(max > 300.0 * 8.0 - 800.0 && max < 300.0 * 8.0);
        let mut d = Document::from_text("ab\n\tlonger line", "Plain Text");
        d.tab_size = 4;
        assert_eq!(d.widest_line(), 15);
    }
}
