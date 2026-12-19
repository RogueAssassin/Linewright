//! Packages: folders (or .sublime-package archives) of syntaxes, snippets, completions,
//! build systems, settings, menus and command-palette entries, in the same file formats
//! Sublime Text packages use, so existing packages can be dropped in.
//!
//! Where they come from, in load order (a later package with the same name replaces an
//! earlier one): the built-in packages compiled into the program (app/packages), archives
//! in "Installed Packages", folders in "Packages", and finally Packages/User.
//! Python plugins are listed but not run; Code Diagnostics is built in natively instead.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use include_dir::{include_dir, Dir};
use serde_json::Value;
use syntect::parsing::SyntaxDefinition;

use crate::formats::{self, Preferences};
use crate::settings::config_dir;

static BUILTIN: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/packages");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    BuiltIn,
    Archive,
    Folder,
}

impl Origin {
    pub fn label(self) -> &'static str {
        match self {
            Origin::BuiltIn => "Built-in",
            Origin::Archive => "Installed",
            Origin::Folder => "Your packages",
        }
    }
}

#[derive(Clone)]
pub struct Package {
    pub name: String,
    pub origin: Origin,
    /// Where its files are on disk (built-in and archive packages are unpacked to a cache).
    pub root: PathBuf,
    pub enabled: bool,
    pub files: usize,
    pub syntaxes: Vec<String>,
    pub snippets: usize,
    pub builds: Vec<String>,
    pub settings: Vec<String>,
    pub commands: usize,
    pub python: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Clone)]
pub struct Snippet {
    pub trigger: String,
    pub description: String,
    pub contents: String,
    pub scope: String,
    pub package: String,
}

#[derive(Clone)]
pub struct BuildSystem {
    pub name: String,
    pub package: String,
    pub cmd: Option<Vec<String>>,
    pub shell_cmd: Option<String>,
    pub selector: String,
    pub working_dir: Option<String>,
    pub file_regex: Option<String>,
    pub env: Vec<(String, String)>,
}

#[derive(Clone)]
pub struct PackageCommand {
    pub caption: String,
    pub command: String,
    pub args: Value,
    pub package: String,
}

#[derive(Default)]
pub struct PackageSet {
    pub packages: Vec<Package>,
    pub snippets: Vec<Snippet>,
    pub builds: Vec<BuildSystem>,
    pub commands: Vec<PackageCommand>,
    pub prefs: Vec<Preferences>,
    /// Merged settings files by file name ("Code Diagnostics.sublime-settings").
    pub settings: HashMap<String, Value>,
}

pub fn user_dir() -> PathBuf {
    let d = config_dir().join("Packages");
    let _ = std::fs::create_dir_all(d.join("User"));
    d
}

