//! Colouring with Sublime-compatible syntax definitions (.sublime-syntax, and .tmLanguage
//! converted by packages.rs). The built-in language set comes with syntect; packages add
//! more. Each document keeps a per-line cache of parser states and colours.

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::str::FromStr;
use std::sync::{Arc, Mutex, RwLock};

use eframe::egui::Color32;
use syntect::highlighting::{Color as SynColor, HighlightIterator, HighlightState, Highlighter, ScopeSelectors, StyleModifier, Theme as SynTheme, ThemeItem, ThemeSettings};
use syntect::parsing::{ParseState, ScopeStack, SyntaxDefinition, SyntaxReference, SyntaxSet};

use crate::theme::Theme;

/// Lines longer than this are shown uncoloured (like large-file safety in other editors).
const MAX_LINE: usize = 20_000;

pub struct Registry {
    pub set: SyntaxSet,
    pub generation: u64,
    /// Names of syntaxes that came from packages; they win over built-in ones for a file type.
    pub package_syntaxes: Vec<String>,
}

static REGISTRY: RwLock<Option<Arc<Registry>>> = RwLock::new(None);
static GENERATION: Mutex<u64> = Mutex::new(0);

pub fn registry() -> Arc<Registry> {
    if let Ok(r) = REGISTRY.read() {
        if let Some(r) = r.as_ref() {
            return r.clone();
        }
    }
    let r = Arc::new(Registry::build(Vec::new()));
    match REGISTRY.write() {
        // never replace one that was installed while this was being built
        Ok(mut w) => w.get_or_insert(r).clone(),
        Err(_) => r,
    }
}

pub fn install(r: Registry) {
    if let Ok(mut w) = REGISTRY.write() {
        *w = Some(Arc::new(r));
    }
}

impl Registry {
    /// The built-in syntaxes plus package syntaxes (name of the package, definition).
    pub fn build(extra: Vec<(String, SyntaxDefinition)>) -> Registry {
        let mut builder = SyntaxSet::load_defaults_newlines().into_builder();
        let mut package_syntaxes = Vec::new();
        for (_, def) in extra {
            package_syntaxes.push(def.name.clone());
            builder.add(def);
        }
        let generation = {
            let mut g = GENERATION.lock().unwrap_or_else(|e| e.into_inner());
            *g += 1;
            *g
        };
        Registry { set: builder.build(), generation, package_syntaxes }
    }

    pub fn by_name(&self, name: &str) -> &SyntaxReference {
        // a package syntax with the same name as a built-in one is added later, so prefer the last
        self.set.syntaxes().iter().rev().find(|s| s.name == name).unwrap_or_else(|| self.set.find_syntax_plain_text())
    }

    /// Picks a syntax for a file: package syntaxes first, then built-in ones, then the first line.
    pub fn detect(&self, path: Option<&Path>, first_line: &str) -> String {
        if let Some(p) = path {
            let file = p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
            let ext = p.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
            let hits = |s: &&SyntaxReference| s.file_extensions.iter().any(|e| e.eq_ignore_ascii_case(&ext) || e.eq_ignore_ascii_case(&file));
            if let Some(s) = self.set.syntaxes().iter().rev().filter(|s| self.package_syntaxes.contains(&s.name)).find(hits) {
                return s.name.clone();
            }
            if let Some(s) = self.set.syntaxes().iter().find(hits) {
                return s.name.clone();
            }
        }
        if let Some(s) = path.and_then(alias) {
            return s.into();
        }
        if let Some(s) = self.set.find_syntax_by_first_line(first_line) {
            return s.name.clone();
        }
        "Plain Text".into()
    }

    /// Every syntax a person can pick, sorted by name.
    pub fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.set.syntaxes().iter().filter(|s| !s.hidden).map(|s| s.name.clone()).collect();
        v.sort_by_key(|a| a.to_lowercase());
        v.dedup();
        v
    }
}

