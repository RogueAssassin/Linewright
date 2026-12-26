//! The main window: state, files, sessions and the frame loop.
//! Commands live in app/commands.rs, the panels in app/panels.rs.

mod about;
mod chrome;
mod commands;
mod completion;
mod extras;
mod package_ui;
mod panels;
mod split;
mod update_ui;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use eframe::egui::{self, Color32, Id};

use crate::buffer::{Document, Pos, Sel};
use crate::editor::{self, EditorState, FindQuery};
use crate::diagnostics::Diagnostics;
use crate::packages::PackageSet;
use crate::settings::{settings_path, Session, SessionTab, Settings};
use crate::theme::Theme;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum OverlayKind {
    Commands,
    Files,
    Line,
    Symbols,
    /// Pick a build system (Build With…).
    Builds,
    /// Pick a snippet to insert.
    Snippets,
    /// Several places define the name given to Go to Definition.
    Definitions,
}

struct Overlay {
    kind: OverlayKind,
    query: String,
    selected: usize,
    focus: bool,
    origin_sels: Vec<Sel>,
    origin_scroll: f32,
    origin_tab: usize,
}

#[derive(Default)]
struct FindBar {
    /// Matches in a tab, for the text version and search they were counted with.
    count: Option<((u64, u64, String, [bool; 3]), usize)>,
    open: bool,
    replace_mode: bool,
    in_files: bool,
    query: FindQuery,
    replacement: String,
    focus: bool,
    last_term: String,
    origin: Pos,
}

#[derive(Clone)]
struct OutLine {
    text: String,
    target: Option<(PathBuf, usize)>,
    error: bool,
}

#[derive(Default)]
struct Output {
    visible: bool,
    title: String,
    lines: Arc<Mutex<Vec<OutLine>>>,
    child: Arc<Mutex<Option<std::process::Child>>>,
    running: Arc<Mutex<bool>>,
    scroll_to_end: bool,
    /// Folder that relative file names in the output are read from.
    base_dir: Option<PathBuf>,
}

enum Confirm {
    CloseTab(usize),
    Quit,
}

struct Shot {
    path: PathBuf,
    requested: bool,
}

pub struct LinewrightApp {
    settings: Settings,
    theme: Theme,
    tabs: Vec<Document>,
    active: usize,
    closed: Vec<PathBuf>,
    folder: Option<PathBuf>,
    dir_cache: HashMap<PathBuf, Vec<(PathBuf, bool)>>,
    expanded: HashSet<PathBuf>,
    file_index: Vec<PathBuf>,
    overlay: Option<Overlay>,
    find: FindBar,
    output: Output,
    status: Option<(String, f64)>,
    editor: EditorState,
    editor_id: Id,
    /// The tab shown in the second pane, if the editor is split.
    split: Option<u64>,
    split_on_right: bool,
    other_editor: EditorState,
    last_active: u64,
    shot: Option<Shot>,
    frames: u64,
    last_disk_check: f64,
    confirm: Option<Confirm>,
    distraction_free: bool,
    fullscreen: bool,
    chord: bool,
    had_focus: bool,
    allow_close: bool,
    title: String,
    pending: Vec<String>,
    shot_commands: Vec<String>,
    recording: Option<Vec<extras::Step>>,
    macro_steps: Vec<extras::Step>,
    definitions: Vec<extras::Definition>,
    /// Where Go to Definition was used from: (file, tab, caret).
    jumps: Vec<(Option<PathBuf>, usize, Pos)>,
    started: Instant,
    packages: PackageSet,
    diagnostics: Diagnostics,
    pub(crate) policy: crate::policy::Policy,
    completion: Option<completion::Completion>,
    package_manager: bool,
    about_open: bool,
    update: update_ui::UpdateState,
    /// The build system last used for each syntax (Ctrl+B repeats it).
    last_build: HashMap<String, String>,
    ctx: egui::Context,
}

const OVERLAY_INPUT: &str = "overlay-input";
const FIND_INPUT: &str = "find-input";
const REPLACE_INPUT: &str = "replace-input";