pub fn installed_dir() -> PathBuf {
    let d = config_dir().join("Installed Packages");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn cache_dir(kind: &str) -> PathBuf {
    config_dir().join("Cache").join(kind)
}

type Files = Vec<(String, Vec<u8>)>;

/// Loads every package. Returns them and the syntax definitions they add.
/// `extra` is false where an administrator allows only the built-in packages.
pub fn load(ignored: &[String], extra: bool) -> (PackageSet, Vec<(String, SyntaxDefinition)>) {
    let mut sources: Vec<(String, Origin, PathBuf, Files)> = Vec::new();

    // 1. built in (compiled into the program), unpacked so their scripts can run
    let cache = cache_dir("Built-in Packages");
    for dir in BUILTIN.dirs() {
        let name = dir.path().to_string_lossy().to_string();
        let mut files = Vec::new();
        collect_embedded(dir, dir.path(), &mut files);
        let root = cache.join(&name);
        unpack(&root, &files);
        sources.push((name, Origin::BuiltIn, root, files));
    }
    // 2. archives (.sublime-package)
    if let Some(Ok(rd)) = extra.then(|| std::fs::read_dir(installed_dir())) {
        let mut paths: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("sublime-package") || e.eq_ignore_ascii_case("zip"))).collect();
        paths.sort();
        for p in paths {
            let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            match read_archive(&p) {
                Ok(files) => {
                    let root = cache_dir("Installed Packages").join(&name);
                    unpack(&root, &files);
                    sources.push((name, Origin::Archive, root, files));
                }
                Err(e) => sources.push((name, Origin::Archive, p.clone(), vec![("__error__".into(), e.into_bytes())])),
            }
        }
    }
    // 3. folders, with User last
    let udir = user_dir();
    if let Some(Ok(rd)) = extra.then(|| std::fs::read_dir(&udir)) {
        let mut dirs: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect();
        dirs.sort_by_key(|p| (p.file_name().is_some_and(|n| n == "User"), p.clone()));
        for d in dirs {
            let name = d.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let mut files = Vec::new();
            collect_folder(&d, &d, &mut files);
            sources.push((name, Origin::Folder, d, files));
        }
    }

    // a later package with the same name replaces an earlier one
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut ordered: Vec<Option<(String, Origin, PathBuf, Files)>> = Vec::new();
    for s in sources {
        if let Some(&i) = seen.get(&s.0) {
            ordered[i] = None;
        }
        seen.insert(s.0.clone(), ordered.len());
        ordered.push(Some(s));
    }

    let mut set = PackageSet::default();
    let mut syntaxes = Vec::new();
    for (name, origin, root, files) in ordered.into_iter().flatten() {
        let enabled = !ignored.iter().any(|i| i == &name);
        let mut pkg = Package { name: name.clone(), origin, root: root.clone(), enabled, files: files.len(), syntaxes: vec![], snippets: 0, builds: vec![], settings: vec![], commands: 0, python: vec![], errors: vec![] };
        if enabled {
            read_package(&mut pkg, &files, &mut set, &mut syntaxes);
        }
        set.packages.push(pkg);
    }
    (set, syntaxes)
}

fn collect_embedded(dir: &Dir<'static>, base: &Path, out: &mut Files) {
    for f in dir.files() {
        let rel = f.path().strip_prefix(base).unwrap_or(f.path()).to_string_lossy().replace('\\', "/");
        out.push((rel, f.contents().to_vec()));
    }
    for d in dir.dirs() {
        collect_embedded(d, base, out);
    }
}

fn collect_folder(dir: &Path, base: &Path, out: &mut Files) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.filter_map(|e| e.ok()) {
        let p = e.path();
        if out.len() >= 3000 {
            return;
        }
        if p.is_dir() {
            let n = e.file_name().to_string_lossy().to_string();
            if !n.starts_with('.') && n != "__pycache__" {
                collect_folder(&p, base, out);
            }
        } else if e.metadata().map(|m| m.len() < 8_000_000).unwrap_or(false) {
            if let Ok(bytes) = std::fs::read(&p) {
                let rel = p.strip_prefix(base).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                out.push((rel, bytes));
            }
        }
    }
}

fn read_archive(p: &Path) -> Result<Files, String> {
    let f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for i in 0..z.len().min(5000) {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        if e.is_dir() || e.size() > 8_000_000 {
            continue;
        }
        let Some(name) = e.enclosed_name() else { continue };
        let rel = name.to_string_lossy().replace('\\', "/");
        let mut buf = Vec::new();
        std::io::Read::read_to_end(&mut e, &mut buf).map_err(|e| e.to_string())?;
        out.push((rel, buf));
    }
    Ok(out)
}

/// Writes files under `root` when they differ, so build scripts can run from disk.
fn unpack(root: &Path, files: &Files) {
    for (rel, bytes) in files {
        if rel.contains("..") {
            continue;
        }
        let p = root.join(rel);
        if std::fs::read(&p).map(|b| &b == bytes).unwrap_or(false) {
            continue;
        }
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(e) = std::fs::write(&p, bytes) {
            eprintln!("couldn't unpack {}: {e}", p.display());
        }
    }
}

