//! Packages inside the app: the Package Manager window, build systems from packages,
//! commands that package menus and palettes ask for, and Code Diagnostics results.

use std::path::{Path, PathBuf};
use std::time::Instant;

use eframe::egui::{self, Color32, RichText};

use super::commands::{shell_command, COMMANDS};
use super::*;
use crate::editor::CommentMarks;
use crate::packages::{self, BuildSystem, Origin, PackageCommand};

impl LinewrightApp {
    pub(crate) fn reload_packages(&mut self) {
        let (set, syntaxes) = packages::load(&self.settings.ignored_packages, self.policy.packages);
        crate::highlight::install(crate::highlight::Registry::build(syntaxes));
        self.packages = set;
        let reg = crate::highlight::registry();
        for d in &mut self.tabs {
            if reg.set.find_syntax_by_name(&d.syntax).is_some() {
                let s = d.syntax.clone();
                d.set_syntax(&s);
            } else {
                d.detect_syntax();
            }
        }
        let n = self.packages.packages.iter().filter(|p| p.enabled).count();
        let errors: usize = self.packages.packages.iter().map(|p| p.errors.len()).sum();
        let mut msg = format!("Packages reloaded: {n} on, {} languages", reg.names().len());
        if errors > 0 {
            msg.push_str(&format!(" · {errors} problem(s), see the Package Manager"));
        }
        self.set_status(msg);
    }

    pub(crate) fn comment_marks(&self) -> CommentMarks {
        let d = &self.tabs[self.active];
        CommentMarks::for_doc(d, self.packages.comment_marks(&d.scope()))
    }

    pub(crate) fn builds_for_active(&self) -> Vec<BuildSystem> {
        let scope = self.tabs[self.active].scope();
        self.packages.builds_for(&scope).into_iter().cloned().collect()
    }

    /// Commands that aren't in the main list: packages, diagnostics, snippets, preferences.
    pub(crate) fn run_extra(&mut self, ctx: &egui::Context, id: &str) {
        match id {
            "package_manager" => self.package_manager = true,
            "reload_packages" => self.reload_packages(),
            "open_packages_folder" => open_in_file_manager(&packages::user_dir()),
            "install_package" => {
                let picked = rfd::FileDialog::new()
                    .add_filter("Packages", &["sublime-package", "zip", "sublime-syntax", "tmLanguage", "tmPreferences", "sublime-snippet", "sublime-completions", "sublime-build", "sublime-settings", "sublime-commands"])
                    .pick_files();
                for p in picked.unwrap_or_default() {
                    self.install_one(&p);
                }
            }
            "add_package_folder" => {
                if let Some(p) = rfd::FileDialog::new().pick_folder() {
                    self.install_one(&p);
                }
            }
            "insert_snippet" => self.open_overlay(OverlayKind::Snippets, ""),
            "code_diagnostics_analyze" => {
                let path = self.tabs[self.active].path.clone();
                match path {
                    Some(p) => {
                        if self.tabs[self.active].is_dirty() {
                            let i = self.active;
                            self.save_tab(i, false);
                        } else if let Some(msg) = self.diagnostics.run(&p, &self.packages, false, ctx) {
                            self.set_status(msg);
                        }
                    }
                    None => self.set_status("Save the file first, then analyze it"),
                }
            }
            "code_diagnostics_clear" => self.tabs[self.active].issues.clear(),
            "toggle_auto_complete" => {
                self.settings.auto_complete = !self.settings.auto_complete;
                let on = self.settings.auto_complete;
                self.set_status(if on { "Auto-complete on" } else { "Auto-complete off" });
            }
            _ => {}
        }
    }

    fn install_one(&mut self, p: &Path) {
        if !self.policy.packages {
            return self.set_status("Installing packages is turned off by your organisation");
        }
        match packages::install_from(p) {
            Ok(msg) => {
                self.reload_packages();
                self.set_status(msg);
            }
            Err(e) => self.set_status(e),
        }
    }

