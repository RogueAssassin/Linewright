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
            name: "Ember (dark)",
            dark: true,
            background: rgb(0x1f, 0x22, 0x28),
            foreground: rgb(0xd4, 0xd8, 0xdf),
            gutter_text: rgb(0x55, 0x5c, 0x68),
            gutter_text_active: rgb(0xc0, 0xc6, 0xd0),
            line_highlight: rgb(0x27, 0x2b, 0x33),
            selection: rgb(0x36, 0x42, 0x55),
            selection_border: rgb(0x5d, 0x6f, 0x8e),
            find_highlight: Color32::from_rgba_unmultiplied(0xc0, 0x8a, 0x20, 110),
            caret: rgb(0xff, 0xb3, 0x47),
            indent_guide: rgb(0x31, 0x36, 0x40),
            chrome: rgb(0x17, 0x19, 0x1e),
            chrome_text: rgb(0x9a, 0xa1, 0xad),
            tab_active: rgb(0x1f, 0x22, 0x28),
            tab_inactive: rgb(0x17, 0x19, 0x1e),
            accent: rgb(0xff, 0x8c, 0x42),
            sidebar: rgb(0x1a, 0x1c, 0x21),
            sidebar_text: rgb(0xb4, 0xba, 0xc4),
            status_bar: rgb(0x14, 0x16, 0x1a),
            status_text: rgb(0x9a, 0xa1, 0xad),
            popup: rgb(0x2a, 0x2e, 0x37),
            popup_selected: rgb(0x3d, 0x44, 0x52),
            minimap_view: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
            bracket: rgb(0xff, 0xb3, 0x47),
            bracket_fill: Color32::from_rgba_unmultiplied(0xff, 0xb3, 0x47, 30),
            keyword: rgb(0xe8, 0x7c, 0x9c),
            type_name: rgb(0x66, 0xc7, 0xd4),
            string: rgb(0xa9, 0xcc, 0x8a),
            number: rgb(0xc4, 0x9d, 0xf0),
            constant: rgb(0xc4, 0x9d, 0xf0),
            comment: rgb(0x6c, 0x75, 0x84),
            function: rgb(0x72, 0xb2, 0xf2),
            variable: rgb(0xe6, 0xb6, 0x73),
            operator: rgb(0x93, 0x9d, 0xad),
            punct: rgb(0x8a, 0x93, 0xa2),
            tag: rgb(0xe8, 0x7c, 0x9c),
            error: rgb(0xf0, 0x6a, 0x6a),
        }
    }

    /// Light theme on a warm off-white, so it's easy on the eyes.
    pub fn paper() -> Theme {
        Theme {
            name: "Paper (light)",
            dark: false,
            background: rgb(0xec, 0xe8, 0xe0),
            foreground: rgb(0x2f, 0x33, 0x3a),
            gutter_text: rgb(0xa0, 0x9c, 0x94),
            gutter_text_active: rgb(0x4c, 0x4f, 0x56),
            line_highlight: rgb(0xe3, 0xde, 0xd5),
            selection: rgb(0xc8, 0xd5, 0xe6),
            selection_border: rgb(0x94, 0xac, 0xd0),
            find_highlight: Color32::from_rgba_unmultiplied(0xf0, 0xc0, 0x50, 150),
            caret: rgb(0xc2, 0x55, 0x1a),
            indent_guide: rgb(0xd8, 0xd3, 0xc9),
            chrome: rgb(0xde, 0xda, 0xd1),
            chrome_text: rgb(0x5d, 0x60, 0x68),
            tab_active: rgb(0xec, 0xe8, 0xe0),
            tab_inactive: rgb(0xd5, 0xd0, 0xc6),
            accent: rgb(0xcf, 0x64, 0x20),
            sidebar: rgb(0xe4, 0xe0, 0xd7),
            sidebar_text: rgb(0x3b, 0x3f, 0x46),
            status_bar: rgb(0xd8, 0xd3, 0xc9),
            status_text: rgb(0x4d, 0x50, 0x58),
            popup: rgb(0xf3, 0xf0, 0xea),
            popup_selected: rgb(0xd6, 0xdf, 0xeb),
            minimap_view: Color32::from_rgba_unmultiplied(0, 0, 0, 18),
            bracket: rgb(0xc2, 0x55, 0x1a),
            bracket_fill: Color32::from_rgba_unmultiplied(0xc2, 0x55, 0x1a, 32),
            keyword: rgb(0xa8, 0x32, 0x5e),
            type_name: rgb(0x17, 0x70, 0x7f),
            string: rgb(0x4b, 0x7a, 0x2a),
            number: rgb(0x78, 0x45, 0xb0),
            constant: rgb(0x78, 0x45, 0xb0),
            comment: rgb(0x8d, 0x8b, 0x85),
            function: rgb(0x2a, 0x5f, 0xa8),
            variable: rgb(0x9a, 0x5b, 0x06),
            operator: rgb(0x6b, 0x6f, 0x76),
            punct: rgb(0x6b, 0x6f, 0x76),
            tag: rgb(0xa8, 0x32, 0x5e),
            error: rgb(0xc4, 0x30, 0x30),
        }
    }

    pub fn by_name(name: &str) -> Theme {
        if name.eq_ignore_ascii_case(Theme::paper().name) {
            Theme::paper()
        } else {
            Theme::ember()
        }
    }
}
