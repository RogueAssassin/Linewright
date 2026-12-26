//! A text buffer: lines, selections (multiple cursors), undo history, file and language.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Instant, SystemTime};

use crate::diff::Hunk;
use crate::syntax::{is_word_char, languages, Language};

pub type Line = Rc<Vec<char>>;

static VERSION: AtomicU64 = AtomicU64::new(1);

fn next_version() -> u64 {
    VERSION.fetch_add(1, Ordering::Relaxed) + 1
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

impl Pos {
    pub fn new(line: usize, col: usize) -> Pos {
        Pos { line, col }
    }
}

/// One selection; an empty one is a plain cursor. `caret` is the end that moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sel {
    pub anchor: Pos,
    pub caret: Pos,
    pub want_col: Option<usize>,
}

impl Sel {
    pub fn new(anchor: Pos, caret: Pos) -> Sel {
        Sel { anchor, caret, want_col: None }
    }
    pub fn at(p: Pos) -> Sel {
        Sel::new(p, p)
    }
    pub fn start(&self) -> Pos {
        self.anchor.min(self.caret)
    }
    pub fn end(&self) -> Pos {
        self.anchor.max(self.caret)
    }
    pub fn is_empty(&self) -> bool {
        self.anchor == self.caret
    }
}

/// One change: replace [a, b) with text, then put the caret at `caret` (or the end of the text).
pub struct Edit {
    pub a: Pos,
    pub b: Pos,
    pub text: String,
    pub caret: Option<Pos>,
}

impl Edit {
    pub fn new(a: Pos, b: Pos, text: impl Into<String>) -> Edit {
        Edit { a, b, text: text.into(), caret: None }
    }
    pub fn with_caret(mut self, c: Pos) -> Edit {
        self.caret = Some(c);
        self
    }
}

#[derive(Clone)]
struct Snapshot {
    lines: Vec<Line>,
    sels: Vec<Sel>,
    version: u64,
}

pub struct Document {
    pub lines: Vec<Line>,
    pub sels: Vec<Sel>,
    pub path: Option<PathBuf>,
    pub untitled_name: String,
    pub lang: usize,
    pub tab_size: usize,
    pub use_spaces: bool,
    pub crlf: bool,
    pub encoding: crate::encoding::Encoding,
    pub version: u64,
    pub saved_version: u64,
    pub bookmarks: BTreeSet<usize>,
    pub folds: crate::fold::Folds,
    pub wrap: crate::wrap::Wrap,
    /// Stays the same for as long as the tab is open.
    pub id: u64,
    /// Blocks and stray brackets, scanned for the (version, language) beside it.
    outline: Option<((u64, usize), Rc<crate::fold::Outline>)>,
    /// The widest line in columns, for the sideways scroll bar.
    widest: Option<((u64, usize), usize)>,
    pub disk_mtime: Option<SystemTime>,
    /// The file as last saved or loaded, and the differences worked out from it.
    saved_lines: Vec<Line>,
    changes: Option<((u64, u64), Vec<Hunk>)>,
    pub scroll_y: f32,
    pub scroll_x: f32,
    /// Set when the last copy took whole lines (empty selection): paste then goes above the line.
    pub line_copy: Option<String>,
    whole_word_next: bool,
    /// Name of the syntax that colours this buffer (built-in or from a package).
    pub syntax: String,
    pub hl: crate::highlight::Cache,
    /// Problems found by Code Diagnostics, shown in the gutter.
    pub issues: Vec<crate::diagnostics::Issue>,
    /// Fields of the snippet being filled in, in Tab order (start, end).
    pub snippet_fields: Vec<(Pos, Pos)>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    last_kind: &'static str,
    last_time: Instant,
}

impl Default for Document {
    fn default() -> Self {
        Document::new()
    }
}

/// The name of a new page; more than one at a time are numbered.
pub const UNTITLED: &str = "Untitled";

impl Document {
    pub fn new() -> Document {
        let v = next_version();
        Document {
            lines: vec![Rc::new(Vec::new())],
            saved_lines: vec![Rc::new(Vec::new())],
            changes: None,
            sels: vec![Sel::at(Pos::default())],
            path: None,
            untitled_name: UNTITLED.into(),
            lang: 0,
            tab_size: 4,
            use_spaces: true,
            crlf: cfg!(windows),
            encoding: Default::default(),
            version: v,
            saved_version: v,
            bookmarks: BTreeSet::new(),
            folds: Default::default(),
            wrap: Default::default(),
            id: next_version(),
            outline: None,
            widest: None,
            disk_mtime: None,
            scroll_y: 0.0,
            scroll_x: 0.0,
            line_copy: None,
            whole_word_next: false,
            syntax: "Plain Text".into(),
            hl: Default::default(),
            issues: Vec::new(),
            snippet_fields: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            last_kind: "",
            last_time: Instant::now(),
        }
    }

    pub fn from_text(text: &str, syntax: &str) -> Document {
        let mut d = Document::new();
        d.set_text_internal(text);
        d.set_syntax(syntax);
        d.detect_indentation();
        d.saved_version = d.version;
        d
    }