/// File types that are written in a language we already colour.
fn alias(path: &Path) -> Option<&'static str> {
    let file = path.file_name()?.to_string_lossy().to_ascii_lowercase();
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    Some(match (file.as_str(), ext.as_str()) {
        (_, "mjs" | "cjs") => "JavaScript",
        (_, "cr") => "Ruby",
        (_, "jsonc" | "json5" | "ipynb") => "JSON",
        (_, "ps1xml" | "plist" | "resx" | "nuspec") => "XML",
        (_, "cshtml" | "razor" | "aspx" | "ascx" | "hbs" | "ejs" | "twig" | "liquid" | "astro") => "HTML",
        (_, "cu" | "mqh" | "mq4" | "mq5") => "C++",
        (_, "sqm") => "SQF Enhanced",
        ("cargo.lock" | ".npmrc", _) | (_, "service" | "socket" | "timer" | "reg") => "TOML and INI",
        ("jenkinsfile", _) => "Groovy",
        _ => return None,
    })
}

// ---------------------------------------------------------------- themes

fn syn(c: Color32) -> SynColor {
    SynColor { r: c.r(), g: c.g(), b: c.b(), a: 255 }
}

/// A syntect theme built from an editor theme, mapping the usual scope names to its colours.
fn syntect_theme(t: &Theme) -> SynTheme {
    // Few, consistent groups: more specific selectors win over general ones.
    let rules: Vec<(&str, Color32)> = vec![
        // quiet structure
        ("punctuation, meta.brace, punctuation.separator, punctuation.terminator, punctuation.section, punctuation.accessor", t.punct),
        ("keyword.operator, keyword.operator.word, keyword.operator.assignment", t.operator),
        // words of the language
        ("keyword, keyword.control, keyword.declaration, keyword.other, storage, storage.modifier, storage.type.function, storage.type.class, storage.type.namespace, markup.heading, punctuation.definition.heading", t.keyword),
        // types
        ("storage.type.builtin, storage.type.primitive, support.type, support.class, entity.name.type, entity.name.class, entity.name.struct, entity.name.enum, entity.name.interface, entity.name.namespace, entity.other.inherited-class", t.type_name),
        // functions
        ("entity.name.function, support.function, variable.function, meta.function-call variable.function, entity.name.section", t.function),
        // values
        ("string, punctuation.definition.string, markup.raw, markup.inline.raw, string.regexp", t.string),
        ("constant.numeric", t.number),
        ("constant.language, constant.character, constant.character.escape, constant.other, support.constant, variable.language", t.constant),
        // names that matter: parameters, attributes, keys, script variables
        ("variable.parameter, variable.other.powershell, punctuation.definition.variable, entity.other.attribute-name, meta.mapping.key string, support.type.property-name, markup.underline.link", t.variable),
        ("entity.name.tag, meta.tag punctuation.definition.tag", t.tag),
        ("comment, punctuation.definition.comment", t.comment),
        ("invalid, invalid.illegal, invalid.deprecated", t.error),
    ];
    let scopes = rules
        .into_iter()
        .filter_map(|(sel, c)| {
            Some(ThemeItem { scope: ScopeSelectors::from_str(sel).ok()?, style: StyleModifier { foreground: Some(syn(c)), background: None, font_style: None } })
        })
        .collect();
    SynTheme {
        name: Some(t.name.to_string()),
        author: None,
        settings: ThemeSettings { foreground: Some(syn(t.foreground)), background: Some(syn(t.background)), ..Default::default() },
        scopes,
    }
}

fn theme_for(t: &Theme) -> Arc<SynTheme> {
    static CACHE: Mutex<Option<HashMap<&'static str, Arc<SynTheme>>>> = Mutex::new(None);
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    map.entry(t.name).or_insert_with(|| Arc::new(syntect_theme(t))).clone()
}

// ---------------------------------------------------------------- per-document cache

type State = (ParseState, HighlightState);

/// Parser state at the start of each line and colours of each line, kept in line with edits.
#[derive(Default)]
pub struct Cache {
    key: Option<(u64, &'static str, String)>,
    states: Vec<Option<State>>,
    valid_to: usize,
    /// States past `valid_to` were right before the latest edit and may still be.
    stale_to: usize,
    colors: Vec<Option<Rc<Vec<Color32>>>>,
}

impl Cache {
    pub fn reset(&mut self) {
        self.key = None;
        self.states.clear();
        self.colors.clear();
        self.valid_to = 0;
        self.stale_to = 0;
    }