impl LinewrightApp {
    pub fn new(cc: &eframe::CreationContext<'_>, screenshot: Option<PathBuf>, files: Vec<PathBuf>) -> LinewrightApp {
        install_fonts(&cc.egui_ctx, None);
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let (settings, settings_err) = if screenshot.is_some() { (Settings::default(), None) } else { Settings::load() };
        let theme = Theme::by_name(&settings.theme);
        crate::buffer::set_word_separators(&settings.word_separators);
        // packages first: their syntaxes join the built-in ones before any file is opened
        let (packages, syntaxes) = crate::packages::load(&settings.ignored_packages, crate::policy::current().packages);
        crate::highlight::install(crate::highlight::Registry::build(syntaxes));
        let mut app = LinewrightApp {
            settings,
            theme,
            tabs: Vec::new(),
            active: 0,
            closed: Vec::new(),
            folder: None,
            dir_cache: HashMap::new(),
            expanded: HashSet::new(),
            file_index: Vec::new(),
            overlay: None,
            find: FindBar::default(),
            output: Output::default(),
            status: None,
            editor: EditorState::default(),
            editor_id: Id::new("linewright-editor"),
            split: None,
            split_on_right: true,
            other_editor: EditorState::default(),
            last_active: 0,
            shot: screenshot.map(|path| Shot { path, requested: false }),
            frames: 0,
            last_disk_check: 0.0,
            confirm: None,
            distraction_free: false,
            fullscreen: false,
            chord: false,
            had_focus: true,
            allow_close: false,
            title: String::new(),
            pending: Vec::new(),
            shot_commands: Vec::new(),
            recording: None,
            macro_steps: Vec::new(),
            definitions: Vec::new(),
            jumps: Vec::new(),
            started: Instant::now(),
            packages,
            diagnostics: Diagnostics::new(!crate::policy::current().commands),
            policy: crate::policy::current(),
            completion: None,
            package_manager: false,
            about_open: false,
            update: Default::default(),
            last_build: HashMap::new(),
            ctx: cc.egui_ctx.clone(),
        };
        app.apply_visuals(&cc.egui_ctx);
        app.apply_font();
        if app.shot.is_some() {
            app.load_demo();
            app.editor.force_caret = true;
        } else {
            app.restore_session();
            for f in files {
                if f.is_dir() {
                    app.open_folder(f);
                } else {
                    app.open_path(&f);
                }
            }
            if app.tabs.is_empty() {
                app.tabs.push(welcome_doc());
            }
            if app.settings.check_for_updates && app.policy.updates {
                app.check_for_updates(&cc.egui_ctx, false);
            }
        }
        if let Some(e) = settings_err {
            app.set_status(e);
        }
        app
    }

    fn doc(&mut self) -> &mut Document {
        if self.tabs.is_empty() {
            self.tabs.push(Document::new());
            self.active = 0;
        }
        self.active = self.active.min(self.tabs.len() - 1);
        &mut self.tabs[self.active]
    }

    fn set_status(&mut self, s: impl Into<String>) {
        let t = self.started.elapsed().as_secs_f64();
        self.status = Some((s.into(), t));
    }

