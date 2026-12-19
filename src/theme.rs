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
    /// Second brand colour: the caret, unsaved marks and the language pill.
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
            name: "Signal (dark)",
            dark: true,
            background: rgb(0x18, 0x1d, 0x2c),
            foreground: rgb(0xe6, 0xeb, 0xf5),
            gutter_text: rgb(0x55, 0x60, 0x7c),
            gutter_text_active: rgb(0xc3, 0xcb, 0xe0),
            line_highlight: rgb(0x20, 0x27, 0x3a),
            selection: rgb(0x2f, 0x41, 0x66),
            selection_border: rgb(0x40, 0xd6, 0xc4),
            find_highlight: Color32::from_rgba_unmultiplied(0xc0, 0x8a, 0x20, 110),
            caret: rgb(0xff, 0xb2, 0x3e),
            indent_guide: rgb(0x2a, 0x32, 0x49),
            chrome: rgb(0x20, 0x27, 0x39),
            chrome_text: rgb(0x97, 0xa3, 0xc2),
            tab_active: rgb(0x18, 0x1d, 0x2c),
            tab_inactive: rgb(0x20, 0x27, 0x39),
            warm: rgb(0xff, 0xb2, 0x3e),
            rail: rgb(0x14, 0x19, 0x27),
            accent: rgb(0x40, 0xd6, 0xc4),
            sidebar: rgb(0x1c, 0x22, 0x34),
            sidebar_text: rgb(0xbc, 0xc5, 0xdc),
            status_bar: rgb(0x40, 0xd6, 0xc4),
            status_text: rgb(0x06, 0x23, 0x1f),
            popup: rgb(0x26, 0x2e, 0x44),
            popup_selected: rgb(0x35, 0x40, 0x60),
            minimap_view: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
            bracket: rgb(0xff, 0xb2, 0x3e),
            bracket_fill: Color32::from_rgba_unmultiplied(0xff, 0xb2, 0x3e, 34),
            keyword: rgb(0xf2, 0x7f, 0xa5),
            type_name: rgb(0x5f, 0xd3, 0xe0),
            string: rgb(0xa6, 0xd9, 0x8b),
            number: rgb(0xc4, 0xa0, 0xff),
            constant: rgb(0xc4, 0xa0, 0xff),
            comment: rgb(0x6c, 0x78, 0x95),
            function: rgb(0x74, 0xb6, 0xff),
            variable: rgb(0xff, 0xc4, 0x6b),
            operator: rgb(0x97, 0xa3, 0xc2),
            punct: rgb(0x8b, 0x96, 0xb4),
            tag: rgb(0xf2, 0x7f, 0xa5),
            error: rgb(0xff, 0x6b, 0x74),
        }
    }

    /// Light theme on a cool off-white, with no pure white behind the text.
    pub fn paper() -> Theme {
        Theme {
            name: "Signal (light)",
            dark: false,
            background: rgb(0xf4, 0xf6, 0xfa),
            foreground: rgb(0x23, 0x2a, 0x3d),
            gutter_text: rgb(0x9a, 0xa3, 0xb8),
            gutter_text_active: rgb(0x3d, 0x46, 0x5e),
            line_highlight: rgb(0xe9, 0xed, 0xf5),
            selection: rgb(0xc9, 0xdc, 0xf5),
            selection_border: rgb(0x0b, 0x7f, 0x72),
            find_highlight: Color32::from_rgba_unmultiplied(0xf0, 0xc0, 0x50, 150),
            caret: rgb(0xb9, 0x6a, 0x00),
            indent_guide: rgb(0xdb, 0xe0, 0xea),
            chrome: rgb(0xe6, 0xea, 0xf2),
            chrome_text: rgb(0x52, 0x5c, 0x76),
            tab_active: rgb(0xf4, 0xf6, 0xfa),
            tab_inactive: rgb(0xe6, 0xea, 0xf2),
            warm: rgb(0xb9, 0x6a, 0x00),
            rail: rgb(0xda, 0xe0, 0xeb),
            accent: rgb(0x0b, 0x7f, 0x72),
            sidebar: rgb(0xec, 0xf0, 0xf6),
            sidebar_text: rgb(0x33, 0x3c, 0x54),
            status_bar: rgb(0x0b, 0x7f, 0x72),
            status_text: rgb(0xf2, 0xff, 0xfc),
            popup: rgb(0xfb, 0xfc, 0xfe),
            popup_selected: rgb(0xd5, 0xe6, 0xf4),
            minimap_view: Color32::from_rgba_unmultiplied(0, 0, 0, 18),
            bracket: rgb(0xb9, 0x6a, 0x00),
            bracket_fill: Color32::from_rgba_unmultiplied(0xb9, 0x6a, 0x00, 32),
            keyword: rgb(0xb0, 0x2a, 0x63),
            type_name: rgb(0x0a, 0x6f, 0x86),
            string: rgb(0x3d, 0x7a, 0x22),
            number: rgb(0x6f, 0x3f, 0xc0),
            constant: rgb(0x6f, 0x3f, 0xc0),
            comment: rgb(0x7b, 0x84, 0x9b),
            function: rgb(0x1f, 0x5f, 0xbf),
            variable: rgb(0x93, 0x59, 0x0a),
            operator: rgb(0x5d, 0x67, 0x82),
            punct: rgb(0x5d, 0x67, 0x82),
            tag: rgb(0xb0, 0x2a, 0x63),
            error: rgb(0xc4, 0x30, 0x3a),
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
