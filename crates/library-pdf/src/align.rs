//! Two writings of one text side by side, where each has things the other hasn't.

use std::collections::HashMap;

/// Something as short as a list's number is passed over when this many characters after it are the same,
/// fewer when no place has that many: an item may have no more.
const SAME: [usize; 3] = [4, 3, 2];
const SHORT: usize = 8;
/// Something longer, when this many are: enough not to be so by chance.
const SURE: usize = 12;

/// The characters of `a` that are in `b` too, in their order.
pub(crate) fn pairs(a: &[char], b: &[char]) -> Vec<(usize, usize)> {
    let same = |i: usize, j: usize, n: usize| a.get(i..i + n).is_some_and(|x| b.get(j..j + n) == Some(x));
    // Where each run of `SURE` characters is in `b`: made when the first longer difference comes.
    let mut runs: Option<HashMap<&[char], Vec<usize>>> = None;
    let mut out = Vec::with_capacity(a.len());
    let (mut i, mut j) = (0, 0);
    while let (Some(x), Some(y)) = (a.get(i), b.get(j)) {
        if x == y {
            out.push((i, j));
            (i, j) = (i + 1, j + 1);
            continue;
        }
        let short = SAME.iter().find_map(|&n| (1..=SHORT).flat_map(|d| (0..=d).map(move |k| (k, d - k))).find(|(di, dj)| same(i + di, j + dj, n)));
        let (di, dj) = match short {
            Some(d) => d,
            None => {
                let runs = runs.get_or_insert_with(|| {
                    let mut all: HashMap<&[char], Vec<usize>> = HashMap::new();
                    b.windows(SURE).enumerate().for_each(|(at, run)| all.entry(run).or_default().push(at));
                    all
                });
                let mut best: Option<(usize, usize)> = None;
                for (di, run) in a.get(i..).unwrap_or_default().windows(SURE).enumerate() {
                    if best.is_some_and(|(x, y)| di >= x + y) {
                        break;
                    }
                    let Some(at) = runs.get(run) else { continue };
                    if let Some(at) = at.get(at.partition_point(|at| *at < j))
                        && best.is_none_or(|(x, y)| di + at - j < x + y)
                    {
                        best = Some((di, at - j));
                    }
                }
                let Some(best) = best else { break };
                best
            }
        };
        (i, j) = (i + di, j + dj);
    }
    out
}