    fn apply_visuals(&self, ctx: &egui::Context) {
        let t = &self.theme;
        let mut v = if t.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = t.chrome;
        v.window_fill = t.popup;
        v.window_stroke = egui::Stroke::new(1.0_f32, t.popup_selected);
        v.extreme_bg_color = if t.dark { t.rail } else { t.popup };
        v.faint_bg_color = t.line_highlight;
        v.code_bg_color = t.line_highlight;
        // toggles and picked rows
        v.selection.bg_fill = t.accent.gamma_multiply(0.28);
        v.selection.stroke = egui::Stroke::new(1.0_f32, t.accent);
        v.hyperlink_color = t.accent;
        // one corner size for controls, a larger one for windows and popups
        v.window_corner_radius = egui::CornerRadius::same(10);
        v.menu_corner_radius = egui::CornerRadius::same(8);
        let shadow = egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(if t.dark { 110 } else { 45 }) };
        v.window_shadow = shadow;
        v.popup_shadow = shadow;
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = egui::CornerRadius::same(6);
        }
        v.widgets.noninteractive.bg_fill = t.chrome;
        v.widgets.noninteractive.weak_bg_fill = t.chrome;
        v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, t.indent_guide);
        v.widgets.noninteractive.fg_stroke.color = t.chrome_text;
        v.widgets.inactive.bg_fill = t.popup_selected;
        v.widgets.inactive.weak_bg_fill = t.popup_selected.gamma_multiply(if t.dark { 0.55 } else { 0.7 });
        v.widgets.hovered.bg_fill = t.popup_selected;
        v.widgets.hovered.weak_bg_fill = t.popup_selected;
        v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, t.accent);
        v.widgets.open.weak_bg_fill = t.popup_selected;
        ctx.set_visuals(v);
        ctx.style_mut(|s| s.spacing.button_padding = egui::Vec2::new(9.0, 3.0));
    }

    // ------------------------------------------------------------ files

    fn tab_for_path(&self, p: &Path) -> Option<usize> {
        let canon = std::fs::canonicalize(p).map(crate::buffer::strip_unc).unwrap_or_else(|_| p.to_path_buf());
        self.tabs.iter().position(|d| d.path.as_deref() == Some(canon.as_path()) || d.path.as_deref() == Some(p))
    }

    pub fn open_path(&mut self, p: &Path) -> bool {
        if let Some(i) = self.tab_for_path(p) {
            self.active = i;
            return true;
        }
        match Document::load(p) {
            Ok(mut d) => {
                if !self.settings.detect_indentation {
                    d.tab_size = self.settings.tab_size;
                    d.use_spaces = self.settings.translate_tabs_to_spaces;
                }
                // replace a single untouched welcome/untitled tab
                if self.tabs.len() == 1 && self.tabs[0].path.is_none() && !self.tabs[0].is_dirty() {
                    self.tabs.clear();
                }
                self.tabs.push(d);
                self.active = self.tabs.len() - 1;
                Settings::add_recent(&mut self.settings.recent_files, p.to_path_buf());
                true
            }
            Err(e) => {
                self.set_status(format!("Couldn't open {}: {e}", p.display()));
                false
            }
        }
    }

    fn open_folder(&mut self, p: PathBuf) {
        let p = std::fs::canonicalize(&p).map(crate::buffer::strip_unc).unwrap_or(p);
        self.dir_cache.clear();
        self.expanded.clear();
        self.expanded.insert(p.clone());
        self.file_index = index_folder(&p, &self.settings);
        Settings::add_recent(&mut self.settings.recent_folders, p.clone());
        self.folder = Some(p);
        self.settings.show_sidebar = true;
    }

    /// "Untitled", or the first free "Untitled 2", "Untitled 3"… among the open tabs.
    fn free_untitled_name(&self) -> String {
        let taken = |name: &str| self.tabs.iter().any(|d| d.path.is_none() && d.untitled_name == name);
        let numbered = |n: usize| format!("{} {n}", crate::buffer::UNTITLED);
        std::iter::once(crate::buffer::UNTITLED.to_string()).chain((2..).map(numbered)).find(|n| !taken(n)).unwrap_or_default()
    }

    fn new_doc(&self) -> Document {
        let mut d = Document::new();
        d.untitled_name = self.free_untitled_name();
        d.tab_size = self.settings.tab_size;
        d.use_spaces = self.settings.translate_tabs_to_spaces;
        d
    }

    fn save_tab(&mut self, i: usize, save_as: bool) -> bool {
        let need_name = save_as || self.tabs[i].path.is_none();
        let target = if need_name {
            let mut dlg = rfd::FileDialog::new().set_file_name(self.tabs[i].title());
            if let Some(dir) = self.tabs[i].path.as_ref().and_then(|p| p.parent()).or(self.folder.as_deref()) {
                dlg = dlg.set_directory(dir);
            }
            match dlg.save_file() {
                Some(p) => Some(p),
                None => return false,
            }
        } else {
            None
        };
        let trim = self.settings.trim_trailing_white_space_on_save;
        let nl = self.settings.ensure_newline_at_eof_on_save;
        match self.tabs[i].save(target.as_deref(), trim, nl) {
            Ok(()) => {
                if let Some(p) = self.tabs[i].path.clone() {
                    if p == settings_path() {
                        self.reload_settings();
                    }
                    if self.folder.as_ref().is_some_and(|f| p.starts_with(f)) && !self.file_index.contains(&p) {
                        self.file_index.push(p.clone());
                        if let Some(parent) = p.parent() {
                            self.dir_cache.remove(parent);
                        }
                    }
                }
                let title = self.tabs[i].title();
                self.set_status(format!("Saved {title}"));
                // Code Diagnostics runs on save for PowerShell and C# files
                if let Some(p) = self.tabs[i].path.clone() {
                    // saving a file inside the packages folder reloads packages
                    if p.starts_with(crate::packages::user_dir()) {
                        self.pending.push("reload_packages".into());
                    }
                    if let Some(msg) = self.diagnostics.run(&p, &self.packages, true, &self.ctx) {
                        self.set_status(format!("Saved {title} · {msg}"));
                    }
                }
                true
            }
            Err(e) => {
                self.set_status(format!("Couldn't save: {e}"));
                false
            }
        }
    }

    /// Loads the chosen font, keeping the built-in one if it can't be used.
    fn apply_font(&mut self) {
        let chosen = crate::font::load(&self.settings.font_face).unwrap_or_else(|e| {
            self.set_status(e);
            None
        });
        install_fonts(&self.ctx, chosen);
    }

    fn reload_settings(&mut self) {
        let (s, err) = Settings::load();
        let recent_f = std::mem::take(&mut self.settings.recent_files);
        let recent_d = std::mem::take(&mut self.settings.recent_folders);
        self.settings = s;
        if self.settings.recent_files.is_empty() {
            self.settings.recent_files = recent_f;
        }
        if self.settings.recent_folders.is_empty() {
            self.settings.recent_folders = recent_d;
        }
        self.theme = Theme::by_name(&self.settings.theme);
        crate::buffer::set_word_separators(&self.settings.word_separators);
        self.set_status(err.unwrap_or_else(|| "Settings reloaded".into()));
        self.apply_font();
    }

    fn close_tab(&mut self, i: usize, force: bool) {
        if i >= self.tabs.len() {
            return;
        }
        if !force && self.tabs[i].is_dirty() {
            self.active = i;
            self.confirm = Some(Confirm::CloseTab(i));
            return;
        }
        let d = self.tabs.remove(i);
        if let Some(p) = d.path {
            self.closed.push(p);
        }
        if self.tabs.is_empty() {
            let d = self.new_doc();
            self.tabs.push(d);
        }
        if self.active >= i && self.active > 0 {
            self.active -= 1;
        }
        self.active = self.active.min(self.tabs.len() - 1);
    }

    fn session(&self) -> Session {
        Session {
            folder: self.folder.clone(),
            active: self.active,
            tabs: self
                .tabs
                .iter()
                .filter(|d| d.path.is_some() || d.is_dirty())
                .map(|d| SessionTab {
                    path: d.path.clone(),
                    unsaved_text: if d.is_dirty() && self.settings.hot_exit { Some(d.text().replace("\r\n", "\n")) } else { None },
                    language: Some(d.syntax.clone()),
                    caret_line: d.primary().caret.line,
                    caret_col: d.primary().caret.col,
                    scroll_y: d.scroll_y,
                })
                .collect(),
        }
    }

    fn restore_session(&mut self) {
        let Some(s) = Session::load() else { return };
        if let Some(f) = s.folder.filter(|f| f.is_dir()) {
            self.open_folder(f);
        }
        for t in s.tabs {
            let reg = crate::highlight::registry();
            let syntax = t.language.as_deref().filter(|n| reg.set.find_syntax_by_name(n).is_some());
            let mut d = match (&t.unsaved_text, &t.path) {
                (Some(text), p) => Document::restore_unsaved(text, p.clone(), syntax),
                (None, Some(p)) if p.is_file() => match Document::load(p) {
                    Ok(d) => d,
                    Err(_) => continue,
                },
                _ => continue,
            };
            let c = d.clamp(Pos::new(t.caret_line, t.caret_col));
            d.set_sels(vec![Sel::at(c)]);
            d.scroll_y = t.scroll_y;
            if d.path.is_none() {
                d.untitled_name = self.free_untitled_name();
            }
            self.tabs.push(d);
        }
        self.active = s.active.min(self.tabs.len().saturating_sub(1));
    }

    fn save_session(&mut self) {
        if self.shot.is_some() {
            return;
        }
        if let Err(e) = self.session().save() {
            eprintln!("session save failed: {e}");
        }
        if let Err(e) = self.settings.save() {
            eprintln!("settings save failed: {e}");
        }
    }

    fn load_demo(&mut self) {
        let py = "\"\"\"Inventory helpers for the shop demo.\"\"\"\nimport json\nfrom dataclasses import dataclass, field\n\n\n@dataclass\nclass Item:\n    name: str\n    price: float\n    tags: list = field(default_factory=list)\n\n    def label(self) -> str:\n        # show the price with two decimals\n        return f\"{self.name} (${self.price:.2f})\"\n\n\ndef load_items(path: str) -> list[Item]:\n    with open(path, encoding=\"utf-8\") as fh:\n        raw = json.load(fh)\n    return [Item(**row) for row in raw]\n\n\ndef total(items: list[Item], discount: float = 0.0) -> float:\n    subtotal = sum(item.price for item in items)\n    return round(subtotal * (1 - discount), 2)\n\n\nif __name__ == \"__main__\":\n    items = load_items(\"items.json\")\n    for item in items:\n        print(item.label())\n    print(\"Total:\", total(items, discount=0.1))\n";
        let cs = "using System;\n\nnamespace Shop\n{\n    // TODO: read prices from settings\n    public record Item(string Name, decimal Price);\n\n    public static class Pricing\n    {\n        public static decimal Total(Item[] items, decimal discount = 0m)\n        {\n            decimal sum = 0;\n            foreach (var item in items) sum += item.Price;\n            return Math.Round(sum * (1 - discount), 2);\n        }\n    }\n}\n";
        let ps = "param(\n    [Parameter(Mandatory)]\n    [string]$Path\n)\n\n# Copy the build to the share\nif (-not (Test-Path -LiteralPath $Path)) {\n    Write-Error \"Missing: $Path\"\n    exit 1\n}\nCopy-Item -Path $Path -Destination '\\\\server\\builds' -Force\n";
        let md = "# Notes\n\n- Ctrl+P opens any file\n- Ctrl+Shift+P runs any command\n- Ctrl+D picks the next match\n";
        let mut a = Document::from_text(py, "Python");
        a.untitled_name = "inventory.py".into();
        let mut b = Document::from_text(cs, "C# Enhanced");
        b.untitled_name = "Pricing.cs".into();
        let mut p = Document::from_text(ps, "PowerShell Enhanced");
        p.untitled_name = "deploy.ps1".into();
        let mut c = Document::from_text(md, "Markdown");
        c.untitled_name = "notes.md".into();
        // select "items" and add the next match, as multiple cursors would
        a.set_sels(vec![Sel::new(Pos::new(28, 4), Pos::new(28, 9))]);
        a.whole_word_next(true);
        a.add_next_occurrence();
        a.bookmarks.insert(11);
        self.tabs = vec![a, b, p, c];
        self.active = 0;
        // for checking other screens: LINEWRIGHT_DEMO="tab=1,packages"
        let demo = std::env::var("LINEWRIGHT_DEMO").unwrap_or_default();
        for part in demo.split(',') {
            if let Some(n) = part.strip_prefix("tab=").and_then(|n| n.parse::<usize>().ok()) {
                self.active = n.min(self.tabs.len() - 1);
            } else if part == "packages" {
                self.package_manager = true;
            } else if part == "managed" {
                self.policy = crate::policy::Policy { managed: true, updates: false, commands: false, packages: false };
            } else if part == "about" {
                self.about_open = true;
            } else if part == "light" {
                self.theme = Theme::paper();
                self.apply_visuals(&self.ctx.clone());
            }
        }
    }

    fn goto_line(&mut self, n: usize) {
        let d = &mut self.tabs[self.active];
        let line = n.saturating_sub(1).min(d.line_count() - 1);
        d.set_sels(vec![Sel::at(Pos::new(line, 0))]);
        d.break_undo_group();
        editor::center_on_caret(d, &self.editor, &self.settings);
    }

    fn check_disk(&mut self, now: f64) {
        if now - self.last_disk_check < 2.0 {
            return;
        }
        self.last_disk_check = now;
        let mut msgs = Vec::new();
        for d in &mut self.tabs {
            let Some(p) = d.path.clone() else { continue };
            let Ok(m) = std::fs::metadata(&p).and_then(|m| m.modified()) else { continue };
            if d.disk_mtime.is_some_and(|old| old != m) {
                if d.is_dirty() {
                    d.disk_mtime = Some(m);
                    msgs.push(format!("{} changed on disk (you have unsaved edits; File > Revert to load it)", d.title()));
                } else if d.reload().is_ok() {
                    msgs.push(format!("Reloaded {} (changed on disk)", d.title()));
                }
            }
        }
        if let Some(m) = msgs.pop() {
            self.set_status(m);
        }
    }

    /// Commands to run before a `--screenshot` is taken; ignored otherwise.
    pub fn show_in_screenshot(&mut self, commands: Vec<String>) {
        self.shot_commands = commands;
    }

    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        if self.shot.is_some() && self.frames == 30 {
            for id in std::mem::take(&mut self.shot_commands) {
                self.run(ctx, &id);
            }
        }
        let Some(shot) = &mut self.shot else { return };
        ctx.request_repaint();
        if self.frames >= 120 && !shot.requested {
            shot.requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = image {
            let [w, h] = img.size;
            let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
            let path = shot.path.clone();
            match image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
                Some(buf) => {
                    if let Some(dir) = path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    if let Err(e) = buf.save(&path) {
                        eprintln!("couldn't save screenshot: {e}");
                    }
                }
                None => eprintln!("screenshot had an unexpected size"),
            }
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if self.frames > 900 {
            eprintln!("no screenshot arrived");
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for LinewrightApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frames += 1;
        let now = self.started.elapsed().as_secs_f64();
        self.handle_screenshot(ctx);
        // files and folders dropped onto the window
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            match f.path {
                Some(p) if p.is_dir() => self.open_folder(p),
                Some(p) => {
                    self.open_path(&p);
                }
                None => {}
            }
        }
        if self.tabs.is_empty() {
            let d = self.new_doc();
            self.tabs.push(d);
        }
        self.active = self.active.min(self.tabs.len() - 1);
        self.sync_split();

        // closing the window
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            let dirty = self.tabs.iter().any(|d| d.is_dirty());
            if dirty && !self.settings.hot_exit && self.shot.is_none() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.confirm = Some(Confirm::Quit);
            } else {
                self.save_session();
            }
        }

        // switching away
        let focused = ctx.input(|i| i.focused);
        if self.had_focus && !focused && self.settings.save_on_focus_lost {
            for i in 0..self.tabs.len() {
                if self.tabs[i].is_dirty() && self.tabs[i].path.is_some() {
                    self.save_tab(i, false);
                }
            }
        }
        if !self.had_focus && focused {
            self.last_disk_check = 0.0;
        }
        self.had_focus = focused;
        if self.shot.is_none() {
            self.check_disk(now);
        }

        // who gets the keyboard
        let text_ids = [Id::new(OVERLAY_INPUT), Id::new(FIND_INPUT), Id::new(REPLACE_INPUT)];
        let focused_id = ctx.memory(|m| m.focused());
        let in_text_field = focused_id.is_some_and(|f| text_ids.contains(&f));
        if self.overlay.is_none() && !in_text_field && self.confirm.is_none() && focused_id != Some(self.editor_id) {
            ctx.memory_mut(|m| m.request_focus(self.editor_id));
        }
        ctx.memory_mut(|m| {
            m.set_focus_lock_filter(self.editor_id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true });
        });
        let editor_focus = self.overlay.is_none() && !in_text_field && self.confirm.is_none();
        self.apply_diagnostics();
        self.process_input(ctx, editor_focus);

        self.draw_panels(ctx);

        for cmd in std::mem::take(&mut self.pending) {
            if cmd == "__syntax_palette" {
                self.open_overlay(OverlayKind::Commands, "Set Syntax: ");
                continue;
            }
            self.run(ctx, &cmd);
        }

        let d = &self.tabs[self.active];
        let title = format!("{} — Linewright Code Editor", d.label());
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }
}

