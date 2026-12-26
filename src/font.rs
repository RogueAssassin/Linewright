//! The editor font named by the `font_face` setting, found among the fonts on this computer.
//! An empty name keeps the usual one (Consolas on Windows).

use std::path::{Path, PathBuf};

use ab_glyph::Font;

const MAX_BYTES: u64 = 30 * 1024 * 1024;

fn plain(name: &str) -> String {
    name.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase()
}

/// Whether a font file is the regular face of the wanted name.
fn is_named(file: &Path, want: &str) -> bool {
    let ext = file.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if ext != "ttf" && ext != "otf" {
        return false;
    }
    let stem = plain(&file.file_stem().map(|s| s.to_string_lossy()).unwrap_or_default());
    let want = plain(want);
    // Windows gives some of its own fonts short file names
    let short = match want.as_str() {
        "consolas" => "consola",
        "couriernew" => "cour",
        "lucidaconsole" => "lucon",
        other => other,
    };
    stem == short || stem == want || stem == format!("{want}regular")
}

fn folders() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let home = var("HOME");
    let found = if cfg!(windows) {
        vec![var("WINDIR").map(|d| d.join("Fonts")), var("LOCALAPPDATA").map(|d| d.join("Microsoft").join("Windows").join("Fonts"))]
    } else if cfg!(target_os = "macos") {
        vec![Some("/System/Library/Fonts".into()), Some("/Library/Fonts".into()), home.map(|h| h.join("Library/Fonts"))]
    } else {
        vec![Some("/usr/share/fonts".into()), Some("/usr/local/share/fonts".into()), home.as_ref().map(|h| h.join(".fonts")), home.as_ref().map(|h| h.join(".local/share/fonts"))]
    };
    found.into_iter().flatten().collect()
}

fn search(dir: &Path, want: &str, depth: usize) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut inner = Vec::new();
    for path in entries.filter_map(|e| e.ok()).map(|e| e.path()) {
        if path.is_dir() {
            inner.push(path);
        } else if is_named(&path, want) {
            return Some(path);
        }
    }
    inner.iter().filter(|_| depth > 0).find_map(|d| search(d, want, depth - 1))
}

/// The bytes of the wanted font (a name, or the path of a .ttf or .otf file), or `None` for the
/// built-in one. Only fixed-width fonts are taken, as the editor lays text out in columns.
pub fn load(face: &str) -> Result<Option<Vec<u8>>, String> {
    let face = face.trim();
    if face.is_empty() {
        return Ok(None);
    }
    let direct = PathBuf::from(face);
    let path = if direct.is_file() { Some(direct) } else { folders().iter().find_map(|d| search(d, face, 4)) };
    let path = path.ok_or_else(|| format!("Font \"{face}\" wasn't found; using the built-in one"))?;
    let unusable = || format!("Font \"{face}\" couldn't be read; using the built-in one");
    if std::fs::metadata(&path).map_or(true, |m| m.len() > MAX_BYTES) {
        return Err(unusable());
    }
    let bytes = std::fs::read(&path).map_err(|_| unusable())?;
    // egui stops the program on a font it can't parse, so check it here first
    let font = ab_glyph::FontRef::try_from_slice(&bytes).map_err(|_| unusable())?;
    let width = |c: char| font.h_advance_unscaled(font.glyph_id(c));
    if width('i') != width('M') {
        return Err(format!("Font \"{face}\" isn't fixed-width; using the built-in one"));
    }
    Ok(Some(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_file_is_matched_by_its_name() {
        assert!(is_named(Path::new("consola.ttf"), "Consolas"));
        assert!(is_named(Path::new("JetBrainsMono-Regular.ttf"), "JetBrains Mono"));
        assert!(!is_named(Path::new("consolab.ttf"), "Consolas"));
        assert!(!is_named(Path::new("cour.fon"), "Courier New"));
    }

    #[test]
    fn no_name_means_the_built_in_font() {
        assert_eq!(load("  "), Ok(None));
        assert!(load("No Such Font 123").is_err());
    }
}
