use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Everything the person can change, saved as JSON in their app-data folder.
/// Default settings.
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    /// Which defaults the file was written with, so old ones can be brought up to date.
    #[serde(default)]
    pub settings_version: u32,
    /// Font for the text: a name such as "Cascadia Mono", or a .ttf/.otf path. Empty is the usual one (Consolas on Windows).
    pub font_face: String,
    /// In points (converted to pixels at 96 dpi: × 4/3).
    pub font_size: f32,
    pub default_font_size: f32,
    pub line_padding_top: f32,
    pub line_padding_bottom: f32,
    pub margin: f32,
    pub theme: String,
    pub tab_size: usize,
    pub translate_tabs_to_spaces: bool,
    pub detect_indentation: bool,
    pub auto_indent: bool,
    pub auto_match_enabled: bool,
    pub word_separators: String,
    pub copy_with_empty_selection: bool,
    pub show_minimap: bool,
    pub always_show_minimap_viewport: bool,
    pub show_sidebar: bool,
    pub show_line_numbers: bool,
    pub draw_indent_guides: bool,
    pub word_wrap: bool,
    pub draw_white_space: bool,
    pub highlight_line: bool,
    pub highlight_line_number: bool,
    /// Highlight the bracket next to the caret and its partner.
    pub match_brackets: bool,
    /// When not next to one, highlight the brackets the caret is inside.
    pub match_brackets_content: bool,
    pub match_brackets_square: bool,
    pub match_brackets_braces: bool,
    pub ruler_column: usize,
    pub trim_trailing_white_space_on_save: bool,
    pub ensure_newline_at_eof_on_save: bool,
    pub hot_exit: bool,
    pub save_on_focus_lost: bool,
    /// 0.0 (off) to 1.0 (the last line can reach the top of the view).
    pub scroll_past_end: f32,
    pub scroll_context_lines: usize,
    pub move_to_limit_on_up_down: bool,
    pub caret_extra_top: i32,
    pub caret_extra_bottom: i32,
    pub caret_extra_width: i32,
    pub close_find_after_find_all: bool,
    pub find_in_files_max_file_size: u64,
    pub folder_exclude_patterns: Vec<String>,
    pub file_exclude_patterns: Vec<String>,
    pub show_encoding: bool,
    pub show_line_endings: bool,
    pub sidebar_width: f32,
    /// Packages turned off in the Package Manager.
    pub ignored_packages: Vec<String>,
    /// Show the completion list while typing (snippets, completions and words in the file).
    pub auto_complete: bool,
    /// Ask GitHub for a newer version when the editor starts.
    pub check_for_updates: bool,
    pub recent_files: Vec<PathBuf>,
    pub recent_folders: Vec<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        Settings {
            settings_version: 1,
            font_face: String::new(),
            font_size: 11.0,
            default_font_size: 11.0,
            line_padding_top: 0.0,
            line_padding_bottom: 0.0,
            margin: 4.0,
            theme: "Graphite (dark)".into(),
            tab_size: 4,
            translate_tabs_to_spaces: false,
            detect_indentation: true,
            auto_indent: true,
            auto_match_enabled: true,
            word_separators: "./\\()\"'-:,.;<>~!@#$%^&*|+=[]{}`~?".into(),
            copy_with_empty_selection: true,
            show_minimap: true,
            always_show_minimap_viewport: false,
            show_sidebar: true,
            show_line_numbers: true,
            draw_indent_guides: true,
            word_wrap: false,
            draw_white_space: false,
            highlight_line: false,
            highlight_line_number: true,
            match_brackets: true,
            match_brackets_content: true,
            match_brackets_square: true,
            match_brackets_braces: true,
            ruler_column: 0,
            trim_trailing_white_space_on_save: false,
            ensure_newline_at_eof_on_save: false,
            hot_exit: true,
            save_on_focus_lost: false,
            scroll_past_end: 1.0,
            scroll_context_lines: 0,
            move_to_limit_on_up_down: false,
            caret_extra_top: 4,
            caret_extra_bottom: 4,
            caret_extra_width: 1,
            close_find_after_find_all: true,
            find_in_files_max_file_size: 104_857_600,
            folder_exclude_patterns: s(&[".svn", ".git", ".hg", "CVS", ".Trash", ".Trash-*"]),
            file_exclude_patterns: s(&[
                "*.pyc", "*.pyo", "*.exe", "*.dll", "*.obj", "*.o", "*.a", "*.lib", "*.so", "*.dylib", "*.ncb", "*.sdf", "*.suo", "*.pdb", "*.idb", ".DS_Store", ".directory", "desktop.ini", "*.class", "*.psd", "*.db", "*.sublime-workspace",
            ]),
            show_encoding: false,
            show_line_endings: false,
            sidebar_width: 230.0,
            ignored_packages: Vec::new(),
            auto_complete: true,
            check_for_updates: true,
            recent_files: Vec::new(),
            recent_folders: Vec::new(),
        }
    }
}

impl Settings {
    /// Font size in pixels at 1x scale (points × 96/72).
    pub fn font_px(&self) -> f32 {
        self.font_size * 4.0 / 3.0
    }

    /// Tab width clamped to 1..=1024, as the original does when it reads it.
    pub fn clamped_tab_size(v: usize) -> usize {
        v.clamp(1, 1024)
    }

    /// Caret extras clamped to 0..=10, as the original does.
    pub fn caret_extras(&self) -> (f32, f32, f32) {
        let c = |v: i32| v.clamp(0, 10) as f32;
        (c(self.caret_extra_top), c(self.caret_extra_bottom), c(self.caret_extra_width))
    }