// ---------------------------------------------------------------- helpers

/// Extra folders Linewright skips when indexing (its own addition: the original relies on .gitignore).
const SKIP_DIRS: &[&str] = &["node_modules", "target", "bin", "obj", "dist", "build", ".venv", "venv", "__pycache__", ".idea", ".vs", ".next"];

fn read_dir_sorted(dir: &Path) -> Vec<(PathBuf, bool)> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<(PathBuf, bool)> = rd.filter_map(|e| e.ok()).map(|e| (e.path(), e.file_type().map(|t| t.is_dir()).unwrap_or(false))).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.file_name().map(|f| f.to_ascii_lowercase()).cmp(&b.0.file_name().map(|f| f.to_ascii_lowercase()))));
    v
}

fn index_folder(root: &Path, settings: &Settings) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for (p, is_dir) in read_dir_sorted(&dir) {
            if is_dir {
                let name = p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                let excluded = SKIP_DIRS.contains(&name.as_str()) || settings.folder_exclude_patterns.iter().any(|pat| Settings::matches_pattern(&name, pat));
                if !excluded {
                    stack.push(p);
                }
            } else {
                let name = p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                if settings.file_exclude_patterns.iter().any(|pat| Settings::matches_pattern(&name, pat)) {
                    continue;
                }
                out.push(p);
                if out.len() >= 30_000 {
                    return out;
                }
            }
        }
    }
    out
}