fn read_package(pkg: &mut Package, files: &Files, set: &mut PackageSet, syntaxes: &mut Vec<(String, SyntaxDefinition)>) {
    for (rel, bytes) in files {
        if rel == "__error__" {
            pkg.errors.push(String::from_utf8_lossy(bytes).to_string());
            continue;
        }
        let file = rel.rsplit('/').next().unwrap_or(rel);
        let stem = file.rsplit_once('.').map(|(s, _)| s).unwrap_or(file);
        let ext = file.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
        let text = || String::from_utf8_lossy(bytes).trim_start_matches('\u{feff}').to_string();
        let mut fail = |what: &str, e: String| pkg.errors.push(format!("{rel}: {what}: {e}"));
        match ext.as_str() {
            "sublime-syntax" => match SyntaxDefinition::load_from_str(&text(), true, Some(stem)) {
                Ok(def) => {
                    pkg.syntaxes.push(def.name.clone());
                    syntaxes.push((pkg.name.clone(), def));
                }
                Err(e) => fail("syntax", e.to_string()),
            },
            "tmlanguage" => match formats::tmlanguage_to_syntax(bytes, stem).and_then(|y| SyntaxDefinition::load_from_str(&y, true, Some(stem)).map_err(|e| e.to_string())) {
                Ok(def) => {
                    pkg.syntaxes.push(def.name.clone());
                    syntaxes.push((pkg.name.clone(), def));
                }
                Err(e) => fail("grammar", e),
            },
            "tmpreferences" => match formats::read_tmpreferences(bytes) {
                Ok(p) => set.prefs.push(p),
                Err(e) => fail("preferences", e),
            },
            "sublime-snippet" => {
                if let Some((trigger, description, contents, scope)) = formats::read_snippet(&text()) {
                    set.snippets.push(Snippet { trigger, description: if description.is_empty() { stem.to_string() } else { description }, contents, scope, package: pkg.name.clone() });
                    pkg.snippets += 1;
                } else {
                    fail("snippet", "no <content>".into());
                }
            }
            "sublime-completions" => match formats::parse_relaxed_json(&text()) {
                Ok(v) => {
                    let scope = v.get("scope").and_then(Value::as_str).unwrap_or("").to_string();
                    for c in v.get("completions").and_then(Value::as_array).into_iter().flatten() {
                        let (trig, contents, ann) = match c {
                            Value::String(s) => (s.clone(), s.clone(), String::new()),
                            Value::Object(o) => (
                                o.get("trigger").and_then(Value::as_str).unwrap_or("").to_string(),
                                o.get("contents").and_then(Value::as_str).unwrap_or("").to_string(),
                                o.get("annotation").and_then(Value::as_str).unwrap_or("").to_string(),
                            ),
                            _ => continue,
                        };
                        let (trigger, desc) = match trig.split_once('\t') {
                            Some((t, d)) => (t.to_string(), d.to_string()),
                            None => (trig.clone(), ann),
                        };
                        if trigger.is_empty() {
                            continue;
                        }
                        set.snippets.push(Snippet { trigger, description: desc, contents, scope: scope.clone(), package: pkg.name.clone() });
                        pkg.snippets += 1;
                    }
                }
                Err(e) => fail("completions", e),
            },
            "sublime-build" => match formats::parse_relaxed_json(&text()) {
                Ok(v) => {
                    let base = build_from(&v, stem, pkg, None);
                    let variants: Vec<Value> = v.get("variants").and_then(Value::as_array).cloned().unwrap_or_default();
                    pkg.builds.push(base.name.clone());
                    for var in variants {
                        let vname = var.get("name").and_then(Value::as_str).unwrap_or("Variant");
                        let b = build_from(&var, &format!("{stem} - {vname}"), pkg, Some(&base));
                        pkg.builds.push(b.name.clone());
                        set.builds.push(b);
                    }
                    set.builds.push(base);
                }
                Err(e) => fail("build system", e),
            },
            "sublime-settings" => match formats::parse_relaxed_json(&text()) {
                Ok(Value::Object(o)) => {
                    let entry = set.settings.entry(file.to_string()).or_insert_with(|| Value::Object(Default::default()));
                    if let Value::Object(m) = entry {
                        m.extend(o);
                    }
                    pkg.settings.push(file.to_string());
                }
                Ok(_) => fail("settings", "not an object".into()),
                Err(e) => fail("settings", e),
            },
            "sublime-menu" if file.eq_ignore_ascii_case("Main.sublime-menu") || file.eq_ignore_ascii_case("Context.sublime-menu") => match formats::parse_relaxed_json(&text()) {
                Ok(v) => {
                    let n = set.commands.len();
                    walk_menu(&v, &mut Vec::new(), &pkg.name, &mut set.commands);
                    pkg.commands += set.commands.len() - n;
                }
                Err(e) => fail("menu", e),
            },
            "sublime-commands" => match formats::parse_relaxed_json(&text()) {
                Ok(v) => {
                    for c in v.as_array().into_iter().flatten() {
                        let (Some(caption), Some(command)) = (c.get("caption").and_then(Value::as_str), c.get("command").and_then(Value::as_str)) else { continue };
                        set.commands.push(PackageCommand { caption: caption.to_string(), command: command.to_string(), args: c.get("args").cloned().unwrap_or(Value::Null), package: pkg.name.clone() });
                        pkg.commands += 1;
                    }
                }
                Err(e) => fail("commands", e),
            },
            "py" => pkg.python.push(rel.clone()),
            _ => {}
        }
    }
}

