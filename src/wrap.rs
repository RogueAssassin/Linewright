//! Screen rows: where lines sit once folding and word wrap are taken into account.

use std::rc::Rc;

use crate::buffer::{Document, Pos};

/// One screen row: the characters `start..end` of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seg {
    pub row: usize,
    pub line: usize,
    pub start: usize,
    pub end: usize,
    /// The line's final row.
    pub last: bool,
}

#[derive(Default)]
pub struct Wrap {
    /// Characters per row, or 0 for no wrapping.
    pub cols: usize,
    key: (u64, usize, usize, u64),
    /// With wrapping on: the first row of each line, then the total.
    first: Vec<usize>,
    /// The row starts of the line looked at last: one huge line fills the whole screen.
    recent: std::cell::RefCell<Option<(usize, Rc<Vec<usize>>)>>,
}

/// Where each row of a line starts. Breaks after a space where there is one.
fn starts(line: &[char], tab: usize, cols: usize) -> Vec<usize> {
    let mut out = vec![0];
    let (mut from, mut vis, mut after_space, mut i) = (0, 0, None, 0);
    while i < line.len() {
        let next = if line[i] == '\t' { (vis / tab + 1) * tab } else { vis + 1 };
        if next > cols && i > from {
            from = after_space.filter(|&s| s > from).unwrap_or(i);
            out.push(from);
            (vis, after_space, i) = (0, None, from);
            continue;
        }
        vis = next;
        i += 1;
        if line[i - 1] == ' ' || line[i - 1] == '\t' {
            after_space = Some(i);
        }
    }
    out
}

impl Document {
    /// Brings the row map up to date after edits, folding or a new width.
    pub fn refresh_rows(&mut self) {
        let cols = self.wrap.cols;
        if cols == 0 {
            return;
        }
        let key = (self.version, self.tab_size, cols, self.folds.generation);
        if self.wrap.key == key && self.wrap.first.len() == self.lines.len() + 1 {
            return;
        }
        let mut first = Vec::with_capacity(self.lines.len() + 1);
        let mut rows = 0;
        for (n, line) in self.lines.iter().enumerate() {
            first.push(rows);
            if !self.folds.is_hidden(n) {
                // a short line without tabs needs no measuring
                rows += if line.len() <= cols && !line.contains(&'\t') { 1 } else { starts(line, self.tab_size, cols).len() };
            }
        }
        first.push(rows);
        self.wrap.first = first;
        self.wrap.key = key;
        self.wrap.recent.take();
    }

    fn line_starts(&self, line: usize) -> Rc<Vec<usize>> {
        let mut recent = self.wrap.recent.borrow_mut();
        match recent.as_ref() {
            Some((l, s)) if *l == line => s.clone(),
            _ => {
                let s = Rc::new(starts(&self.lines[line], self.tab_size, self.wrap.cols));
                *recent = Some((line, s.clone()));
                s
            }
        }
    }

    fn wrapping(&self) -> bool {
        self.wrap.cols > 0 && self.wrap.first.len() == self.lines.len() + 1
    }

    pub fn rows(&self) -> usize {
        match self.wrapping() {
            true => self.wrap.first[self.lines.len()],
            false => self.folds.rows(self.line_count()),
        }
    }

    /// The row a position is shown on; a folded-away line gives its header's last row.
    pub fn row_of(&self, p: Pos) -> usize {
        if !self.wrapping() {
            return self.folds.row_of(p.line);
        }
        let line = p.line.min(self.lines.len() - 1);
        if self.folds.is_hidden(line) {
            return self.wrap.first[line].saturating_sub(1);
        }
        let s = self.line_starts(line);
        self.wrap.first[line] + s.partition_point(|&x| x <= p.col) - 1
    }

    pub fn segment(&self, row: usize) -> Seg {
        let row = row.min(self.rows().saturating_sub(1));
        if !self.wrapping() {
            let line = self.folds.line_at(row);
            return Seg { row, line, start: 0, end: self.line_len(line), last: true };
        }
        // the last line starting at or before this row (hidden lines have no rows)
        let line = self.wrap.first.partition_point(|&f| f <= row) - 1;
        let s = self.line_starts(line);
        let k = (row - self.wrap.first[line]).min(s.len() - 1);
        let last = k + 1 == s.len();
        Seg { row, line, start: s[k], end: if last { self.line_len(line) } else { s[k + 1] }, last }
    }

    /// Visual column of a position within its row.
    pub fn row_col(&self, p: Pos) -> usize {
        let seg = self.segment(self.row_of(p));
        self.visual_col(p.line, p.col).saturating_sub(self.visual_col(p.line, seg.start))
    }

    /// The position nearest a visual column of a row.
    pub fn pos_on_row(&self, row: usize, vis: usize) -> Pos {
        let seg = self.segment(row);
        let col = self.col_from_visual(seg.line, self.visual_col(seg.line, seg.start) + vis);
        let max = if seg.last { seg.end } else { seg.end - 1 };
        Pos::new(seg.line, col.clamp(seg.start, max))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_break_after_spaces_and_map_back() {
        let mut d = Document::from_text("one two three\nabcdefghij\n\nend", "Plain Text");
        d.wrap.cols = 8;
        d.refresh_rows();
        assert_eq!(d.rows(), 6);
        assert_eq!(d.segment(1), Seg { row: 1, line: 0, start: 8, end: 13, last: true });
        assert_eq!(d.segment(3), Seg { row: 3, line: 1, start: 8, end: 10, last: true });
        assert_eq!(d.row_of(Pos::new(0, 9)), 1);
        assert_eq!(d.pos_on_row(0, 40), Pos::new(0, 7));
        d.fold(0, 2);
        d.refresh_rows();
        assert_eq!(d.rows(), 3);
        assert_eq!(d.segment(2).line, 3);
    }
}