    /// Runs a command a package menu or .sublime-commands file asks for.
    pub(crate) fn package_command(&mut self, ctx: &egui::Context, c: &PackageCommand) {
        let arg = |k: &str| c.args.get(k).and_then(|v| v.as_str()).map(str::to_string);
        let id: Option<String> = match c.command.as_str() {
            "toggle_comment" => Some(if c.args.get("block").and_then(|v| v.as_bool()).unwrap_or(false) { "toggle_block_comment".into() } else { "toggle_comment".into() }),
            "insert_snippet" => {
                if let Some(contents) = arg("contents") {
                    self.insert_snippet(&contents, None);
                }
                return;
            }
            "build" => {
                self.run_build(ctx, arg("variant"));
                return;
            }
            "show_overlay" => match arg("overlay").as_deref() {
                Some("command_palette") => Some("command_palette".into()),
                Some("goto") => Some(if arg("text").as_deref() == Some(":") { "goto_line".into() } else if arg("text").as_deref() == Some("@") { "goto_symbol".into() } else { "goto_anything".into() }),
                _ => None,
            },
            "show_panel" => match arg("panel").as_deref() {
                Some("find") => Some("find".into()),
                Some("replace") => Some("replace".into()),
                Some("find_in_files") => Some("find_in_files".into()),
                Some(p) if p.starts_with("output.") => Some("toggle_output".into()),
                _ => None,
            },
            "swap_line_up" => Some("move_line_up".into()),
            "swap_line_down" => Some("move_line_down".into()),
            "find_under_expand" => Some("expand_word".into()),
            "find_all_under" => Some("select_all_occurrences".into()),
            "split_selection_into_lines" => Some("split_lines".into()),
            "toggle_side_bar" => Some("toggle_sidebar".into()),
            "toggle_full_screen" => Some("fullscreen".into()),
            "toggle_distraction_free" => Some("distraction_free".into()),
            "increase_font_size" => Some("zoom_in".into()),
            "decrease_font_size" => Some("zoom_out".into()),
            "reset_font_size" => Some("zoom_reset".into()),
            "prompt_open_file" => Some("open_file".into()),
            "prompt_open_folder" => Some("open_folder".into()),
            "prompt_save_as" => Some("save_as".into()),
            "close" | "close_file" => Some("close_tab".into()),
            "reopen_last_file" => Some("reopen_closed".into()),
            "unindent" => Some("outdent".into()),
            "expand_selection" if arg("to").as_deref() == Some("line") => Some("select_line".into()),
            "expand_selection" if arg("to").as_deref() == Some("brackets") => Some("select_brackets".into()),
            "move_to" if arg("to").as_deref() == Some("brackets") => Some("jump_bracket".into()),
            "cancel_build" => Some("cancel_build".into()),
            "sort_lines" if c.args.get("case_sensitive").and_then(|v| v.as_bool()).unwrap_or(false) => Some("sort_lines_case".into()),
            "open_dir" => {
                if let Some(d) = arg("dir") {
                    open_in_file_manager(Path::new(&self.packages.resolve_packages_path(&d)));
                }
                return;
            }
            other => Some(other.to_string()),
        };
        match id {
            Some(id) if Self::known_command(&id) => self.run(ctx, &id),
            _ => self.set_status(format!("“{}” comes from a Python plugin, which Linewright doesn't run", c.command)),
        }
    }

    pub(crate) fn known_command(id: &str) -> bool {
        COMMANDS.iter().any(|c| c.0 == id) || matches!(id, "toggle_block_comment" | "skip_occurrence")
    }

    // ------------------------------------------------------------ builds

