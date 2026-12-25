//! Samples with fewer vortices, for tests that need no number of theirs (T2725).

/// The `.avl` text with `n` vortices along the chord of every surface, for a
/// test that needs the sample's surfaces, controls and polars but not its
/// numbers: b737 with two solves in a tenth of its time.
///
/// # Panics
/// If a surface's `Nchord` is not a number above `n`.
#[must_use]
pub fn with_chordwise(avl: &str, n: u32) -> String {
    let mut out = String::new();
    // Lines of the surface so far, its keyword the first.
    let mut lines = 0;
    for line in avl.lines() {
        let comment = line.starts_with(['#', '!']) || line.trim().is_empty();
        lines += usize::from(lines > 0 && !comment);
        if line.trim() == "SURFACE" {
            lines = 1;
        }
        if lines == 3 {
            let line = line.trim_start();
            let end = line.find(char::is_whitespace).expect("Nchord and Cspace");
            let own: u32 = line[..end].parse().expect("Nchord");
            assert!(own > n, "{line}");
            out += &format!("{n}{}", &line[end..]);
            lines = 0;
        } else {
            out += line;
        }
        out += "\n";
    }
    out
}

#[cfg(test)]
mod tests {
    use super::with_chordwise;

    #[test]
    fn b737s_seven_surfaces_have_two_and_nothing_else_changes() {
        let text = std::fs::read_to_string(crate::runs_dir().join("b737.avl")).unwrap();
        let coarse = with_chordwise(&text, 2);
        assert_eq!(text.lines().count(), coarse.lines().count());
        let changed: Vec<(&str, &str)> = text
            .lines()
            .zip(coarse.lines())
            .filter(|(a, b)| a != b)
            .collect();
        assert_eq!(changed.len(), 7);
        for (own, two) in changed {
            let (own, two): (Vec<&str>, Vec<&str>) = (
                own.split_whitespace().collect(),
                two.split_whitespace().collect(),
            );
            assert!(own[0].parse::<u32>().unwrap() > 2, "{own:?}");
            assert_eq!((two[0], &two[1..]), ("2", &own[1..]));
        }
    }

    #[test]
    #[should_panic(expected = "12  1.0")]
    fn more_vortices_are_refused() {
        let _ = with_chordwise("name\nSURFACE\nWing\n# comment\n\n12  1.0\n", 12);
    }
}
