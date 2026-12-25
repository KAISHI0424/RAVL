//! The lines of `--progress` (`volar sweep`, T2808; `volar grid`, T2806;
//! `volar replay`, T2815).

/// Which calls of a progress callback print a line: those that change the
/// whole percent (every batch of up to 100 points does; the last reaches
/// 100).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Lines {
    percent: usize,
}

impl Lines {
    /// `N of M points` with `done` of `total` points solved, or `None` when
    /// the whole percent is still the last call's.
    pub fn next(&mut self, done: usize, total: usize) -> Option<String> {
        self.next_of(done, total, "points")
    }

    /// [`Lines::next`] for other things than points: `N of M {things}`.
    pub fn next_of(&mut self, done: usize, total: usize, things: &str) -> Option<String> {
        let now = done * 100 / total.max(1);
        let changed = now != self.percent;
        self.percent = now;
        changed.then(|| format!("{done} of {total} {things}"))
    }
}

#[cfg(test)]
mod tests {
    use super::Lines;

    #[test]
    fn a_line_per_whole_percent() {
        for (total, batch, count) in [
            (6, 2, 3),
            (6, 4, 2),
            (1, 8, 1),
            (100, 1, 100),
            (1000, 4, 100),
        ] {
            let mut lines = Lines::default();
            let mut all = Vec::new();
            let mut done = 0;
            while done < total {
                done = (done + batch).min(total);
                all.extend(lines.next(done, total));
            }
            assert_eq!(all.len(), count, "{total} points by {batch}");
            assert_eq!(all.last(), Some(&format!("{total} of {total} points")));
        }
        assert_eq!(Lines::default().next(0, 0), None);
    }
}