    /// Runs the current file: a package build system that fits its syntax (the one named,
    /// the one used last, or the first), otherwise the language's built-in run command.
    pub(crate) fn run_build(&mut self, ctx: &egui::Context, choice: Option<String>) {
        // package commands come straight here, not through run()
        if !self.policy.commands {
            return self.set_status("Running programs is turned off by your organisation");
        }
        let i = self.active;
        if (self.tabs[i].path.is_none() || self.tabs[i].is_dirty()) && !self.save_tab(i, false) {
            return;
        }
        let Some(path) = self.tabs[i].path.clone() else { return };
        if self.output.running.lock().map(|r| *r).unwrap_or(false) {
            self.set_status("Something is already running (Ctrl+Alt+B stops it)");
            return;
        }
        let syntax = self.tabs[i].syntax.clone();
        let builds = self.builds_for_active();
        let wanted = choice.clone().or_else(|| self.last_build.get(&syntax).cloned());
        let pick = match &wanted {
            Some(name) if name.is_empty() => None, // "built in" chosen
            Some(name) => builds.iter().find(|b| &b.name == name).or(builds.first()),
            None => builds.first(),
        };
        if let Some(c) = choice {
            self.last_build.insert(syntax, c);
        }
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
        let (title, cmd, file_regex, base) = match pick {
            Some(b) => {
                let vars = |s: &str| self.expand_vars(s, &path);
                let wd = b.working_dir.as_deref().map(vars).map(PathBuf::from).unwrap_or_else(|| dir.clone());
                let (shown, mut cmd) = if let Some(args) = &b.cmd {
                    let args: Vec<String> = args.iter().map(|a| vars(a)).collect();
                    let Some(prog) = args.first().cloned() else {
                        self.set_status(format!("Build system {} has an empty cmd", b.name));
                        return;
                    };
                    let mut c = std::process::Command::new(&prog);
                    c.args(&args[1..]);
                    #[cfg(windows)]
                    {
                        use std::os::windows::process::CommandExt;
                        c.creation_flags(0x0800_0000);
                    }
                    (args.join(" "), c)
                } else if let Some(sc) = &b.shell_cmd {
                    let line = vars(sc);
                    (line.clone(), shell_command(&line))
                } else {
                    self.set_status(format!("Build system {} has no command", b.name));
                    return;
                };
                for (k, v) in &b.env {
                    cmd.env(k, vars(v));
                }
                cmd.current_dir(&wd);
                (format!("{}: {shown}", b.name), cmd, b.file_regex.clone(), wd)
            }
            None => {
                let lang = self.tabs[i].language();
                let Some(template) = lang.build else {
                    let name = lang.name;
                    self.set_status(format!("No run command or build system for {name} files"));
                    return;
                };
                let line = template.replace("{file}", &format!("\"{}\"", path.display()));
                let mut cmd = shell_command(&line);
                cmd.current_dir(&dir);
                (format!("Run: {line}"), cmd, None, dir.clone())
            }
        };
        self.spawn_output(ctx, title, cmd, file_regex, base);
    }

    /// $file, $file_path, $file_name, $file_base_name, $file_extension, $folder, $packages.
    fn expand_vars(&self, s: &str, file: &Path) -> String {
        let folder = self.folder.clone().or_else(|| file.parent().map(Path::to_path_buf)).unwrap_or_default();
        let name = file.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
        let base = file.file_stem().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
        let ext = file.extension().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
        let fp = file.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        let s = s.replace("${", "$").replace('}', "");
        let s = if s.starts_with("$packages") { self.packages.resolve_packages_path(&s) } else { s.replace("$packages", &packages::user_dir().to_string_lossy()) };
        s.replace("$file_path", &fp)
            .replace("$file_name", &name)
            .replace("$file_base_name", &base)
            .replace("$file_extension", &ext)
            .replace("$file", &file.to_string_lossy())
            .replace("$folder", &folder.to_string_lossy())
            .replace("$project_path", &folder.to_string_lossy())
    }