fn build_from(v: &Value, name: &str, pkg: &Package, base: Option<&BuildSystem>) -> BuildSystem {
    let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let cmd = v.get("cmd").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>());
    let shell_cmd = s("shell_cmd");
    let env = v.get("env").and_then(Value::as_object).map(|o| o.iter().filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string()))).collect()).unwrap_or_default();
    let (cmd, shell_cmd) = if cmd.is_none() && shell_cmd.is_none() { (base.and_then(|b| b.cmd.clone()), base.and_then(|b| b.shell_cmd.clone())) } else { (cmd, shell_cmd) };
    BuildSystem {
        name: name.to_string(),
        package: pkg.name.clone(),
        cmd,
        shell_cmd,
        selector: s("selector").or_else(|| base.map(|b| b.selector.clone())).unwrap_or_default(),
        working_dir: s("working_dir").or_else(|| base.and_then(|b| b.working_dir.clone())),
        file_regex: s("file_regex").or_else(|| base.and_then(|b| b.file_regex.clone())),
        env,
    }
}

fn walk_menu(v: &Value, path: &mut Vec<String>, pkg: &str, out: &mut Vec<PackageCommand>) {
    for item in v.as_array().into_iter().flatten() {
        let caption = item.get("caption").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| item.get("id").and_then(Value::as_str).unwrap_or("").to_string());
        if let Some(children) = item.get("children") {
            path.push(caption);
            walk_menu(children, path, pkg, out);
            path.pop();
        } else if let Some(cmd) = item.get("command").and_then(Value::as_str) {
            if caption.is_empty() || caption == "-" {
                continue;
            }
            let mut full: Vec<String> = path.iter().filter(|p| !p.is_empty()).cloned().collect();
            full.push(caption);
            out.push(PackageCommand { caption: full.join(" › "), command: cmd.to_string(), args: item.get("args").cloned().unwrap_or(Value::Null), package: pkg.to_string() });
        }
    }
}

impl PackageSet {
    /// A merged package setting, e.g. ("Code Diagnostics.sublime-settings", "enabled").
    pub fn setting(&self, file: &str, key: &str) -> Option<&Value> {
        self.settings.get(file)?.get(key)
    }

    pub fn package(&self, name: &str) -> Option<&Package> {
        self.packages.iter().find(|p| p.name == name)
    }

    /// Resolves "$packages/<Package>/rest" to wherever that package's files are on disk.
    pub fn resolve_packages_path(&self, s: &str) -> String {
        let user = user_dir();
        let Some(rest) = s.strip_prefix("$packages") else {
            return s.replace("$packages", &user.to_string_lossy());
        };
        let rest = rest.trim_start_matches(['/', '\\']);
        let (pkg, tail) = rest.split_once(['/', '\\']).unwrap_or((rest, ""));
        if let Some(p) = self.package(pkg) {
            return p.root.join(tail).to_string_lossy().to_string();
        }
        user.join(rest).to_string_lossy().to_string()
    }

