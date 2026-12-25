//! This year against last year, for `--year`.

use std::collections::HashMap;

/// Programs need this many runs in a year before a change in them means anything.
const MIN_RUNS: usize = 5;

#[derive(Debug, PartialEq)]
pub struct Compare {
    pub previous_year: i64,
    pub previous_total: usize,
    /// The program that grew the most, by ratio: (name, last year, this year).
    pub riser: Option<(String, usize, usize)>,
    /// The most used program this year that wasn't run at all last year.
    pub newcomer: Option<(String, usize)>,
}

/// `now` and `before` are program counts, most used first, as in `Stats::programs`.
pub fn compare(
    previous_year: i64,
    previous_total: usize,
    now: &[(String, usize)],
    before: &[(String, usize)],
) -> Option<Compare> {
    if previous_total == 0 {
        return None;
    }
    let old: HashMap<&str, usize> = before.iter().map(|(p, n)| (p.as_str(), *n)).collect();
    let riser = now
        .iter()
        .filter_map(|(p, n)| {
            let b = *old.get(p.as_str())?;
            (b >= MIN_RUNS && *n > b).then(|| (p.clone(), b, *n))
        })
        // Compare n/b ratios without floats: n1/b1 > n2/b2  <=>  n1*b2 > n2*b1.
        // `now` is sorted by count, so on equal ratios the busier program wins.
        .reduce(|best, c| if c.2 * best.1 > best.2 * c.1 { c } else { best });
    let newcomer = now
        .iter()
        .find(|(p, n)| *n >= MIN_RUNS && !old.contains_key(p.as_str()))
        .map(|(p, n)| (p.clone(), *n));
    Some(Compare {
        previous_year,
        previous_total,
        riser,
        newcomer,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(v: &[(&str, usize)]) -> Vec<(String, usize)> {
        v.iter().map(|(p, n)| (p.to_string(), *n)).collect()
    }

    #[test]
    fn finds_the_fastest_riser_and_the_newcomer() {
        let now = counts(&[("git", 300), ("cargo", 120), ("uv", 40), ("ls", 30)]);
        let before = counts(&[("git", 250), ("cargo", 30), ("pip", 20), ("ls", 31)]);
        let c = compare(2025, 400, &now, &before).unwrap();
        assert_eq!(c.riser, Some(("cargo".into(), 30, 120)));
        assert_eq!(c.newcomer, Some(("uv".into(), 40)));
    }

    #[test]
    fn small_counts_are_noise() {
        // 1 -> 50 is a huge ratio, but one run last year says nothing.
        let now = counts(&[("make", 50), ("htop", 2)]);
        let before = counts(&[("make", 1)]);
        let c = compare(2025, 1, &now, &before).unwrap();
        assert_eq!(c.riser, None);
        assert_eq!(c.newcomer, None);
    }

    #[test]
    fn no_history_last_year_means_no_comparison() {
        assert_eq!(compare(2025, 0, &counts(&[("ls", 9)]), &[]), None);
    }
}