/// The system's fonts where there are any, with the chosen editor font ahead of them.
fn install_fonts(ctx: &egui::Context, chosen: Option<Vec<u8>>) {
    let mut fonts = egui::FontDefinitions::default();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let try_font = |name: &str| std::fs::read(Path::new(&windir).join("Fonts").join(name)).ok();
    if let Some(bytes) = try_font("consola.ttf").or_else(|| try_font("CascadiaMono.ttf")) {
        fonts.font_data.insert("mono".into(), Arc::new(egui::FontData::from_owned(bytes)));
        fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, "mono".into());
    }
    if let Some(bytes) = try_font("segoeui.ttf") {
        fonts.font_data.insert("ui".into(), Arc::new(egui::FontData::from_owned(bytes)));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "ui".into());
    }
    if let Some(bytes) = chosen {
        fonts.font_data.insert("chosen".into(), Arc::new(egui::FontData::from_owned(bytes)));
        fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, "chosen".into());
    }
    if let Some(bytes) = try_font("seguisym.ttf") {
        fonts.font_data.insert("symbols".into(), Arc::new(egui::FontData::from_owned(bytes)));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().push("symbols".into());
    }
    ctx.set_fonts(fonts);
}

fn welcome_doc() -> Document {
    // read with Unix line endings, whatever the checkout used
    let text = &include_str!("welcome.md").replace("\r\n", "\n");
    let mut d = Document::from_text(text, "Markdown");
    d.untitled_name = "Welcome".into();
    d
}

