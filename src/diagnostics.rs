//! Code Diagnostics, built in: the behaviour of the person's Python plugin
//! (packages/Code Diagnostics/code_diagnostics.py) done natively, since Python plugins
//! aren't run. On save (or on request) it runs the package's PowerShell or C# check
//! script with PowerShell, in the background, and turns lines like
//! `file(line,col): error CODE: message` into markers and output.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::packages::PackageSet;

pub const SETTINGS: &str = "Code Diagnostics.sublime-settings";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Clone, Debug)]
pub struct Issue {
    pub line: usize,
    pub col: usize,
    pub severity: Severity,
    pub code: String,
    pub message: String,
}

pub struct Report {
    pub path: PathBuf,
    pub output: String,
    pub issues: Vec<Issue>,
    pub tool_error: bool,
    pub show_panel: bool,
}

#[derive(Default)]
pub struct Diagnostics {
    /// An administrator has turned off starting other programs.
    pub blocked: bool,
    versions: HashMap<PathBuf, u64>,
    results: Arc<Mutex<Vec<(u64, Report)>>>,
}

fn setting_bool(pkgs: &PackageSet, key: &str, default: bool) -> bool {
    pkgs.setting(SETTINGS, key).and_then(Value::as_bool).unwrap_or(default)
}

impl Diagnostics {
    pub fn new(blocked: bool) -> Self {
        Diagnostics { blocked, ..Default::default() }
    }

    /// Starts a check of `path` if it's a PowerShell or C# file and the settings allow it.
    /// `on_save` false means the person asked for it (the analyze command).
    pub fn run(&mut self, path: &Path, pkgs: &PackageSet, on_save: bool, ctx: &eframe::egui::Context) -> Option<String> {
        if self.blocked {
            return (!on_save).then(|| "Code Diagnostics is turned off by your organisation".into());
        }
        if pkgs.package("Code Diagnostics").is_none_or(|p| !p.enabled) {
            return (!on_save).then(|| "The Code Diagnostics package is turned off".into());
        }
        if !setting_bool(pkgs, "enabled", true) || (on_save && !setting_bool(pkgs, "analyze_on_save", true)) {
            return None;
        }
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let csharp = ext == "cs";
        // A C# check is a `dotnet build`, which runs code from the project: only on save if opted in.
        if csharp && on_save && !setting_bool(pkgs, "csharp_on_save", false) {
            return None;
        }
        if !csharp && !matches!(ext.as_str(), "ps1" | "psm1" | "psd1") {
            return (!on_save).then(|| "Code Diagnostics checks PowerShell (.ps1, .psm1, .psd1) and C# (.cs) files".into());
        }
        if (csharp && !setting_bool(pkgs, "csharp_enabled", true)) || (!csharp && !setting_bool(pkgs, "powershell_enabled", true)) {
            return None;
        }
        let script = if csharp { "$packages/CSharp Language/scripts/sublime-dotnet-check.ps1" } else { "$packages/PowerShell Language/scripts/Invoke-SublimePSScriptAnalyzer.ps1" };
        let script = pkgs.resolve_packages_path(script);
        let timeout = pkgs.setting(SETTINGS, "timeout_seconds").and_then(Value::as_u64).unwrap_or(120).max(1);
        let show_panel = setting_bool(pkgs, "show_panel_on_issues", true);
        let path = path.to_path_buf();
        let version = {
            let v = self.versions.entry(path.clone()).or_insert(0);
            *v += 1;
            *v
        };
        let results = self.results.clone();
        let ctx = ctx.clone();
        let Some(runner) = find_program("pwsh").or_else(|| if cfg!(windows) { find_program("powershell") } else { None }) else {
            let output = format!("{}(1,1): error TOOL0001: PowerShell 7 (pwsh) is required for diagnostics.", path.display());
            let issues = parse(&output, &path);
            push(&results, version, Report { path, output, issues, tool_error: true, show_panel });
            ctx.request_repaint();
            return None;
        };
        std::thread::spawn(move || {
            let output = match run_with_timeout(&runner, &script, &path, Duration::from_secs(timeout)) {
                Ok(o) => o,
                Err(e) => format!("{}(1,1): error TOOL0002: {e}", path.display()),
            };
            let issues = parse(&output, &path);
            let tool_error = output.contains("error TOOL");
            push(&results, version, Report { path, output, issues, tool_error, show_panel });
            ctx.request_repaint();
        });
        Some("Checking…".into())
    }

