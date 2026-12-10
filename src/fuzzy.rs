/// Scores how well `query` matches `text` as an in-order subsequence (case-insensitive).
/// Higher is better; None when it doesn't match. Rewards runs of matched letters,
/// matches at word starts and matches in the file name part of a path.
pub fn score(query: &str, text: &str) -> Option<i32> {
    let q: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).flat_map(|c| c.to_lowercase()).collect();
    if q.is_empty() {
        return Some(0);
    }
    let t: Vec<char> = text.chars().collect();
    let lower: Vec<char> = t.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let name_start = t.iter().rposition(|c| *c == '/' || *c == '\\').map(|p| p + 1).unwrap_or(0);
    let mut qi = 0;
    let mut total = 0i32;
    let mut run = 0i32;
    let mut prev_match: Option<usize> = None;
    for (i, &c) in lower.iter().enumerate() {
        if qi < q.len() && c == q[qi] {
            let word_start = i == 0 || !t[i - 1].is_alphanumeric() || (t[i].is_uppercase() && t[i - 1].is_lowercase());
            run = if prev_match == Some(i.wrapping_sub(1)) { run + 1 } else { 1 };
            total += 1 + run * 3 + if word_start { 6 } else { 0 } + if i >= name_start { 2 } else { 0 };
            prev_match = Some(i);
            qi += 1;
        }
    }
    if qi < q.len() {
        return None;
    }
    // shorter texts win ties
    Some(total * 10 - t.len() as i32 / 4)
}

#[cfg(test)]
mod tests {
    use super::score;

    #[test]
    fn matches_in_order() {
        assert!(score("mnr", "main.rs").is_some());
        assert!(score("rnm", "main.rs").is_none());
    }

    #[test]
    fn prefers_word_starts() {
        assert!(score("gl", "goto_line").unwrap() > score("gl", "angle").unwrap());
    }
}
