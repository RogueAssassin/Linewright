//! Language facts that colouring doesn't cover: comment marks, where symbols are for
//! "Go to Symbol", and the default command that runs a file. Colouring itself comes from
//! Sublime-compatible syntax packages (see highlight.rs).

use regex::Regex;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Code,
    Markup,
    Markdown,
    Plain,
}

pub struct Language {
    pub name: &'static str,
    pub extensions: &'static [&'static str],
    pub line_comment: Option<&'static str>,
    pub block: Option<(&'static str, &'static str)>,
    pub quotes: &'static str,
    pub mode: Mode,
    pub symbol: Option<Regex>,
    pub build: Option<&'static str>,
}

const C_SYMBOLS: &str = r"^\s*(?:(?:public|private|protected|internal|static|virtual|override|abstract|sealed|async|export|default|final|inline|const|extern|partial|readonly|unsafe|new|open|data)\s+)*(?:class|struct|enum|interface|record|namespace|function|fun|func|trait|impl|fn|def|module|type|protocol|extension)\s+([A-Za-z_][\w]*)";

struct Spec {
    name: &'static str,
    ext: &'static [&'static str],
    line: Option<&'static str>,
    block: Option<(&'static str, &'static str)>,
    quotes: &'static str,
    mode: Mode,
    sym: Option<&'static str>,
    build: Option<&'static str>,
}

const BASE: Spec = Spec { name: "", ext: &[], line: Some("//"), block: Some(("/*", "*/")), quotes: "\"'", mode: Mode::Code, sym: Some(C_SYMBOLS), build: None };