/// Finds "file.ext:12" or "file.ext(12," in a line of program output so it can be clicked.
fn parse_location(text: &str) -> Option<(PathBuf, usize)> {
    static RX: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let rx = RX.get_or_init(|| regex::Regex::new(r#"(?:File ")?([A-Za-z]:[\\/][^:"(]+?|[\w./\\-]+\.[A-Za-z0-9]+)(?:", line |:|\()(\d+)"#).expect("valid pattern"));
    let c = rx.captures(text)?;
    let p = PathBuf::from(c.get(1)?.as_str());
    let line = c.get(2)?.as_str().parse().ok()?;
    Some((p, line))
}

fn push_line(lines: &Arc<Mutex<Vec<OutLine>>>, l: OutLine) {
    if let Ok(mut v) = lines.lock() {
        v.push(l);
        if v.len() > 20_000 {
            v.drain(0..2_000);
        }
    }
}

fn find_regex(d: &Document, rx: &regex::Regex, from: Pos, backwards: bool) -> Option<(Pos, Pos)> {
    let n = d.line_count();
    for step in 0..=n {
        let line = if backwards { (from.line + n * 2 - step % n) % n } else { (from.line + step) % n };
        let hits = editor::line_matches(rx, &d.lines[line]);
        let pick = if backwards {
            hits.into_iter().rev().find(|&(s, len)| step != 0 || s + len <= from.col)
        } else {
            hits.into_iter().find(|&(s, _)| step != 0 || s >= from.col)
        };
        if let Some((s, len)) = pick {
            return Some((Pos::new(line, s), Pos::new(line, s + len)));
        }
    }
    None
}