    /// Uses a syntax for colouring, and the matching language facts (comments, symbols, run).
    pub fn set_syntax(&mut self, name: &str) {
        let reg = crate::highlight::registry();
        // sessions saved before the SQF package was rewritten
        let s = reg.by_name(if name == "SQF" { "SQF Enhanced" } else { name });
        self.syntax = s.name.clone();
        self.lang = crate::syntax::language_for_syntax(&s.name, &s.file_extensions);
        self.hl.reset();
    }

    /// Picks the syntax from the file name and first line.
    pub fn detect_syntax(&mut self) {
        let first: String = self.lines.first().map(|l| l.iter().take(200).collect()).unwrap_or_default();
        let name = crate::highlight::registry().detect(self.path.as_deref(), &first);
        self.set_syntax(&name);
    }

    /// The syntax's main scope, e.g. "source.cs" (for package selectors).
    pub fn scope(&self) -> String {
        crate::highlight::syntax_scope(&self.syntax)
    }

    pub fn language(&self) -> &'static Language {
        &languages()[self.lang]
    }

    pub fn title(&self) -> String {
        match &self.path {
            Some(p) => p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
            None => self.untitled_name.clone(),
        }
    }

    /// Has something that isn't in a file: unsaved edits, or a new page never saved.
    pub fn is_unsaved(&self) -> bool {
        self.is_dirty() || (self.path.is_none() && self.untitled_name.starts_with(UNTITLED))
    }

    /// The name as shown on tabs, with * while unsaved.
    pub fn label(&self) -> String {
        if self.is_unsaved() {
            format!("{} *", self.title())
        } else {
            self.title()
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.version != self.saved_version
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    // ------------------------------------------------------------ files

    pub fn load(path: &Path) -> std::io::Result<Document> {
        let bytes = std::fs::read(path)?;
        let mut d = Document::new();
        let (text, encoding) = crate::encoding::decode(&bytes);
        d.encoding = encoding;
        d.set_text_internal(&text);
        d.path = Some(std::fs::canonicalize(path).map(strip_unc).unwrap_or_else(|_| path.to_path_buf()));
        d.detect_syntax();
        d.disk_mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        d.detect_indentation();
        d.apply_editorconfig(path);
        d.saved_lines = d.lines.clone();
        d.saved_version = d.version;
        Ok(d)
    }

    fn set_text_internal(&mut self, text: &str) {
        if text.contains("\r\n") {
            self.crlf = true;
        } else if text.contains('\n') {
            self.crlf = false;
        }
        let norm = text.replace("\r\n", "\n").replace('\r', "\n");
        self.lines = norm.split('\n').map(|l| Rc::new(l.chars().collect())).collect();
        self.sels = vec![Sel::at(Pos::default())];
        self.hl.reset();
        self.version = next_version();
    }

    pub fn text(&self) -> String {
        let nl = if self.crlf { "\r\n" } else { "\n" };
        let mut s = String::new();
        for (i, l) in self.lines.iter().enumerate() {
            if i > 0 {
                s.push_str(nl);
            }
            s.extend(l.iter());
        }
        s
    }

    pub fn save(&mut self, path: Option<&Path>, trim: bool, final_newline: bool) -> std::io::Result<()> {
        let path: PathBuf = match path {
            Some(p) => p.to_path_buf(),
            None => self.path.clone().ok_or_else(|| std::io::Error::other("no file name"))?,
        };
        let rules = crate::editorconfig::for_path(&path);
        let (trim, final_newline) = (rules.trim.unwrap_or(trim), rules.final_newline.unwrap_or(final_newline));
        // line endings are only chosen for a new file; an existing one keeps its own
        if self.path.is_none() {
            self.crlf = rules.crlf.unwrap_or(self.crlf);
        }
        if trim || final_newline {
            let mut changed = false;
            let mut lines = self.lines.clone();
            if trim {
                for l in lines.iter_mut() {
                    let keep = l.len() - l.iter().rev().take_while(|c| **c == ' ' || **c == '\t').count();
                    if keep != l.len() {
                        Rc::make_mut(l).truncate(keep);
                        changed = true;
                    }
                }
            }
            if final_newline && lines.last().is_some_and(|l| !l.is_empty()) {
                lines.push(Rc::new(Vec::new()));
                changed = true;
            }
            if changed {
                self.push_undo("tidy", true);
                self.lines = lines;
                self.clamp_sels();
                self.hl.reset();
                self.version = next_version();
            }
        }
        let bytes = crate::encoding::encode(&self.text(), self.encoding)?;
        let tmp = path.with_extension(format!(
            "{}linewright-tmp",
            path.extension().map(|e| format!("{}.", e.to_string_lossy())).unwrap_or_default()
        ));
        std::fs::write(&tmp, &bytes)?;
        if let Err(e) = std::fs::rename(&tmp, &path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        let detect = self.path.is_none() || self.syntax == "Plain Text";
        self.path = Some(path.clone());
        if detect {
            self.detect_syntax();
        }
        self.saved_version = self.version;
        self.saved_lines = self.lines.clone();
        self.disk_mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        Ok(())
    }

    pub fn reload(&mut self) -> std::io::Result<()> {
        let Some(path) = self.path.clone() else { return Ok(()) };
        let fresh = Document::load(&path)?;
        self.push_undo("reload", true);
        self.lines = fresh.lines;
        self.encoding = fresh.encoding;
        self.crlf = fresh.crlf;
        self.folds.clear();
        self.clamp_sels();
        self.hl.reset();
        self.version = next_version();
        self.saved_version = self.version;
        self.saved_lines = self.lines.clone();
        self.disk_mtime = fresh.disk_mtime;
        Ok(())
    }

    /// Session restore: unsaved text for a file (or an untitled buffer).
    pub fn restore_unsaved(text: &str, path: Option<PathBuf>, syntax: Option<&str>) -> Document {
        let mut d = Document::new();
        d.set_text_internal(text);
        d.disk_mtime = path.as_ref().and_then(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
        if let Some(saved) = path.as_ref().and_then(|p| Document::load(p).ok()) {
            d.saved_lines = saved.lines;
            d.encoding = saved.encoding;
            d.crlf = saved.crlf;
        }
        d.path = path;
        match syntax {
            Some(s) => d.set_syntax(s),
            None => d.detect_syntax(),
        }
        d.saved_version = 0;
        d
    }

    fn apply_editorconfig(&mut self, path: &Path) {
        let rules = crate::editorconfig::for_path(path);
        self.use_spaces = rules.use_spaces.unwrap_or(self.use_spaces);
        self.tab_size = rules.tab_size.unwrap_or(self.tab_size);
    }

    fn detect_indentation(&mut self) {
        let (mut tabs, mut spaces) = (0, 0);
        let mut widths = [0usize; 9];
        let mut prev = 0usize;
        for l in self.lines.iter().take(2000) {
            if l.first() == Some(&'\t') {
                tabs += 1;
            } else if l.len() > 1 && l[0] == ' ' && l[1] == ' ' {
                spaces += 1;
                let w = l.iter().take_while(|c| **c == ' ').count();
                let d = w.abs_diff(prev);
                if d == 2 || d == 4 || d == 8 {
                    widths[d] += 1;
                }
                prev = w;
            }
        }
        if tabs > spaces {
            self.use_spaces = false;
        } else if spaces > 0 {
            let best = [2usize, 4, 8].into_iter().max_by_key(|&w| widths[w]).unwrap_or(4);
            if widths[best] > 0 {
                self.tab_size = best;
            }
        }
    }

    // ------------------------------------------------------------ folding

    pub fn outline(&mut self) -> Rc<crate::fold::Outline> {
        let key = (self.version, self.lang);
        match &self.outline {
            Some((k, o)) if *k == key => o.clone(),
            _ => {
                let o = Rc::new(crate::fold::scan(&self.lines, self.language()));
                self.outline = Some((key, o.clone()));
                o
            }
        }
    }

    /// Opens any fold that a cursor or selection end has moved into.
    pub fn sync_folds(&mut self) {
        if self.folds.is_empty() {
            return;
        }
        for i in 0..self.sels.len() {
            for line in [self.sels[i].anchor.line, self.sels[i].caret.line] {
                if self.folds.is_hidden(line) {
                    self.folds.reveal(line);
                }
            }
        }
    }

    /// Hides the lines under `header`, bringing any cursor inside up to the header.
    pub fn fold(&mut self, header: usize, last: usize) {
        let last = last.min(self.line_count() - 1);
        if last <= header {
            return;
        }
        let end = Pos::new(header, self.line_len(header));
        let inside = |p: Pos| p.line > header && p.line <= last;
        for s in self.sels.iter_mut() {
            if inside(s.anchor) || inside(s.caret) {
                *s = Sel::at(end);
            }
        }
        self.normalize();
        self.folds.add(header, last);
    }

    /// Folds the selected lines, or the block around the cursor.
    pub fn fold_here(&mut self) -> bool {
        let s = self.primary();
        let (a, z) = (s.start(), s.end());
        let selected_last = if z.col == 0 { z.line.saturating_sub(1) } else { z.line };
        let region = if selected_last > a.line {
            Some((a.line, selected_last))
        } else {
            let o = self.outline();
            o.region_around(s.caret.line).filter(|r| !self.folds.is_header(r.0))
        };
        let Some((header, last)) = region else { return false };
        self.fold(header, last);
        true
    }

    pub fn unfold_here(&mut self) {
        let line = self.primary().caret.line;
        self.folds.remove(line);
    }

    /// The gutter arrow: open or close the block that starts on this line.
    pub fn toggle_fold(&mut self, line: usize) {
        if self.folds.is_header(line) {
            self.folds.remove(line);
        } else if let Some((header, last)) = self.outline().region_at_header(line) {
            self.fold(header, last);
        }
    }

    pub fn fold_all(&mut self) {
        let o = self.outline();
        for &(header, last) in &o.regions {
            self.fold(header, last);
        }
    }

    /// Moves to the next bracket with no partner, wrapping at the end.
    pub fn next_unmatched(&mut self) -> bool {
        let o = self.outline();
        let here = self.primary().caret;
        let next = o.unmatched.iter().find(|&&(l, c)| Pos::new(l, c) > here).or(o.unmatched.first());
        let Some(&(l, c)) = next else { return false };
        self.set_sels(vec![Sel::at(Pos::new(l, c))]);
        true
    }

    // ------------------------------------------------------------ colouring

    /// Colours of one line (one per character) for a theme.
    pub fn line_colors(&mut self, line: usize, theme: &crate::theme::Theme) -> Rc<Vec<eframe::egui::Color32>> {
        let syntax = self.syntax.clone();
        self.hl.line_colors(&self.lines, line, &syntax, theme)
    }

    // ------------------------------------------------------------ undo

    /// Lines that differ from the saved file (none for a file never saved).
    pub fn changes(&mut self) -> &[Hunk] {
        let key = (self.version, self.saved_version);
        if self.changes.as_ref().is_none_or(|c| c.0 != key) {
            let hunks = if self.path.is_some() { crate::diff::diff(&self.saved_lines, &self.lines) } else { Vec::new() };
            self.changes = Some((key, hunks));
        }
        self.changes.as_ref().map_or(&[], |c| &c.1)
    }

    pub fn saved_lines(&self) -> &[Line] {
        &self.saved_lines
    }

    /// Put the saved text back for the change under the cursor.
    pub fn revert_change(&mut self) -> bool {
        let here = self.primary().caret.line;
        let last = self.line_count() - 1;
        let Some(h) = self.changes().iter().copied().find(|h| (h.start.min(last)..h.start.min(last) + h.len.max(1)).contains(&here)) else {
            return false;
        };
        self.push_undo("revert", true);
        let old = self.saved_lines[h.old_start..h.old_start + h.old_len].to_vec();
        self.lines.splice(h.start..h.start + h.len, old);
        self.folds.clear();
        let line = h.start.min(self.line_count() - 1);
        self.set_sels(vec![Sel::at(Pos::new(line, 0))]);
        self.hl.reset();
        self.version = if self.lines == self.saved_lines { self.saved_version } else { next_version() };
        true
    }

    pub fn push_undo(&mut self, kind: &'static str, force: bool) {
        let now = Instant::now();
        let merge = !force
            && kind == self.last_kind
            && matches!(kind, "type" | "delete")
            && now.duration_since(self.last_time).as_millis() < 1500
            && !self.undo.is_empty();
        self.last_kind = kind;
        self.last_time = now;
        if merge {
            return;
        }
        self.undo.push(Snapshot { lines: self.lines.clone(), sels: self.sels.clone(), version: self.version });
        if self.undo.len() > 1000 {
            self.undo.drain(0..200);
        }
        self.redo.clear();
    }

    pub fn break_undo_group(&mut self) {
        self.last_kind = "";
    }

    pub fn undo(&mut self) -> bool {
        let Some(s) = self.undo.pop() else { return false };
        self.redo.push(Snapshot { lines: self.lines.clone(), sels: self.sels.clone(), version: self.version });
        self.restore(s);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(s) = self.redo.pop() else { return false };
        self.undo.push(Snapshot { lines: self.lines.clone(), sels: self.sels.clone(), version: self.version });
        self.restore(s);
        true
    }

    fn restore(&mut self, s: Snapshot) {
        // folds stay put only while the line count does
        if s.lines.len() != self.lines.len() {
            self.folds.clear();
        }
        self.lines = s.lines;
        self.sels = s.sels;
        self.version = s.version;
        self.last_kind = "";
        self.clamp_sels();
        self.hl.reset();
    }

    // ------------------------------------------------------------ positions

    pub fn line_len(&self, line: usize) -> usize {
        self.lines[line].len()
    }

    pub fn clamp(&self, p: Pos) -> Pos {
        let line = p.line.min(self.lines.len() - 1);
        Pos::new(line, p.col.min(self.lines[line].len()))
    }

    fn clamp_sels(&mut self) {
        for i in 0..self.sels.len() {
            self.sels[i].anchor = self.clamp(self.sels[i].anchor);
            self.sels[i].caret = self.clamp(self.sels[i].caret);
        }
    }

    pub fn doc_end(&self) -> Pos {
        let l = self.lines.len() - 1;
        Pos::new(l, self.lines[l].len())
    }

    /// Columns taken by the longest line, worked out again only after a change.
    pub fn widest_line(&mut self) -> usize {
        let key = (self.version, self.tab_size);
        match self.widest {
            Some((k, w)) if k == key => w,
            _ => {
                let w = (0..self.lines.len()).map(|l| self.visual_col(l, usize::MAX)).max().unwrap_or(0);
                self.widest = Some((key, w));
                w
            }
        }
    }

    pub fn visual_col(&self, line: usize, col: usize) -> usize {
        let mut v = 0;
        for &c in self.lines[line].iter().take(col) {
            v = if c == '\t' { (v / self.tab_size + 1) * self.tab_size } else { v + 1 };
        }
        v
    }

    pub fn col_from_visual(&self, line: usize, vcol: usize) -> usize {
        let mut v = 0;
        for (i, &c) in self.lines[line].iter().enumerate() {
            let next = if c == '\t' { (v / self.tab_size + 1) * self.tab_size } else { v + 1 };
            if vcol < next {
                return if vcol - v > (next - v) / 2 { i + 1 } else { i };
            }
            v = next;
        }
        self.lines[line].len()
    }

    pub fn get_text(&self, a: Pos, b: Pos) -> String {
        let (a, b) = (a.min(b), a.max(b));
        let mut s = String::new();
        if a.line == b.line {
            s.extend(&self.lines[a.line][a.col..b.col]);
            return s;
        }
        s.extend(&self.lines[a.line][a.col..]);
        for l in a.line + 1..b.line {
            s.push('\n');
            s.extend(self.lines[l].iter());
        }
        s.push('\n');
        s.extend(&self.lines[b.line][..b.col]);
        s
    }

    pub fn sel_text(&self, s: &Sel) -> String {
        self.get_text(s.start(), s.end())
    }

    pub fn line_string(&self, line: usize) -> String {
        self.lines[line].iter().collect()
    }

    pub fn primary(&self) -> Sel {
        *self.sels.last().expect("always one selection")
    }

    // ------------------------------------------------------------ core edit

    /// Replaces [a,b) with text ('\n' separated) and returns the end of the inserted text.
    pub fn replace(&mut self, a: Pos, b: Pos, text: &str) -> Pos {
        let (a, b) = (self.clamp(a.min(b)), self.clamp(a.max(b)));
        let before: Vec<char> = self.lines[a.line][..a.col].to_vec();
        let after: Vec<char> = self.lines[b.line][b.col..].to_vec();
        let parts: Vec<&str> = text.split('\n').collect();
        let removed = b.line - a.line;
        let added = parts.len() - 1;
        let mut new_lines: Vec<Vec<char>> = parts.iter().map(|p| p.chars().collect()).collect();
        let mut first = before;
        first.extend(new_lines[0].iter());
        new_lines[0] = first;
        let last_idx = new_lines.len() - 1;
        let end = Pos::new(a.line + added, new_lines[last_idx].len());
        new_lines[last_idx].extend(after);
        self.lines.splice(a.line..=b.line, new_lines.into_iter().map(Rc::new));

        if removed != added && !self.bookmarks.is_empty() {
            let moved: Vec<usize> = self
                .bookmarks
                .iter()
                .map(|&l| {
                    if l > b.line {
                        l + added - removed
                    } else if l > a.line + added {
                        a.line
                    } else {
                        l
                    }
                })
                .collect();
            self.bookmarks = moved.into_iter().map(|l| l.min(self.lines.len() - 1)).collect();
        }
        self.folds.edit(a.line, removed, added, b.col == 0);
        self.hl.edit(a.line, removed, added);
        // keep snippet fields and diagnostic markers on the same text
        for f in self.snippet_fields.iter_mut() {
            f.0 = Self::shift(f.0, b, end);
            f.1 = Self::shift(f.1, b, end);
        }
        if removed != added {
            for i in self.issues.iter_mut() {
                if i.line > b.line {
                    i.line = (i.line + added).saturating_sub(removed);
                }
            }
        }
        self.version = next_version();
        end
    }

    /// Where a position after the edit [a,b) → [a,new_end) ends up.
    fn shift(p: Pos, b: Pos, new_end: Pos) -> Pos {
        if p < b {
            p
        } else if p.line == b.line {
            Pos::new(new_end.line, new_end.col + (p.col - b.col))
        } else {
            Pos::new(p.line + new_end.line - b.line, p.col)
        }
    }

    /// One edit per selection, computed from the text before any change, applied last-first.
    pub fn edit_each(&mut self, kind: &'static str, f: impl Fn(&Document, &Sel) -> Option<Edit>) {
        let edits: Vec<Option<Edit>> = self.sels.iter().map(|s| f(self, s)).collect();
        self.apply_edits(kind, edits);
    }

    pub fn apply_edits(&mut self, kind: &'static str, edits: Vec<Option<Edit>>) {
        self.push_undo(kind, false);
        let mut order: Vec<usize> = (0..self.sels.len()).collect();
        order.sort_by(|&x, &y| self.sels[y].start().cmp(&self.sels[x].start()));
        let mut result = self.sels.clone();
        let mut done: Vec<usize> = Vec::new();
        let mut edits: Vec<Option<Edit>> = edits;
        let mut floor: Option<Pos> = None; // start of the last applied edit
        for idx in order {
            let Some(e) = edits[idx].take() else {
                done.push(idx);
                continue;
            };
            let mut a = self.clamp(e.a.min(e.b));
            let mut b = self.clamp(e.a.max(e.b));
            if let Some(fl) = floor {
                b = b.min(fl);
                a = a.min(b);
            }
            let end = self.replace(a, b, &e.text);
            for &d in &done {
                result[d].anchor = Self::shift(result[d].anchor, b, end);
                result[d].caret = Self::shift(result[d].caret, b, end);
            }
            result[idx] = Sel::at(e.caret.unwrap_or(end));
            done.push(idx);
            floor = Some(a);
        }
        self.sels = result;
        self.normalize();
    }

    /// Sorts selections and merges ones that overlap; the newest stays last (the primary one).
    pub fn normalize(&mut self) {
        self.clamp_sels();
        if self.sels.len() < 2 {
            return;
        }
        let primary = self.primary().caret;
        let mut sorted = self.sels.clone();
        sorted.sort_by_key(|s| s.start());
        let mut merged: Vec<Sel> = Vec::new();
        for s in sorted {
            if let Some(last) = merged.last_mut() {
                let overlap = s.start() < last.end() || (s.start() == last.end() && (s.is_empty() || last.is_empty()) && s.start() == last.start()) || (s.is_empty() && last.is_empty() && s.caret == last.caret);
                if overlap {
                    let start = last.start().min(s.start());
                    let end = last.end().max(s.end());
                    let forward = last.caret >= last.anchor;
                    *last = if forward { Sel::new(start, end) } else { Sel::new(end, start) };
                    continue;
                }
            }
            merged.push(s);
        }
        if let Some(pi) = merged.iter().position(|m| m.start() <= primary && primary <= m.end()) {
            let p = merged.remove(pi);
            merged.push(p);
        }
        self.sels = merged;
    }

    pub fn set_sels(&mut self, sels: Vec<Sel>) {
        self.sels = if sels.is_empty() { vec![Sel::at(Pos::default())] } else { sels };
        self.normalize();
    }

    // ------------------------------------------------------------ words

    /// 0 = word, 1 = space, 2 = separator. Separators come from the `word_separators` setting
    /// (the original's list by default); every other non-space character is part of a word.
    pub fn char_class(c: char) -> u8 {
        if c.is_whitespace() {
            1
        } else if is_separator(c) {
            2
        } else {
            0
        }
    }

    pub fn word_at(&self, line: usize, col: usize) -> (usize, usize) {
        let s = &self.lines[line];
        if s.is_empty() {
            return (0, 0);
        }
        let probe = if col < s.len() && Self::char_class(s[col]) == 0 {
            col
        } else if col > 0 && Self::char_class(s[col - 1]) == 0 {
            col - 1
        } else {
            col
        };
        if probe >= s.len() {
            return (col, col);
        }
        let cls = Self::char_class(s[probe]);
        let (mut a, mut b) = (probe, probe);
        while a > 0 && Self::char_class(s[a - 1]) == cls {
            a -= 1;
        }
        while b < s.len() && Self::char_class(s[b]) == cls {
            b += 1;
        }
        (a, b)
    }

    pub fn word_left(&self, p: Pos) -> Pos {
        if p.col == 0 {
            return if p.line > 0 { Pos::new(p.line - 1, self.lines[p.line - 1].len()) } else { p };
        }
        let s = &self.lines[p.line];
        let mut i = p.col;
        while i > 0 && s[i - 1].is_whitespace() {
            i -= 1;
        }
        if i == 0 {
            return Pos::new(p.line, 0);
        }
        let cls = Self::char_class(s[i - 1]);
        while i > 0 && Self::char_class(s[i - 1]) == cls {
            i -= 1;
        }
        Pos::new(p.line, i)
    }

    pub fn word_right(&self, p: Pos) -> Pos {
        let s = &self.lines[p.line];
        if p.col >= s.len() {
            return if p.line + 1 < self.lines.len() { Pos::new(p.line + 1, 0) } else { p };
        }
        let mut i = p.col;
        while i < s.len() && s[i].is_whitespace() {
            i += 1;
        }
        if i == s.len() {
            return Pos::new(p.line, i);
        }
        let cls = Self::char_class(s[i]);
        while i < s.len() && Self::char_class(s[i]) == cls {
            i += 1;
        }
        Pos::new(p.line, i)
    }

    pub fn left(&self, p: Pos) -> Pos {
        if p.col > 0 {
            Pos::new(p.line, p.col - 1)
        } else if p.line > 0 {
            Pos::new(p.line - 1, self.lines[p.line - 1].len())
        } else {
            p
        }
    }

    pub fn right(&self, p: Pos) -> Pos {
        if p.col < self.lines[p.line].len() {
            Pos::new(p.line, p.col + 1)
        } else if p.line + 1 < self.lines.len() {
            Pos::new(p.line + 1, 0)
        } else {
            p
        }
    }

    pub fn indent_width(&self, line: &[char]) -> usize {
        let mut v = 0;
        for &c in line {
            match c {
                ' ' => v += 1,
                '\t' => v = (v / self.tab_size + 1) * self.tab_size,
                _ => break,
            }
        }
        v
    }

    pub fn leading_ws(line: &[char]) -> String {
        line.iter().take_while(|c| **c == ' ' || **c == '\t').collect()
    }

    pub fn indent_unit(&self) -> String {
        if self.use_spaces {
            " ".repeat(self.tab_size)
        } else {
            "\t".into()
        }
    }

    pub fn is_whole_word(s: &[char], idx: usize, len: usize) -> bool {
        (idx == 0 || !is_word_char(s[idx - 1])) && (idx + len >= s.len() || !is_word_char(s[idx + len]))
    }

    /// Finds `needle` in a line from `from`; returns the start column.
    pub fn find_in_line(s: &[char], needle: &[char], from: usize, case: bool) -> Option<usize> {
        if needle.is_empty() || s.len() < needle.len() || from > s.len() - needle.len() {
            return None;
        }
        (from..=s.len() - needle.len()).find(|&i| {
            needle.iter().enumerate().all(|(k, &n)| {
                let c = s[i + k];
                if case {
                    c == n
                } else {
                    c == n || c.to_lowercase().eq(n.to_lowercase())
                }
            })
        })
    }

    /// The next plain-text match after a position (wrapping around), or None.
    pub fn find_next(&self, needle: &str, from: Pos, case: bool, whole: bool, backwards: bool) -> Option<(Pos, Pos)> {
        if needle.is_empty() || needle.contains('\n') {
            return None;
        }
        let nd: Vec<char> = needle.chars().collect();
        let n = self.lines.len();
        for step in 0..=n {
            let line = if backwards { (from.line + n * 2 - step % n) % n } else { (from.line + step) % n };
            let s = &self.lines[line];
            let mut hits = Vec::new();
            let mut i = 0;
            while let Some(h) = Self::find_in_line(s, &nd, i, case) {
                if !whole || Self::is_whole_word(s, h, nd.len()) {
                    hits.push(h);
                }
                i = h + 1;
            }
            let pick = if backwards {
                hits.into_iter().rev().find(|&h| step != 0 || h + nd.len() <= from.col)
            } else {
                hits.into_iter().find(|&h| step != 0 || h >= from.col)
            };
            if let Some(h) = pick {
                return Some((Pos::new(line, h), Pos::new(line, h + nd.len())));
            }
        }
        None
    }

    // ------------------------------------------------------------ selection commands

    pub fn whole_word_next(&mut self, v: bool) {
        self.whole_word_next = v;
    }

    /// Ctrl+D: select the word under each caret, then add the next match each time.
    pub fn add_next_occurrence(&mut self) {
        let p = self.primary();
        if p.is_empty() {
            let sels = self
                .sels
                .iter()
                .map(|s| {
                    if !s.is_empty() {
                        return *s;
                    }
                    let (a, b) = self.word_at(s.caret.line, s.caret.col);
                    Sel::new(Pos::new(s.caret.line, a), Pos::new(s.caret.line, b))
                })
                .collect();
            self.set_sels(sels);
            self.whole_word_next = true;
            return;
        }
        let needle = self.sel_text(&p);
        let from = self.sels.iter().map(|s| s.end()).max().unwrap_or(p.end());
        let from = if self.sels.len() == 1 { p.end() } else { from };
        let whole = self.whole_word_next && needle.chars().all(is_word_char);
        if let Some((a, b)) = self.find_next(&needle, from, true, whole, false) {
            if self.sels.iter().any(|s| s.start() == a) {
                return;
            }
            let mut sels = self.sels.clone();
            sels.push(Sel::new(a, b));
            self.set_sels(sels);
        }
    }

    pub fn select_all_occurrences(&mut self) {
        let mut p = self.primary();
        if p.is_empty() {
            let (a, b) = self.word_at(p.caret.line, p.caret.col);
            p = Sel::new(Pos::new(p.caret.line, a), Pos::new(p.caret.line, b));
        }
        let needle: Vec<char> = self.sel_text(&p).chars().collect();
        if needle.is_empty() || needle.contains(&'\n') {
            return;
        }
        let word = needle.iter().all(|c| is_word_char(*c));
        let mut sels = Vec::new();
        for (l, s) in self.lines.iter().enumerate() {
            let mut i = 0;
            while let Some(h) = Self::find_in_line(s, &needle, i, true) {
                if !word || Self::is_whole_word(s, h, needle.len()) {
                    sels.push(Sel::new(Pos::new(l, h), Pos::new(l, h + needle.len())));
                }
                i = h + needle.len();
            }
        }
        if !sels.is_empty() {
            self.set_sels(sels);
        }
    }

    pub fn select_line(&mut self) {
        let sels = self
            .sels
            .iter()
            .map(|s| {
                let l0 = s.start().line;
                let mut l1 = s.end().line;
                if !s.is_empty() && s.end().col == 0 && l1 > l0 {
                    l1 -= 1;
                }
                let end = if l1 + 1 < self.lines.len() { Pos::new(l1 + 1, 0) } else { Pos::new(l1, self.lines[l1].len()) };
                Sel::new(Pos::new(l0, 0), end)
            })
            .collect();
        self.set_sels(sels);
    }

    pub fn split_into_lines(&mut self) {
        let mut out = Vec::new();
        for s in &self.sels {
            if s.start().line == s.end().line {
                out.push(*s);
                continue;
            }
            for l in s.start().line..=s.end().line {
                let a = if l == s.start().line { s.start().col } else { 0 };
                let b = if l == s.end().line { s.end().col } else { self.lines[l].len() };
                if l == s.end().line && b == 0 {
                    continue;
                }
                out.push(Sel::new(Pos::new(l, a), Pos::new(l, b)));
            }
        }
        self.set_sels(out);
    }

    pub fn add_caret_vertical(&mut self, dir: isize) {
        let p = if dir < 0 { self.sels.iter().min_by_key(|s| s.caret) } else { self.sels.iter().max_by_key(|s| s.caret) };
        let Some(p) = p.copied() else { return };
        let line = p.caret.line as isize + dir;
        if line < 0 || line as usize >= self.lines.len() {
            return;
        }
        let line = line as usize;
        let want = p.want_col.unwrap_or_else(|| self.visual_col(p.caret.line, p.caret.col));
        let mut ns = Sel::at(Pos::new(line, self.col_from_visual(line, want)));
        ns.want_col = Some(want);
        let mut sels = self.sels.clone();
        sels.push(ns);
        self.set_sels(sels);
    }

    pub fn selected_lines(&self) -> Vec<usize> {
        let mut set = BTreeSet::new();
        for s in &self.sels {
            let mut l1 = s.end().line;
            if !s.is_empty() && s.end().col == 0 && l1 > s.start().line {
                l1 -= 1;
            }
            for l in s.start().line..=l1 {
                set.insert(l);
            }
        }
        set.into_iter().collect()
    }

    /// Changes whole lines, keeping each selection on the same text.
    pub fn edit_lines(&mut self, kind: &'static str, change: impl Fn(&Document, usize, &[char]) -> Option<String>) {
        self.push_undo(kind, true);
        let lines = self.selected_lines();
        let mut delta: std::collections::HashMap<usize, isize> = Default::default();
        for l in lines {
            let old = self.lines[l].clone();
            let Some(new) = change(self, l, &old) else { continue };
            let new_chars: Vec<char> = new.chars().collect();
            if new_chars == *old {
                continue;
            }
            delta.insert(l, new_chars.len() as isize - old.len() as isize);
            let len = old.len();
            self.replace(Pos::new(l, 0), Pos::new(l, len), &new);
        }
        let fix = |doc: &Document, p: Pos| -> Pos {
            match delta.get(&p.line) {
                Some(d) if p.col > 0 => Pos::new(p.line, ((p.col as isize + d).max(0) as usize).min(doc.lines[p.line].len())),
                _ => p,
            }
        };
        let sels = self.sels.iter().map(|s| Sel::new(fix(self, s.anchor), fix(self, s.caret))).collect();
        self.set_sels(sels);
    }

    pub fn move_lines(&mut self, dir: isize) {
        let lines = self.selected_lines();
        if lines.is_empty() {
            return;
        }
        let mut blocks: Vec<(usize, usize)> = Vec::new();
        for l in lines {
            match blocks.last_mut() {
                Some(b) if b.1 + 1 == l => b.1 = l,
                _ => blocks.push((l, l)),
            }
        }
        if dir < 0 && blocks[0].0 == 0 {
            return;
        }
        if dir > 0 && blocks.last().unwrap().1 + 1 >= self.lines.len() {
            return;
        }
        self.push_undo("moveline", true);
        if dir > 0 {
            blocks.reverse();
        }
        for (a, b) in blocks {
            if dir < 0 {
                let moved = self.lines.remove(a - 1);
                self.lines.insert(b, moved);
            } else {
                let moved = self.lines.remove(b + 1);
                self.lines.insert(a, moved);
            }
        }
        self.hl.reset();
        self.version = next_version();
        let sels = self
            .sels
            .iter()
            .map(|s| {
                let mv = |p: Pos| Pos::new((p.line as isize + dir) as usize, p.col);
                Sel::new(mv(s.anchor), mv(s.caret))
            })
            .collect();
        self.set_sels(sels);
    }

    /// Lines [l0, l1] for whole-buffer commands: the selection, or everything when it is one line.
    pub fn line_span(&self) -> (usize, usize) {
        let s = self.primary();
        let (l0, mut l1) = (s.start().line, s.end().line);
        if !s.is_empty() && s.end().col == 0 && l1 > l0 {
            l1 -= 1;
        }
        if l0 == l1 {
            (0, self.lines.len() - 1)
        } else {
            (l0, l1)
        }
    }

    pub fn rewrite_lines(&mut self, kind: &'static str, f: impl Fn(Vec<String>) -> Vec<String>) {
        let (l0, l1) = self.line_span();
        let slice: Vec<String> = (l0..=l1).map(|l| self.line_string(l)).collect();
        let out = f(slice);
        self.push_undo(kind, true);
        let len = self.lines[l1].len();
        let end = self.replace(Pos::new(l0, 0), Pos::new(l1, len), &out.join("\n"));
        self.set_sels(vec![Sel::new(Pos::new(l0, 0), end)]);
    }
}

static SEPARATORS: std::sync::RwLock<Vec<char>> = std::sync::RwLock::new(Vec::new());

/// Sets the characters that separate words (from settings).
pub fn set_word_separators(s: &str) {
    if let Ok(mut v) = SEPARATORS.write() {
        *v = s.chars().collect();
    }
}

fn is_separator(c: char) -> bool {
    const DEFAULT: &str = "./\\()\"'-:,.;<>~!@#$%^&*|+=[]{}`~?";
    match SEPARATORS.read() {
        Ok(v) if !v.is_empty() => v.contains(&c),
        _ => DEFAULT.contains(c),
    }
}

/// Windows canonical paths start with \\?\ ; drop it so paths read normally.
pub fn strip_unc(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        if !rest.starts_with("UNC") {
            return PathBuf::from(rest);
        }
    }
    p
}