fn specs() -> Vec<Spec> {
    vec![
        Spec { name: "Plain Text", ext: &["txt"], line: None, block: None, quotes: "", mode: Mode::Plain, sym: None, ..BASE },
        Spec { name: "Visual Basic", ext: &["vb", "vbs", "bas", "vba"], line: Some("'"), block: None, quotes: "\"", ..BASE },
        Spec { name: "F#", ext: &["fs", "fsx", "fsi"], line: Some("//"), block: Some(("(*", "*)")), quotes: "\"", ..BASE },
        Spec { name: "Elixir", ext: &["ex", "exs"], line: Some("#"), block: None, quotes: "\"'", ..BASE },
        Spec { name: "Elm", ext: &["elm"], line: Some("--"), block: Some(("{-", "-}")), quotes: "\"", ..BASE },
        Spec { name: "Julia", ext: &["jl"], line: Some("#"), block: Some(("#=", "=#")), quotes: "\"", ..BASE },
        Spec { name: "Zig", ext: &["zig", "zon"], line: Some("//"), block: None, quotes: "\"'", ..BASE },
        Spec { name: "Nim", ext: &["nim", "nims", "nimble"], line: Some("#"), block: Some(("#[", "]#")), quotes: "\"", ..BASE },
        Spec { name: "GraphQL", ext: &["graphql", "gql", "graphqls"], line: Some("#"), block: None, quotes: "\"", ..BASE },
        Spec { name: "Protocol Buffers", ext: &["proto"], line: Some("//"), block: Some(("/*", "*/")), quotes: "\"'", ..BASE },
        Spec { name: "Terraform", ext: &["tf", "tfvars", "hcl"], line: Some("#"), block: Some(("/*", "*/")), quotes: "\"", ..BASE },
        Spec { name: "Bicep", ext: &["bicep", "bicepparam"], line: Some("//"), block: Some(("/*", "*/")), quotes: "'", ..BASE },
        Spec { name: "CMake", ext: &["cmake", "cmakelists.txt"], line: Some("#"), block: None, quotes: "\"", ..BASE },
        Spec { name: "Solidity", ext: &["sol"], line: Some("//"), block: Some(("/*", "*/")), quotes: "\"'", ..BASE },
        Spec { name: "Assembly", ext: &["asm", "nasm", "s"], line: Some(";"), block: None, quotes: "\"'", ..BASE },
        Spec { name: "Verilog", ext: &["v", "sv", "svh", "vh"], line: Some("//"), block: Some(("/*", "*/")), quotes: "\"", ..BASE },
        Spec { name: "VHDL", ext: &["vhd", "vhdl"], line: Some("--"), block: None, quotes: "\"", ..BASE },
        Spec { name: "Fortran", ext: &["f90", "f95", "f03", "f08", "for", "f"], line: Some("!"), block: None, quotes: "\"'", ..BASE },
        Spec { name: "CoffeeScript", ext: &["coffee", "cson"], line: Some("#"), block: None, quotes: "\"'", ..BASE },
        Spec { name: "Shader", ext: &["glsl", "vert", "frag", "geom", "comp", "hlsl", "fx", "shader", "wgsl", "gdshader", "metal"], line: Some("//"), block: Some(("/*", "*/")), quotes: "\"", ..BASE },
        Spec { name: "Prisma", ext: &["prisma"], line: Some("//"), block: None, quotes: "\"", ..BASE },
        Spec { name: "GDScript", ext: &["gd"], line: Some("#"), block: None, quotes: "\"'", ..BASE },
        Spec { name: "AutoHotkey", ext: &["ahk", "ah2"], line: Some(";"), block: Some(("/*", "*/")), quotes: "\"'", ..BASE },
        Spec { name: "NSIS", ext: &["nsi", "nsh"], line: Some(";"), block: Some(("/*", "*/")), quotes: "\"'", ..BASE },
        Spec { name: "Ignore List", ext: &["gitignore", "dockerignore", "npmignore", "gitattributes", "htaccess"], line: Some("#"), block: None, quotes: "", ..BASE },
        Spec { name: "C#", ext: &["cs", "csx"], build: Some("dotnet run"), ..BASE },
        Spec { name: "C / C++", ext: &["c", "h", "cpp", "hpp", "cc", "cxx", "hh", "ino"], ..BASE },
        Spec { name: "Java", ext: &["java"], build: Some("java {file}"), ..BASE },
        Spec { name: "Kotlin", ext: &["kt", "kts"], ..BASE },
        Spec { name: "JavaScript", ext: &["js", "mjs", "cjs", "jsx"], quotes: "\"'`", build: Some("node {file}"), ..BASE },
        Spec { name: "TypeScript", ext: &["ts", "tsx", "mts"], quotes: "\"'`", build: Some("npx tsx {file}"), ..BASE },
        Spec { name: "Python", ext: &["py", "pyw", "pyi"], line: Some("#"), block: None, sym: Some(r"^\s*(?:async\s+)?(?:def|class)\s+([A-Za-z_]\w*)"), build: Some(if cfg!(windows) { "python -u {file}" } else { "python3 -u {file}" }), ..BASE },
        Spec { name: "Rust", ext: &["rs"], quotes: "\"", sym: Some(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+|const\s+|unsafe\s+)*(?:fn|struct|enum|trait|impl|mod|type|union|macro_rules!)\s+([A-Za-z_]\w*)"), build: Some("cargo run"), ..BASE },
        Spec { name: "Go", ext: &["go"], quotes: "\"'`", sym: Some(r"^\s*(?:func(?:\s*\([^)]*\))?|type)\s+([A-Za-z_]\w*)"), build: Some("go run {file}"), ..BASE },
        Spec { name: "Dart", ext: &["dart"], build: Some("dart run {file}"), ..BASE },
        Spec { name: "Dockerfile", ext: &["dockerfile"], line: Some("#"), block: None, sym: Some(r"(?i)^\s*FROM\s+(\S+)"), ..BASE },
        Spec { name: "Swift", ext: &["swift"], quotes: "\"", ..BASE },
        Spec { name: "PHP", ext: &["php"], build: Some("php {file}"), ..BASE },
        Spec { name: "Ruby", ext: &["rb", "rake", "gemspec"], line: Some("#"), block: None, sym: Some(r"^\s*(?:def|class|module)\s+([A-Za-z_][\w\.]*)"), build: Some("ruby {file}"), ..BASE },
        Spec { name: "Lua", ext: &["lua"], line: Some("--"), block: Some(("--[[", "]]")), sym: Some(r"^\s*(?:local\s+)?function\s+([A-Za-z_][\w\.:]*)"), build: Some("lua {file}"), ..BASE },
        Spec { name: "Shell", ext: &["sh", "bash", "zsh"], line: Some("#"), block: None, sym: Some(r"^\s*(?:function\s+)?([A-Za-z_]\w*)\s*\(\s*\)"), build: Some("bash {file}"), ..BASE },
        Spec { name: "PowerShell", ext: &["ps1", "psm1", "psd1"], line: Some("#"), block: Some(("<#", "#>")), sym: Some(r"(?i)^\s*function\s+([\w-]+)"), build: Some(if cfg!(windows) { "powershell -NoProfile -ExecutionPolicy RemoteSigned -File {file}" } else { "pwsh -NoProfile -File {file}" }), ..BASE },
        Spec { name: "Batch", ext: &["bat", "cmd"], line: Some("REM"), block: None, sym: Some(r"^:(\w+)"), build: Some("cmd /c {file}"), ..BASE },
        Spec { name: "SQL", ext: &["sql"], line: Some("--"), sym: Some(r"(?i)^\s*create\s+(?:or\s+replace\s+)?(?:table|view|function|procedure|index)\s+([\w\.]+)"), ..BASE },
        Spec { name: "SQF", ext: &["sqf"], sym: Some(r"^\s*([A-Za-z_][\w]*)\s*=\s*\{"), ..BASE },
        Spec { name: "JSON", ext: &["json", "jsonc", "sublime-settings", "sublime-build", "sublime-completions", "sublime-menu", "sublime-keymap", "sublime-commands"], quotes: "\"", sym: None, ..BASE },
        Spec { name: "YAML", ext: &["yml", "yaml", "sublime-syntax"], line: Some("#"), block: None, sym: Some(r"^([A-Za-z_][\w-]*):"), ..BASE },
        Spec { name: "TOML / INI", ext: &["toml", "ini", "cfg", "conf"], line: Some("#"), block: None, sym: Some(r"^\s*\[+([^\]]+)\]+"), ..BASE },
        Spec { name: "CSS", ext: &["css", "scss", "less"], sym: Some(r"^\s*([.#]?[A-Za-z_][\w\-\s\.#:>,]*)\s*\{"), ..BASE },
        Spec { name: "HTML / XML", ext: &["html", "htm", "xml", "xaml", "svg", "csproj", "vue", "xhtml", "plist", "props", "targets", "tmlanguage", "tmpreferences", "sublime-snippet"], line: None, block: Some(("<!--", "-->")), mode: Mode::Markup, sym: Some(r#"\bid\s*=\s*"([^"]+)""#), ..BASE },
        Spec { name: "Markdown", ext: &["md", "markdown", "mdx"], line: None, block: Some(("<!--", "-->")), quotes: "`", mode: Mode::Markdown, sym: Some(r"^#{1,6}\s+(.+)$"), ..BASE },
    ]
}

pub fn languages() -> &'static [Language] {
    static ALL: OnceLock<Vec<Language>> = OnceLock::new();
    ALL.get_or_init(|| {
        specs()
            .into_iter()
            .map(|s| Language {
                name: s.name,
                extensions: s.ext,
                line_comment: s.line,
                block: s.block,
                quotes: s.quotes,
                mode: s.mode,
                symbol: s.sym.and_then(|p| Regex::new(p).ok()),
                build: s.build,
            })
            .collect()
    })
}

/// The language whose facts fit a syntax: by its file extensions, then by name.
pub fn language_for_syntax(name: &str, extensions: &[String]) -> usize {
    for e in extensions {
        let e = e.to_lowercase();
        if let Some(i) = languages().iter().position(|l| l.extensions.contains(&e.as_str())) {
            return i;
        }
    }
    let lname = name.to_lowercase();
    languages().iter().position(|l| lname.starts_with(&l.name.to_lowercase()) || l.name.to_lowercase().starts_with(&lname)).unwrap_or(0)
}

pub fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Language {
    /// Symbols (functions, classes, headings) for "Go to Symbol".
    pub fn symbols(&self, lines: &[std::rc::Rc<Vec<char>>]) -> Vec<(usize, String)> {
        let Some(rx) = &self.symbol else { return Vec::new() };
        let mut out = Vec::new();
        for (i, l) in lines.iter().enumerate() {
            if l.len() > 400 {
                continue;
            }
            let s: String = l.iter().collect();
            if let Some(m) = rx.captures(&s).and_then(|c| c.get(1)) {
                out.push((i, m.as_str().trim().to_string()));
            }
        }
        out
    }
}