    /// Comment marks for a syntax scope from package preferences (most specific wins).
    pub fn comment_marks(&self, scope: &str) -> (Option<String>, Option<(String, String)>) {
        let mut line = None;
        let mut block = None;
        for p in &self.prefs {
            if p.scope.is_empty() || !crate::highlight::selector_matches(&p.scope, scope) {
                continue;
            }
            if p.line_comment.is_some() {
                line = p.line_comment.clone();
            }
            if p.block_comment.is_some() {
                block = p.block_comment.clone();
            }
        }
        (line, block)
    }

    pub fn snippets_for(&self, scope: &str) -> Vec<&Snippet> {
        self.snippets.iter().filter(|s| crate::highlight::selector_matches(&s.scope, scope)).collect()
    }

    pub fn builds_for(&self, scope: &str) -> Vec<&BuildSystem> {
        self.builds.iter().filter(|b| !b.selector.is_empty() && crate::highlight::selector_matches(&b.selector, scope)).collect()
    }
}

/// Adds a package from a folder, a .sublime-package/.zip archive, or a single package file.
pub fn install_from(src: &Path) -> Result<String, String> {
    let name = src.file_stem().map(|s| s.to_string_lossy().to_string()).ok_or("no file name")?;
    if src.is_dir() {
        let dest = user_dir().join(src.file_name().ok_or("no folder name")?);
        copy_dir(src, &dest).map_err(|e| e.to_string())?;
        return Ok(format!("Added package folder \"{}\"", dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
    }
    let ext = src.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ext == "sublime-package" || ext == "zip" {
        let dest = installed_dir().join(format!("{name}.sublime-package"));
        std::fs::copy(src, &dest).map_err(|e| e.to_string())?;
        return Ok(format!("Installed package \"{name}\""));
    }
    let known = ["sublime-syntax", "tmlanguage", "tmpreferences", "sublime-snippet", "sublime-completions", "sublime-build", "sublime-settings", "sublime-commands"];
    if known.contains(&ext.as_str()) {
        let dest = user_dir().join("User").join(src.file_name().ok_or("no file name")?);
        std::fs::copy(src, &dest).map_err(|e| e.to_string())?;
        return Ok(format!("Added {} to your User package", dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
    }
    Err(format!("{} isn't a package (pick a folder, a .sublime-package, or a package file)", src.display()))
}

/// Removes a package the person added (built-in ones can only be disabled).
pub fn remove(pkg: &Package) -> Result<(), String> {
    match pkg.origin {
        Origin::BuiltIn => Err("Built-in packages can be turned off but not removed".into()),
        Origin::Folder => {
            if pkg.name == "User" {
                return Err("The User package holds your own settings and can't be removed".into());
            }
            std::fs::remove_dir_all(user_dir().join(&pkg.name)).map_err(|e| e.to_string())
        }
        Origin::Archive => std::fs::remove_file(installed_dir().join(format!("{}.sublime-package", pkg.name))).map_err(|e| e.to_string()),
    }
}

fn copy_dir(src: &Path, dest: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dest)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let p = e.path();
        let d = dest.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &d)?;
        } else {
            std::fs::copy(&p, &d)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archives_are_read_without_escaping_their_folder() {
        use std::io::Write;
        let path = std::env::temp_dir().join(format!("linewright-zip-{}.sublime-package", std::process::id()));
        let mut z = zip::ZipWriter::new(std::fs::File::create(&path).expect("create archive"));
        for name in ["ok/file.txt", "../outside.txt"] {
            z.start_file(name, zip::write::SimpleFileOptions::default()).expect("start entry");
            z.write_all(b"data").expect("write entry");
        }
        z.finish().expect("finish archive");
        let names: Vec<String> = read_archive(&path).expect("read archive").into_iter().map(|(n, _)| n).collect();
        let _ = std::fs::remove_file(&path);
        assert_eq!(names, ["ok/file.txt"]);
    }

    #[test]
    fn built_in_packages_load() {
        let (set, syntaxes) = load(&[], true);
        for want in ["CSharp Language", "PowerShell Language", "SQF Language", "Code Diagnostics"] {
            let p = set.package(want).unwrap_or_else(|| panic!("{want} missing"));
            assert!(p.errors.is_empty(), "{want}: {:?}", p.errors);
        }
        let names: Vec<&str> = syntaxes.iter().map(|(_, d)| d.name.as_str()).collect();
        assert!(names.contains(&"C# Enhanced") && names.contains(&"PowerShell Enhanced") && names.contains(&"SQF Enhanced"), "{names:?}");
        assert!(set.snippets.iter().any(|s| s.trigger == "trycatch"));
        assert!(set.builds.iter().any(|b| b.name == "CSharp Analyze"));
        assert!(set.commands.iter().any(|c| c.command == "code_diagnostics_analyze"));
        assert_eq!(set.setting("Code Diagnostics.sublime-settings", "timeout_seconds"), Some(&Value::from(120)));
        // the package syntaxes build together with the built-in set
        let reg = crate::highlight::Registry::build(syntaxes);
        assert!(reg.set.find_syntax_by_name("SQF Enhanced").is_some());
    }

    #[test]
    fn common_file_types_get_colouring() {
        let reg = crate::highlight::Registry::build(load(&[], true).1);
        for file in ["a.ts", "a.tsx", "a.jsx", "a.toml", "a.ini", "a.kt", "a.swift", "a.dart", "Dockerfile", "a.scss", "a.less", "a.vue", "a.xaml", "a.csproj", "a.sqf", "a.cs", "a.ps1", "a.vb", "a.fs", "a.ex", "a.elm", "a.jl", "a.zig", "a.nim", "a.graphql", "a.proto", "a.tf", "a.bicep", "CMakeLists.txt", "a.sol", "a.asm", "a.sv", "a.vhd", "a.f90", "a.coffee", "a.hlsl", "a.prisma", "a.gd", "a.ahk", "a.nsi", ".gitignore", "a.mjs", "a.jsonc", "a.cshtml", "Cargo.lock"] {
            assert_ne!(reg.detect(Some(std::path::Path::new(file)), ""), "Plain Text", "{file}");
        }
    }

    /// The word in each line must be coloured as code, not swallowed by a comment or string.
    #[test]
    fn built_in_syntaxes_end_their_comments_and_strings() {
        let theme = crate::theme::Theme::by_name("dark");
        crate::highlight::install(crate::highlight::Registry::build(load(&[], true).1));
        for (syntax, line) in [
            ("Visual Basic", "x = \"a'b\" : return"),
            ("F#", "let f x' = x' (* c *) return"),
            ("Zig", "const a = 'x'; return;"),
            ("Solidity", "a = \"//\"; return a;"),
            ("VHDL", "x <= clk'event; return"),
            ("C# Enhanced", "x = a / b; return;"),
            ("C# Enhanced", "/* note */ return;"),
            ("C# Enhanced", "s = \"a\\\"b\"; return;"),
            ("SQF Enhanced", "_p = \"C:\\\"; if (true) then {};"),
            ("SQF Enhanced", "/* note */ if (_x / 2 > 1) then {};"),
            ("TypeScript", "const s = 'a\\'b'; return;"),
            ("TypeScript", "const t = `x ${y}`; return;"),
            ("Kotlin", "val x = a / b /* c */; return"),
        ] {
            let lines = [std::rc::Rc::new(line.chars().collect::<Vec<char>>())];
            let colors = crate::highlight::Cache::default().line_colors(&lines, 0, syntax, &theme);
            let word = line.find("return").or_else(|| line.find("if (")).expect("a keyword");
            assert_eq!(colors[word], theme.keyword, "{syntax}: {line}");
        }
    }
}
