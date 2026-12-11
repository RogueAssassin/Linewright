//! Emmet-style abbreviations: `ul>li.item*3` then Tab writes the HTML.

const TAGS: &str = "a abbr address article aside audio b blockquote body br button canvas caption code col div dl dt dd em fieldset figure footer form h1 h2 h3 h4 h5 h6 head header hr html i iframe img input label legend li link main meta nav ol option p pre script section select small source span strong style sub sup table tbody td textarea tfoot th thead title tr ul video";
const VOID: &str = "area base br col embed hr img input link meta source track wbr";
const MAX_ELEMENTS: usize = 500;

fn is_one_of(list: &str, word: &str) -> bool {
    list.split(' ').any(|t| t == word)
}

struct Node {
    name: String,
    id: String,
    classes: Vec<String>,
    attrs: String,
    text: String,
    count: usize,
    children: Vec<Node>,
}

/// The abbreviation that ends `before` (the line up to the cursor), if there is one.
pub fn find(before: &str) -> Option<&str> {
    // spaces only belong inside {text} and [attributes]
    let mut depth = 0;
    let mut start = before.len();
    for (i, c) in before.char_indices().rev() {
        match c {
            '}' | ']' => depth += 1,
            '{' | '[' => depth -= 1,
            c if c.is_whitespace() && depth == 0 => break,
            // the end of an ordinary tag, not a `>` inside the abbreviation
            '>' if depth == 0 && before[..i].rfind('<').is_some_and(|o| !before[o..i].contains('>')) => break,
            _ => {}
        }
        start = i;
    }
    let abbr = &before[start..];
    (!abbr.is_empty() && !abbr.contains('<')).then_some(abbr)
}

/// The abbreviation written out as a snippet, or None if it isn't one.
pub fn expand(abbr: &str) -> Option<String> {
    let plain = abbr.chars().all(|c| c.is_ascii_alphanumeric());
    if plain && !is_one_of(TAGS, abbr) {
        return None;
    }
    // ordinary prose ("end." or "Yes+") is left alone
    let first = abbr.split(['>', '+', '*', '#', '.', '[', '{']).next()?;
    if !first.is_empty() && !is_one_of(TAGS, first) && !first.contains('-') {
        return None;
    }
    if abbr.ends_with(['>', '+', '*', '#', '.']) {
        return None;
    }
    let chars: Vec<char> = abbr.chars().collect();
    let mut i = 0;
    let (mut total, mut stop) = (0, 0);
    let nodes = siblings(&chars, &mut i, 0)?;
    if i != chars.len() {
        return None;
    }
    let mut out = Vec::new();
    for n in &nodes {
        write(n, "", 0, &mut out, &mut total, &mut stop)?;
    }
    Some(out.join("\n"))
}

fn word(c: &[char], i: &mut usize) -> String {
    let from = *i;
    while c.get(*i).is_some_and(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ':' | '$')) {
        *i += 1;
    }
    c[from..*i].iter().collect()
}

fn until(c: &[char], i: &mut usize, end: char) -> Option<String> {
    let len = c[*i + 1..].iter().position(|&x| x == end)?;
    let s = c[*i + 1..*i + 1 + len].iter().collect();
    *i += len + 2;
    Some(s)
}

fn siblings(c: &[char], i: &mut usize, depth: usize) -> Option<Vec<Node>> {
    if depth > 32 {
        return None;
    }
    let mut list = Vec::new();
    loop {
        let mut n = Node { name: word(c, i), id: String::new(), classes: Vec::new(), attrs: String::new(), text: String::new(), count: 1, children: Vec::new() };
        let from = *i;
        loop {
            match c.get(*i) {
                Some('#') => {
                    *i += 1;
                    n.id = word(c, i);
                }
                Some('.') => {
                    *i += 1;
                    n.classes.push(word(c, i));
                }
                Some('[') => n.attrs = until(c, i, ']')?,
                Some('{') => n.text = until(c, i, '}')?,
                Some('*') => {
                    *i += 1;
                    n.count = word(c, i).parse().ok().filter(|&k| k <= MAX_ELEMENTS)?;
                }
                _ => break,
            }
        }
        if n.name.is_empty() && *i == from {
            return None;
        }
        if c.get(*i) == Some(&'>') {
            *i += 1;
            n.children = siblings(c, i, depth + 1)?;
        }
        list.push(n);
        if c.get(*i) != Some(&'+') {
            return Some(list);
        }
        *i += 1;
    }
}

fn write(n: &Node, parent: &str, depth: usize, out: &mut Vec<String>, total: &mut usize, stop: &mut usize) -> Option<()> {
    let name = match (n.name.as_str(), parent) {
        ("", "ul" | "ol") => "li",
        ("", "table" | "tbody" | "thead") => "tr",
        ("", "tr") => "td",
        ("", "select") => "option",
        ("", _) => "div",
        (name, _) => name,
    };
    for k in 1..=n.count {
        *total += 1;
        if *total > MAX_ELEMENTS {
            return None;
        }
        // `$` counts the repeats; anything else that looks like a snippet field is escaped
        let fill = |s: &str| s.replace('$', &k.to_string()).replace('\\', "\\\\");
        let mut field = || {
            *stop += 1;
            format!("${{{stop}}}")
        };
        let mut tag = name.to_string();
        if !n.id.is_empty() {
            tag += &format!(" id=\"{}\"", fill(&n.id));
        }
        if !n.classes.is_empty() {
            tag += &format!(" class=\"{}\"", fill(&n.classes.join(" ")));
        }
        match name {
            "a" if !n.attrs.contains("href") => tag += &format!(" href=\"{}\"", field()),
            "img" if !n.attrs.contains("src") => tag += &format!(" src=\"{}\" alt=\"{}\"", field(), field()),
            _ => {}
        }
        if !n.attrs.is_empty() {
            tag += &format!(" {}", fill(&n.attrs));
        }
        let pad = "\t".repeat(depth);
        if is_one_of(VOID, name) {
            out.push(format!("{pad}<{tag}>"));
        } else if n.children.is_empty() {
            let inside = if n.text.is_empty() { field() } else { fill(&n.text) };
            out.push(format!("{pad}<{tag}>{inside}</{name}>"));
        } else {
            out.push(format!("{pad}<{tag}>{}", fill(&n.text)));
            for child in &n.children {
                write(child, name, depth + 1, out, total, stop)?;
            }
            out.push(format!("{pad}</{name}>"));
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_classes_text_and_numbers() {
        assert_eq!(expand("ul>li.item$*2").unwrap(), "<ul>\n\t<li class=\"item1\">${1}</li>\n\t<li class=\"item2\">${2}</li>\n</ul>");
        assert_eq!(expand("#top+p{Hi there}").unwrap(), "<div id=\"top\">${1}</div>\n<p>Hi there</p>");
        assert_eq!(expand("a[title=x]").unwrap(), "<a href=\"${1}\" title=x>${2}</a>");
        assert_eq!(expand("hello"), None);
        assert_eq!(expand("end."), None);
        assert_eq!(expand("li*100000"), None);
    }

    #[test]
    fn finds_the_abbreviation_before_the_cursor() {
        assert_eq!(find("  <p>ul>li"), Some("ul>li"));
        assert_eq!(find("see p{a b}"), Some("p{a b}"));
        assert_eq!(find("<div "), None);
    }
}