    /// Lines [line, line+removed] became [line, line+added].
    pub fn edit(&mut self, line: usize, removed: usize, added: usize) {
        if self.key.is_none() {
            return;
        }
        let at = (line + 1).min(self.states.len());
        let rem_end = (at + removed).min(self.states.len());
        self.states.splice(at..rem_end, std::iter::repeat_n(None, added));
        let cat = line.min(self.colors.len());
        let crem = (cat + removed + 1).min(self.colors.len());
        self.colors.splice(cat..crem, std::iter::repeat_n(None, added + 1));
        let delta = added as isize - removed as isize;
        let shifted = (self.valid_to.max(self.stale_to) as isize + delta).max(0) as usize;
        self.stale_to = shifted.max(at);
        self.valid_to = self.valid_to.min(at);
    }

    fn ensure_key(&mut self, reg: &Registry, theme: &Theme, syntax: &str, lines: usize) {
        let key = (reg.generation, theme.name, syntax.to_string());
        if self.key.as_ref() != Some(&key) {
            self.reset();
            self.key = Some(key);
        }
        self.states.resize(lines + 1, None);
        self.colors.resize(lines, None);
    }

    /// Colours of one line, one per character.
    pub fn line_colors(&mut self, lines: &[Rc<Vec<char>>], line: usize, syntax: &str, theme: &Theme) -> Rc<Vec<Color32>> {
        let reg = registry();
        self.ensure_key(&reg, theme, syntax, lines.len());
        if let Some(Some(c)) = self.colors.get(line) {
            return c.clone();
        }
        let synt = theme_for(theme);
        let highlighter = Highlighter::new(&synt);
        let sref = reg.by_name(syntax);
        if self.states[0].is_none() {
            self.states[0] = Some((ParseState::new(sref), HighlightState::new(&highlighter, ScopeStack::new())));
            self.valid_to = 1;
        }
        // bring states up to this line
        while self.valid_to <= line {
            let i = self.valid_to - 1;
            let Some(start) = self.states[i].clone() else { break };
            let (next, colors) = run_line(&reg.set, &highlighter, start, &lines[i], theme);
            if self.colors[i].is_none() {
                self.colors[i] = Some(Rc::new(colors));
            }
            let same_as_before = self.valid_to < self.stale_to && self.states[self.valid_to].as_ref() == Some(&next);
            self.states[self.valid_to] = Some(next);
            if same_as_before {
                // nothing after this point changed: earlier work is still right
                self.valid_to = self.stale_to;
            } else {
                self.valid_to += 1;
            }
        }
        if let Some(Some(c)) = self.colors.get(line) {
            return c.clone();
        }
        let Some(start) = self.states[line].clone() else {
            return Rc::new(vec![theme.foreground; lines[line].len()]);
        };
        let (_, colors) = run_line(&reg.set, &highlighter, start, &lines[line], theme);
        let rc = Rc::new(colors);
        self.colors[line] = Some(rc.clone());
        rc
    }
}

fn run_line(set: &SyntaxSet, highlighter: &Highlighter, state: State, line: &[char], theme: &Theme) -> (State, Vec<Color32>) {
    let (mut ps, mut hs) = state;
    if line.len() > MAX_LINE {
        return ((ps, hs), vec![theme.foreground; line.len()]);
    }
    let mut text: String = line.iter().collect();
    text.push('\n');
    let mut colors = Vec::with_capacity(line.len());
    match ps.parse_line(&text, set) {
        Ok(ops) => {
            for (style, piece) in HighlightIterator::new(&mut hs, &ops, &text, highlighter) {
                let c = Color32::from_rgb(style.foreground.r, style.foreground.g, style.foreground.b);
                for ch in piece.chars() {
                    if ch != '\n' {
                        colors.push(c);
                    }
                }
            }
        }
        Err(_) => colors = vec![theme.foreground; line.len()],
    }
    colors.resize(line.len(), theme.foreground);
    ((ps, hs), colors)
}

/// The main scope of a syntax (for selectors such as "source.cs").
pub fn syntax_scope(name: &str) -> String {
    registry().by_name(name).scope.build_string()
}

/// Does a Sublime scope selector match a syntax's main scope?
pub fn selector_matches(selector: &str, scope: &str) -> bool {
    if selector.trim().is_empty() {
        return true;
    }
    let Ok(sel) = ScopeSelectors::from_str(selector) else { return false };
    let Ok(stack) = ScopeStack::from_str(scope) else { return false };
    sel.does_match(stack.as_slice()).is_some()
}