    pub fn load() -> (Settings, Option<String>) {
        match std::fs::read_to_string(settings_path()) {
            Ok(text) => match Settings::parse(&text) {
                Ok(mut s) => {
                    s.tab_size = Settings::clamped_tab_size(s.tab_size);
                    s.scroll_past_end = s.scroll_past_end.clamp(0.0, 1.0);
                    (s, None)
                }
                Err(e) => (Settings::default(), Some(format!("Settings file has an error ({e}); using defaults"))),
            },
            Err(_) => (Settings::default(), None),
        }
    }

    fn parse(text: &str) -> serde_json::Result<Settings> {
        let mut s: Settings = serde_json::from_str(text)?;
        // "Consolas" used to be written to every file but was never used: keep the look as it was
        if s.settings_version == 0 {
            if s.font_face == "Consolas" {
                s.font_face.clear();
            }
            s.settings_version = 1;
        }
        Ok(s)
    }

    pub fn save(&self) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(settings_path(), text).map_err(|e| e.to_string())
    }

    pub fn add_recent(list: &mut Vec<PathBuf>, p: PathBuf) {
        list.retain(|x| x != &p);
        list.insert(0, p);
        list.truncate(15);
    }

    /// Simple glob match for exclude patterns: exact name, "*.ext", "prefix*".
    pub fn matches_pattern(name: &str, pattern: &str) -> bool {
        match (pattern.strip_prefix('*'), pattern.strip_suffix('*')) {
            (Some(suffix), _) => name.ends_with(suffix),
            (_, Some(prefix)) => name.starts_with(prefix),
            _ => name == pattern,
        }
    }
}

/// Where settings, sessions and packages live:
/// Windows %APPDATA%\Linewright, macOS ~/Library/Application Support/Linewright,
/// Linux $XDG_CONFIG_HOME/linewright (or ~/.config/linewright).
pub fn config_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let home = || std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        let dir = if cfg!(windows) {
            std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Linewright")
        } else if cfg!(target_os = "macos") {
            home().join("Library").join("Application Support").join("Linewright")
        } else {
            std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config")).join("linewright")
        };
        let fresh = !dir.exists();
        let _ = std::fs::create_dir_all(&dir);
        // carry everything over from the editor's earlier names, newest first
        if fresh {
            for earlier in ["Quillforge", "Glyphsmith"] {
                let name = if cfg!(any(windows, target_os = "macos")) { earlier.to_string() } else { earlier.to_lowercase() };
                let old = dir.with_file_name(name);
                if old.is_dir() {
                    copy_folder(&old, &dir);
                    break;
                }
            }
        }
        dir
    })
    .clone()
}

/// Copies what's in one folder into another. The original is left as it was.
fn copy_folder(from: &std::path::Path, to: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(from) else { return };
    let _ = std::fs::create_dir_all(to);
    for entry in entries.flatten() {
        let (path, dest) = (entry.path(), to.join(entry.file_name()));
        // links are not followed
        match entry.file_type() {
            Ok(t) if t.is_dir() => copy_folder(&path, &dest),
            Ok(t) if t.is_file() => {
                let _ = std::fs::copy(&path, &dest);
            }
            _ => {}
        }
    }
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

fn session_path() -> PathBuf {
    config_dir().join("session.json")
}

/// Open tabs (and unsaved text, when hot exit is on) restored at the next start.
#[derive(Serialize, Deserialize, Default)]
pub struct Session {
    pub folder: Option<PathBuf>,
    pub active: usize,
    pub tabs: Vec<SessionTab>,
}

#[derive(Serialize, Deserialize, Default)]
pub struct SessionTab {
    pub path: Option<PathBuf>,
    pub unsaved_text: Option<String>,
    pub language: Option<String>,
    pub caret_line: usize,
    pub caret_col: usize,
    pub scroll_y: f32,
}

impl Session {
    pub fn load() -> Option<Session> {
        let text = std::fs::read_to_string(session_path()).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn save(&self) -> Result<(), String> {
        let text = serde_json::to_string(self).map_err(|e| e.to_string())?;
        std::fs::write(session_path(), text).map_err(|e| e.to_string())
    }
}

/// The system caret blink: one full on+off cycle is twice Windows' caret blink time
/// (0 or INFINITE means no blinking). Returns the half-period in seconds, or None.
pub fn caret_blink_half_period() -> Option<f64> {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn GetCaretBlinkTime() -> u32;
        }
        // SAFETY: GetCaretBlinkTime takes no arguments and only reads a system setting.
        let ms = unsafe { GetCaretBlinkTime() };
        if ms == 0 || ms == u32::MAX {
            None
        } else {
            Some(ms as f64 / 1000.0)
        }
    }
    #[cfg(not(windows))]
    {
        Some(0.5)
    }
}

#[cfg(test)]
mod font_setting_tests {
    use super::*;

    #[test]
    fn the_old_unused_font_default_is_dropped_once() {
        assert_eq!(Settings::parse(r#"{"font_face": "Consolas"}"#).unwrap().font_face, "");
        assert_eq!(Settings::parse(r#"{"font_face": "Fira Code"}"#).unwrap().font_face, "Fira Code");
        assert_eq!(Settings::parse(r#"{"settings_version": 1, "font_face": "Consolas"}"#).unwrap().font_face, "Consolas");
    }
}