    fn spawn_output(&mut self, ctx: &egui::Context, title: String, mut cmd: std::process::Command, file_regex: Option<String>, base: PathBuf) {
        self.output.visible = true;
        self.output.title = title.clone();
        self.output.scroll_to_end = true;
        self.output.base_dir = Some(base);
        let lines = self.output.lines.clone();
        if let Ok(mut l) = lines.lock() {
            l.clear();
            l.push(OutLine { text: format!("> {title}"), target: None, error: false });
        }
        cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).stdin(std::process::Stdio::null());
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                push_line(&lines, OutLine { text: format!("Couldn't start: {e}"), target: None, error: true });
                return;
            }
        };
        let started = Instant::now();
        let child_slot = self.output.child.clone();
        let running = self.output.running.clone();
        if let Ok(mut r) = running.lock() {
            *r = true;
        }
        let streams: Vec<(Box<dyn std::io::Read + Send>, bool)> = [
            child.stdout.take().map(|o| (Box::new(o) as Box<dyn std::io::Read + Send>, false)),
            child.stderr.take().map(|e| (Box::new(e) as Box<dyn std::io::Read + Send>, true)),
        ]
        .into_iter()
        .flatten()
        .collect();
        if let Ok(mut c) = child_slot.lock() {
            *c = Some(child);
        }
        let mut readers = Vec::new();
        for (stream, is_err) in streams {
            let lines = lines.clone();
            let ctx = ctx.clone();
            let rx = file_regex.as_deref().and_then(|r| fancy_regex::Regex::new(r).ok());
            readers.push(std::thread::spawn(move || {
                use std::io::BufRead;
                let reader = std::io::BufReader::new(stream);
                for line in reader.split(b'\n').map_while(Result::ok) {
                    let text = String::from_utf8_lossy(&line).trim_end_matches('\r').to_string();
                    let target = match &rx {
                        Some(rx) => rx.captures(&text).ok().flatten().and_then(|c| Some((PathBuf::from(c.get(1)?.as_str()), c.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(1)))),
                        None => parse_location(&text),
                    };
                    push_line(&lines, OutLine { text, target, error: is_err });
                    ctx.request_repaint();
                }
            }));
        }
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for r in readers {
                let _ = r.join();
            }
            let status = child_slot.lock().ok().and_then(|mut c| c.take()).and_then(|mut ch| ch.wait().ok());
            let code = status.and_then(|s| s.code());
            let secs = started.elapsed().as_secs_f32();
            let msg = match code {
                Some(c) => format!("[Finished in {secs:.1}s with exit code {c}]"),
                None => format!("[Stopped after {secs:.1}s]"),
            };
            push_line(&lines, OutLine { text: msg, target: None, error: code != Some(0) });
            if let Ok(mut r) = running.lock() {
                *r = false;
            }
            ctx.request_repaint();
        });
    }

    // ------------------------------------------------------------ diagnostics

    pub(crate) fn apply_diagnostics(&mut self) {
        for r in self.diagnostics.poll() {
            let name = r.path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
            if let Some(i) = self.tab_for_path(&r.path) {
                self.tabs[i].issues = r.issues.clone();
            }
            if !r.issues.is_empty() || r.tool_error {
                let lines = self.output.lines.clone();
                if let Ok(mut l) = lines.lock() {
                    l.clear();
                    for text in r.output.lines() {
                        let target = crate::diagnostics::parse(text, &r.path).first().map(|i| (r.path.clone(), i.line + 1));
                        let error = text.contains(": error ");
                        l.push(OutLine { text: text.to_string(), target, error });
                    }
                }
                self.output.title = format!("Code Diagnostics: {name}");
                self.output.base_dir = r.path.parent().map(Path::to_path_buf);
                self.output.scroll_to_end = true;
                if r.show_panel {
                    self.output.visible = true;
                }
            }
            self.set_status(format!("Code diagnostics: {} issue(s) in {name}", r.issues.len()));
        }
    }

    // ------------------------------------------------------------ Package Manager window

    pub(crate) fn package_manager_ui(&mut self, ctx: &egui::Context) {
        if !self.package_manager {
            return;
        }
        let mut open = true;
        let mut action: Option<(&'static str, String)> = None;
        let t = self.theme.clone();
        let allowed = self.policy.packages;
        let off = "Turned off by your organisation";
        let reg = crate::highlight::registry();
        let languages = reg.names().len();
        egui::Window::new("Package Manager").open(&mut open).default_size([640.0, 520.0]).resizable(true).collapsible(false).show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(allowed, egui::Button::new("Install Package…")).on_hover_text("A .sublime-package or .zip, or single package files").on_disabled_hover_text(off).clicked() {
                    action = Some(("cmd", "install_package".into()));
                }
                if ui.add_enabled(allowed, egui::Button::new("Add Package Folder…")).on_disabled_hover_text(off).clicked() {
                    action = Some(("cmd", "add_package_folder".into()));
                }
                if ui.button("Open Packages Folder").clicked() {
                    action = Some(("cmd", "open_packages_folder".into()));
                }
                if ui.button("Reload").clicked() {
                    action = Some(("cmd", "reload_packages".into()));
                }
            });
            ui.label(RichText::new(format!("{languages} languages are available. Packages add syntaxes, snippets, completions, build systems, settings and menu commands in the same formats Sublime Text packages use. Python plugins are listed but not run.")).color(t.chrome_text).size(12.0));
            ui.separator();
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for p in &self.packages.packages {
                    ui.horizontal(|ui| {
                        let mut on = p.enabled;
                        if ui.checkbox(&mut on, RichText::new(&p.name).strong()).on_hover_text("Turn this package on or off").changed() {
                            action = Some(("toggle", p.name.clone()));
                        }
                        ui.label(RichText::new(p.origin.label()).color(t.chrome_text).size(11.5));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if p.origin != Origin::BuiltIn && p.name != "User" && ui.small_button("Remove").clicked() {
                                action = Some(("remove", p.name.clone()));
                            }
                            if ui.small_button("Open").on_hover_text(p.root.display().to_string()).clicked() {
                                action = Some(("open", p.root.display().to_string()));
                            }
                        });
                    });
                    let mut parts = Vec::new();
                    if !p.syntaxes.is_empty() {
                        parts.push(format!("syntax: {}", p.syntaxes.join(", ")));
                    }
                    if p.snippets > 0 {
                        parts.push(format!("{} snippet(s)", p.snippets));
                    }
                    if !p.builds.is_empty() {
                        parts.push(format!("build: {}", p.builds.join(", ")));
                    }
                    if !p.settings.is_empty() {
                        parts.push(format!("settings: {}", p.settings.join(", ")));
                    }
                    if p.commands > 0 {
                        parts.push(format!("{} menu/palette command(s)", p.commands));
                    }
                    if p.name == "Code Diagnostics" {
                        parts.push("runs natively (checks .ps1 on save, .cs when asked)".into());
                    } else if !p.python.is_empty() {
                        parts.push(format!("{} Python plugin file(s), not run", p.python.len()));
                    }
                    if parts.is_empty() {
                        parts.push(if p.enabled { format!("{} file(s)", p.files) } else { "turned off".into() });
                    }
                    ui.label(RichText::new(parts.join(" · ")).size(12.0).color(t.sidebar_text));
                    for e in &p.errors {
                        ui.label(RichText::new(format!("⚠ {e}")).size(11.5).color(Color32::from_rgb(0xe8, 0x7a, 0x6a)));
                    }
                    ui.add_space(6.0);
                }
            });
        });
        if !open {
            self.package_manager = false;
        }
        match action {
            Some(("cmd", id)) => self.run(ctx, &id),
            Some(("toggle", name)) => {
                if let Some(pos) = self.settings.ignored_packages.iter().position(|n| n == &name) {
                    self.settings.ignored_packages.remove(pos);
                } else {
                    self.settings.ignored_packages.push(name);
                }
                let _ = self.settings.save();
                self.reload_packages();
            }
            Some(("remove", name)) => {
                let sure = rfd::MessageDialog::new()
                    .set_title("Remove package")
                    .set_description(format!("Remove the package \"{name}\"? Its files are deleted from your packages folder."))
                    .set_buttons(rfd::MessageButtons::YesNo)
                    .show();
                if sure != rfd::MessageDialogResult::Yes {
                    return;
                }
                if let Some(p) = self.packages.package(&name).cloned() {
                    match packages::remove(&p) {
                        Ok(()) => {
                            self.reload_packages();
                            self.set_status(format!("Removed {name}"));
                        }
                        Err(e) => self.set_status(e),
                    }
                }
            }
            Some(("open", path)) => open_in_file_manager(Path::new(&path)),
            _ => {}
        }
    }
}

/// Shows a folder in Explorer / Finder / the desktop's file manager.
pub(crate) fn open_in_file_manager(p: &Path) {
    let _ = std::fs::create_dir_all(p);
    let prog = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(e) = std::process::Command::new(prog).arg(p).spawn() {
        eprintln!("couldn't open {}: {e}", p.display());
    }
}
