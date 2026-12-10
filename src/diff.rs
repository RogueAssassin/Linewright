//! Which lines differ from the saved file, for the change markers in the gutter.

use crate::buffer::Line;

/// `len` current lines at `start` replace `old_len` saved lines at `old_start`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hunk {
    pub start: usize,
    pub len: usize,
    pub old_start: usize,
    pub old_len: usize,
}

/// Past this many differing lines the whole changed region is reported as one block.
const MAX_EDITS: usize = 1000;

fn same(a: &Line, b: &Line) -> bool {
    std::rc::Rc::ptr_eq(a, b) || a == b
}

pub fn diff(old: &[Line], new: &[Line]) -> Vec<Hunk> {
    let head = old.iter().zip(new).take_while(|(a, b)| same(a, b)).count();
    let tail = old[head..].iter().rev().zip(new[head..].iter().rev()).take_while(|(a, b)| same(a, b)).count();
    let (a, b) = (&old[head..old.len() - tail], &new[head..new.len() - tail]);
    if a.is_empty() && b.is_empty() {
        return Vec::new();
    }
    match matches(a, b) {
        Some(m) => {
            let mut out = Vec::new();
            let (mut x, mut y) = (0, 0);
            for (mx, my) in m.into_iter().chain(std::iter::once((a.len(), b.len()))) {
                if mx > x || my > y {
                    out.push(Hunk { start: head + y, len: my - y, old_start: head + x, old_len: mx - x });
                }
                (x, y) = (mx + 1, my + 1);
            }
            out
        }
        None => vec![Hunk { start: head, len: b.len(), old_start: head, old_len: a.len() }],
    }
}

/// Myers' shortest edit script, returned as the pairs of lines that stay.
fn matches(a: &[Line], b: &[Line]) -> Option<Vec<(usize, usize)>> {
    let (n, m) = (a.len() as isize, b.len() as isize);
    let max = (n + m).min(MAX_EDITS as isize);
    let off = max + 1;
    let mut v = vec![0isize; (2 * max + 3) as usize];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    for d in 0..=max {
        // only diagonals -d..=d are read when walking back
        trace.push(v[(off - d) as usize..=(off + d) as usize].to_vec());
        for k in (-d..=d).step_by(2) {
            let i = (k + off) as usize;
            let mut x = if k == -d || (k != d && v[i - 1] < v[i + 1]) { v[i + 1] } else { v[i - 1] + 1 };
            let mut y = x - k;
            while x < n && y < m && same(&a[x as usize], &b[y as usize]) {
                x += 1;
                y += 1;
            }
            v[i] = x;
            if x >= n && y >= m {
                return Some(walk_back(&trace, n, m));
            }
        }
    }
    None
}

fn walk_back(trace: &[Vec<isize>], mut x: isize, mut y: isize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for d in (1..trace.len() as isize).rev() {
        let at = |k: isize| trace[d as usize][(k + d) as usize];
        let k = x - y;
        let down = k == -d || (k != d && at(k - 1) < at(k + 1));
        let pk = if down { k + 1 } else { k - 1 };
        let px = at(pk);
        let start = if down { px } else { px + 1 };
        while x > start {
            x -= 1;
            y -= 1;
            out.push((x as usize, y as usize));
        }
        (x, y) = (px, px - pk);
    }
    while x > 0 && y > 0 {
        x -= 1;
        y -= 1;
        out.push((x as usize, y as usize));
    }
    out.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(s: &str) -> Vec<Line> {
        s.split(' ').map(|l| std::rc::Rc::new(l.chars().collect())).collect()
    }

    fn h(start: usize, len: usize, old_start: usize, old_len: usize) -> Hunk {
        Hunk { start, len, old_start, old_len }
    }

    #[test]
    fn finds_changed_added_and_removed_lines() {
        let old = lines("a b c d e");
        assert!(diff(&old, &lines("a b c d e")).is_empty());
        assert_eq!(diff(&old, &lines("a B c d e")), vec![h(1, 1, 1, 1)]);
        assert_eq!(diff(&old, &lines("a b x c d e")), vec![h(2, 1, 2, 0)]);
        assert_eq!(diff(&old, &lines("a b d e")), vec![h(2, 0, 2, 1)]);
        assert_eq!(diff(&old, &lines("x a b c e y")), vec![h(0, 1, 0, 0), h(4, 0, 3, 1), h(5, 1, 5, 0)]);
    }

    #[test]
    fn stays_fast_on_a_large_file() {
        let old: Vec<Line> = (0..100_000).map(|i| std::rc::Rc::new(i.to_string().chars().collect())).collect();
        let mut new = old.clone();
        new[10] = Default::default();
        new[99_000] = Default::default();
        let t = std::time::Instant::now();
        assert_eq!(diff(&old, &new).len(), 2);
        println!("diff of 100k lines: {:?}", t.elapsed());
        assert!(t.elapsed().as_millis() < 500);
    }
}

#[cfg(test)]
mod document_tests {
    use crate::buffer::{Document, Pos, Sel};

    #[test]
    fn revert_puts_the_saved_lines_back() {
        let path = std::env::temp_dir().join(format!("qf-revert-{}.txt", std::process::id()));
        std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
        let mut d = Document::load(&path).unwrap();
        assert!(d.changes().is_empty());
        d.set_sels(vec![Sel::at(Pos::new(1, 3))]);
        crate::editor::insert_text(&mut d, "!");
        assert_eq!(d.changes().len(), 1);
        assert!(d.is_dirty());
        assert!(d.revert_change());
        assert!(d.changes().is_empty() && !d.is_dirty());
        let _ = std::fs::remove_file(path);
    }
}
