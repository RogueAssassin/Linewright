use eframe::egui::Color32;

/// Colours for the whole window. Two built-in themes.
///
/// The code colours keep few groups so code reads cleanly: keywords, types, functions,
/// strings, numbers/constants, parameters/attributes, comments, and quiet punctuation.
#[derive(Clone)]
pub struct Theme {
    pub name: &'static str,
    pub dark: bool,
    pub background: Color32,
    pub foreground: Color32,
    pub gutter_text: Color32,
    pub gutter_text_active: Color32,
    pub line_highlight: Color32,
    pub selection: Color32,
    pub selection_border: Color32,
    pub find_highlight: Color32,
    pub caret: Color32,
    pub indent_guide: Color32,
    pub chrome: Color32,
    pub chrome_text: Color32,
    pub tab_active: Color32,
    pub tab_inactive: Color32,
    pub accent: Color32,
    /// Marks what needs attention: unsaved files and changed lines.
    pub warm: Color32,
    /// The icon strip down the left side.
    pub rail: Color32,
    pub sidebar: Color32,
    pub sidebar_text: Color32,
    pub status_bar: Color32,
    pub status_text: Color32,
    pub popup: Color32,
    pub popup_selected: Color32,
    pub minimap_view: Color32,
    pub bracket: Color32,
    pub bracket_fill: Color32,
    // code
    pub keyword: Color32,
    pub type_name: Color32,
    pub string: Color32,
    pub number: Color32,
    pub constant: Color32,
    pub comment: Color32,
    pub function: Color32,
    pub variable: Color32,
    pub operator: Color32,
    pub punct: Color32,
    pub tag: Color32,
    pub error: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl Theme {
    pub fn ember() -> Theme {
        Theme {
            name: "Graphite (dark)",
            dark: true,
            background: rgb(0x1e, 0x1f, 0x22),
            foreground: rgb(0xd5, 0xd7, 0xdb),
            gutter_text: rgb(0x5c, 0x5f, 0x66),
            gutter_text_active: rgb(0xb9, 0xbc, 0xc2),
            line_highlight: rgb(0x26, 0x28, 0x2c),
            selection: rgb(0x2d, 0x4a, 0x6e),
            selection_border: rgb(0x4c, 0x8d, 0xde),
            find_highlight: Color32::from_rgba_unmultiplied(0xc0, 0x8a, 0x20, 110),
            caret: rgb(0xe6, 0xe8, 0xeb),
            indent_guide: rgb(0x33, 0x35, 0x3a),
            chrome: rgb(0x2b, 0x2d, 0x30),
            chrome_text: rgb(0xa2, 0xa6, 0xad),
            tab_active: rgb(0x1e, 0x1f, 0x22),
            tab_inactive: rgb(0x2b, 0x2d, 0x30),
            warm: rgb(0xd9, 0xa3, 0x43),
            rail: rgb(0x2b, 0x2d, 0x30),
            accent: rgb(0x5b, 0x9b, 0xf0),
            sidebar: rgb(0x25, 0x26, 0x2a),
            sidebar_text: rgb(0xc2, 0xc5, 0xcb),
            status_bar: rgb(0x2b, 0x2d, 0x30),
            status_text: rgb(0xa2, 0xa6, 0xad),
            popup: rgb(0x2f, 0x31, 0x35),
            popup_selected: rgb(0x3f, 0x42, 0x48),
            minimap_view: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
            bracket: rgb(0xd9, 0xa3, 0x43),
            bracket_fill: Color32::from_rgba_unmultiplied(0xd9, 0xa3, 0x43, 30),
            keyword: rgb(0x7f, 0xaf, 0xea),
            type_name: rgb(0x67, 0xbf, 0xb0),
            string: rgb(0xce, 0x9e, 0x7e),
            number: rgb(0xb0, 0xc9, 0x9a),
            constant: rgb(0xb0, 0xc9, 0x9a),
            comment: rgb(0x74, 0x88, 0x6c),
            function: rgb(0xd8, 0xce, 0x98),
            variable: rgb(0xa7, 0xc8, 0xe6),
            operator: rgb(0xa9, 0xad, 0xb4),
            punct: rgb(0x9a, 0x9e, 0xa6),
            tag: rgb(0x7f, 0xaf, 0xea),
            error: rgb(0xee, 0x6d, 0x6d),
        }
    }

    /// Light theme: a neutral near-white with grey panels.
    pub fn paper() -> Theme {
        Theme {
            name: "Graphite (light)",
            dark: false,
            background: rgb(0xfb, 0xfb, 0xfc),
            foreground: rgb(0x24, 0x26, 0x2b),
            gutter_text: rgb(0xa0, 0xa4, 0xab),
            gutter_text_active: rgb(0x3c, 0x3f, 0x45),
            line_highlight: rgb(0xf0, 0xf1, 0xf3),
            selection: rgb(0xc5, 0xdb, 0xf8),
            selection_border: rgb(0x26, 0x68, 0xc5),
            find_highlight: Color32::from_rgba_unmultiplied(0xf0, 0xc0, 0x50, 150),
            caret: rgb(0x24, 0x26, 0x2b),
            indent_guide: rgb(0xe2, 0xe3, 0xe6),
            chrome: rgb(0xec, 0xec, 0xee),
            chrome_text: rgb(0x55, 0x58, 0x5f),
            tab_active: rgb(0xfb, 0xfb, 0xfc),
            tab_inactive: rgb(0xec, 0xec, 0xee),
            warm: rgb(0x99, 0x66, 0x0a),
            rail: rgb(0xec, 0xec, 0xee),
            accent: rgb(0x26, 0x68, 0xc5),
            sidebar: rgb(0xf3, 0xf3, 0xf5),
            sidebar_text: rgb(0x34, 0x36, 0x3c),
            status_bar: rgb(0xec, 0xec, 0xee),
            status_text: rgb(0x55, 0x58, 0x5f),
            popup: rgb(0xff, 0xff, 0xff),
            popup_selected: rgb(0xdd, 0xe3, 0xec),
            minimap_view: Color32::from_rgba_unmultiplied(0, 0, 0, 18),
            bracket: rgb(0x99, 0x66, 0x0a),
            bracket_fill: Color32::from_rgba_unmultiplied(0x99, 0x66, 0x0a, 32),
            keyword: rgb(0x0b, 0x55, 0xb8),
            type_name: rgb(0x0b, 0x73, 0x6a),
            string: rgb(0x9c, 0x44, 0x1c),
            number: rgb(0x1d, 0x70, 0x44),
            constant: rgb(0x1d, 0x70, 0x44),
            comment: rgb(0x59, 0x73, 0x50),
            function: rgb(0x74, 0x56, 0x00),
            variable: rgb(0x1f, 0x45, 0x68),
            operator: rgb(0x50, 0x54, 0x5c),
            punct: rgb(0x5d, 0x61, 0x6a),
            tag: rgb(0x0b, 0x55, 0xb8),
            error: rgb(0xbd, 0x2c, 0x35),
        }
    }

    pub fn by_name(name: &str) -> Theme {
        // matched by the "(light)" suffix so a theme saved by an older version still loads
        if name.ends_with("(light)") {
            Theme::paper()
        } else {
            Theme::ember()
        }
    }
}