    /// Finished checks, only the newest one for each file.
    pub fn poll(&mut self) -> Vec<Report> {
        let mut done = match self.results.lock() {
            Ok(mut v) => std::mem::take(&mut *v),
            Err(_) => return Vec::new(),
        };
        done.retain(|(v, r)| self.versions.get(&r.path) == Some(v));
        done.into_iter().map(|(_, r)| r).collect()
    }
}

fn push(results: &Arc<Mutex<Vec<(u64, Report)>>>, version: u64, r: Report) {
    if let Ok(mut v) = results.lock() {
        v.push((version, r));
    }
}

fn run_with_timeout(runner: &Path, script: &str, file: &Path, timeout: Duration) -> Result<String, String> {
    let mut cmd = Command::new(runner);
    cmd.args(["-NoProfile", "-ExecutionPolicy", "RemoteSigned", "-File", script]).arg(file).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let mut out = child.stdout.take();
    let mut err = child.stderr.take();
    let t_out = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(o) = out.as_mut() {
            let _ = o.read_to_string(&mut s);
        }
        s
    });
    let t_err = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(e) = err.as_mut() {
            let _ = e.read_to_string(&mut s);
        }
        s
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("the check took longer than {} seconds and was stopped", timeout.as_secs()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(e.to_string()),
        }
    }
    let o = t_out.join().unwrap_or_default();
    let e = t_err.join().unwrap_or_default();
    Ok(format!("{o}\n{e}").trim().to_string())
}

/// Finds a program on PATH (adding .exe on Windows).
pub fn find_program(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        for cand in [dir.join(name), dir.join(format!("{name}.exe"))] {
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

fn same_file(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let s = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().replace('/', "\\");
        if cfg!(windows) {
            s.to_lowercase()
        } else {
            s
        }
    };
    norm(a) == norm(b)
}

/// Reads `path(line,col): severity CODE: message` lines that belong to `path`.
pub fn parse(output: &str, path: &Path) -> Vec<Issue> {
    static RX: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let rx = RX.get_or_init(|| regex::Regex::new(r"(?i)^(.+?)\((\d+),(\d+)\):\s*(error|warning|info)\s+([^:]+):\s*(.*)$").expect("valid pattern"));
    let mut out = Vec::new();
    for line in output.lines() {
        let Some(c) = rx.captures(line.trim()) else { continue };
        if !same_file(Path::new(&c[1]), path) {
            continue;
        }
        let severity = match c[4].to_lowercase().as_str() {
            "error" => Severity::Error,
            "warning" => Severity::Warning,
            _ => Severity::Info,
        };
        out.push(Issue {
            line: c[2].parse::<usize>().unwrap_or(1).saturating_sub(1),
            col: c[3].parse::<usize>().unwrap_or(1).saturating_sub(1),
            severity,
            code: c[5].trim().to_string(),
            message: c[6].trim().to_string(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the real PowerShell check script on a small file (skipped without pwsh).
    #[test]
    fn runs_the_powershell_check_script() {
        let Some(pwsh) = find_program("pwsh") else { return };
        let dir = std::env::temp_dir().join(format!("linewright-diag-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let file = dir.join("sample.ps1");
        std::fs::write(&file, "ls\nWrite-Host 'hi'\n").expect("write sample");
        // Written out fresh, as the app unpacks it: a downloaded source tree carries a
        // "from the internet" mark that RemoteSigned rightly refuses to run.
        let script = dir.join("analyze.ps1");
        std::fs::write(&script, include_str!("../packages/PowerShell Language/scripts/Invoke-SublimePSScriptAnalyzer.ps1")).expect("write script");
        let out = run_with_timeout(&pwsh, &script.to_string_lossy(), &file, Duration::from_secs(120)).expect("script runs");
        let issues = parse(&out, &file);
        // either PSScriptAnalyzer findings, or the script's own "not installed" message
        assert!(!issues.is_empty() || out.contains("no issues found"), "output: {out}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_issue_lines_for_the_file_only() {
        let p = Path::new("C:/x/a.ps1");
        let out = "C:/x/a.ps1(3,5): warning PSAvoidUsingCmdletAliases: 'ls' is an alias\nC:/x/b.ps1(1,1): error X: other file\nnoise";
        let v = parse(out, p);
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].line, v[0].col, v[0].severity), (2, 4, Severity::Warning));
        assert_eq!(v[0].code, "PSAvoidUsingCmdletAliases");
    }
}
