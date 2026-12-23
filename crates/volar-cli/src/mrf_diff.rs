//! Comparing two MRF files (AVL's machine-readable output, `MRFOUT`) the
//! way VOLAR's tests compare its own MRF files with AVL's (task T718): the
//! text and layout of every line must be equal, and the numbers (AVL's
//! `ES23.15` fields) may differ by a tolerance relative to the largest
//! number on the second file's line (at least 1).

/// The largest number difference found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Worst {
    /// The 1-based line number.
    pub line: usize,
    /// The number in the first file.
    pub a: f64,
    /// The number in the second file.
    pub b: f64,
    /// `|a - b|` over the largest magnitude on the second file's line (at
    /// least 1).
    pub err: f64,
}

/// Two files with the same text and layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Summary {
    /// Lines in each file.
    pub lines: usize,
    /// Numbers in each file.
    pub numbers: usize,
    /// The largest difference, `None` when every number is equal.
    pub worst: Option<Worst>,
}

/// Why two files can't be compared number by number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mismatch {
    /// The files have different line counts.
    Lines {
        /// Lines in the first file.
        a: usize,
        /// Lines in the second file.
        b: usize,
    },
    /// A line's numbers stand at different places.
    Layout {
        /// The 1-based line number.
        line: usize,
    },
    /// A line's text (everything but its numbers) differs.
    Text {
        /// The 1-based line number.
        line: usize,
    },
}

/// The `ES23.15` numbers of a line: each one's first byte and value. A
/// number is the 23 bytes ending 4 bytes after an `E` (`d.dddE+dd`), when
/// they read as a number.
fn numbers(l: &str) -> Vec<(usize, f64)> {
    l.match_indices('E')
        .filter_map(|(k, _)| {
            let start = k.checked_sub(19)?;
            l.get(start..k + 4)?.trim().parse().ok().map(|v| (start, v))
        })
        .collect()
}

/// The line with each number's 23 bytes replaced by `#`.
fn masked(l: &str, n: &[(usize, f64)]) -> Vec<u8> {
    let mut b = l.as_bytes().to_vec();
    for (start, _) in n {
        b[*start..start + 23].fill(b'#');
    }
    b
}

/// Compares two MRF files' text (CRLF line ends read as LF). The second
/// file is the reference: each difference is relative to the largest
/// magnitude on its line there (at least 1).
pub fn compare(a: &str, b: &str) -> Result<Summary, Mismatch> {
    let al: Vec<&str> = a.lines().collect();
    let bl: Vec<&str> = b.lines().collect();
    if al.len() != bl.len() {
        return Err(Mismatch::Lines {
            a: al.len(),
            b: bl.len(),
        });
    }
    let mut worst: Option<Worst> = None;
    let mut count = 0;
    for (i, (x, y)) in al.iter().zip(&bl).enumerate() {
        let line = i + 1;
        let (xn, yn) = (numbers(x), numbers(y));
        if !xn.iter().map(|n| n.0).eq(yn.iter().map(|n| n.0)) {
            return Err(Mismatch::Layout { line });
        }
        if masked(x, &xn) != masked(y, &yn) {
            return Err(Mismatch::Text { line });
        }
        count += xn.len();
        let peak = yn.iter().fold(1.0f64, |m, n| m.max(n.1.abs()));
        for ((_, va), (_, vb)) in xn.iter().zip(&yn) {
            let err = (va - vb).abs() / peak;
            if err > 0.0 && worst.is_none_or(|w| err > w.err) {
                worst = Some(Worst {
                    line,
                    a: *va,
                    b: *vb,
                    err,
                });
            }
        }
    }
    Ok(Summary {
        lines: al.len(),
        numbers: count,
        worst,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "CNC\nVERSION 1.0\nStrip Loadings:  XM, YM\n  2   | # strips\n";

    fn row(x: f64, y: f64) -> String {
        format!("{} {}\n", es(x), es(y))
    }

    /// Fortran's ES23.15 for the values used here.
    fn es(v: f64) -> String {
        let s = format!("{v:.15E}");
        let (m, e) = s.split_once('E').unwrap();
        let e: i32 = e.parse().unwrap();
        let sign = if e < 0 { '-' } else { '+' };
        format!("{:>23}", format!("{m}E{sign}{:02}", e.abs()))
    }

    fn file(rows: &[(f64, f64)]) -> String {
        let mut s = HEAD.to_string();
        for (x, y) in rows {
            s.push_str(&row(*x, *y));
        }
        s
    }

    #[test]
    fn es_matches_avls_layout() {
        assert_eq!(es(1.018814996554403e-2), "  1.018814996554403E-02");
        assert_eq!(es(-4.259271713624377), " -4.259271713624377E+00");
    }

    #[test]
    fn equal_files() {
        let a = file(&[(1.0, -2.5), (0.0, 3e-4)]);
        let s = compare(&a, &a).unwrap();
        assert_eq!(
            s,
            Summary {
                lines: 6,
                numbers: 4,
                worst: None
            }
        );
        // CRLF line ends read the same.
        assert_eq!(compare(&a.replace('\n', "\r\n"), &a), Ok(s));
    }

    #[test]
    fn worst_is_relative_to_the_lines_largest_at_least_one() {
        let b = file(&[(100.0, 1.0), (0.25, 0.5)]);
        // 1e-6 on a line whose largest is 100: 1e-8, more than 5e-9 on a
        // line whose largest is below 1 (divided by 1).
        let a = file(&[(100.0, 1.0 + 1e-6), (0.25 + 5e-9, 0.5)]);
        let w = compare(&a, &b).unwrap().worst.unwrap();
        assert_eq!(w.line, 5);
        assert_eq!((w.a, w.b), (1.0 + 1e-6, 1.0));
        assert!((w.err / 1e-8 - 1.0).abs() < 1e-6, "{}", w.err);
        let a = file(&[(100.0, 1.0), (0.25, 0.5 + 3e-8)]);
        let w = compare(&a, &b).unwrap().worst.unwrap();
        assert_eq!((w.line, w.b), (6, 0.5));
        assert!((w.err / 3e-8 - 1.0).abs() < 1e-6, "{}", w.err);
    }

    #[test]
    fn a_missing_line() {
        let b = file(&[(1.0, 2.0), (3.0, 4.0)]);
        let a = file(&[(1.0, 2.0)]);
        assert_eq!(compare(&a, &b), Err(Mismatch::Lines { a: 5, b: 6 }));
        assert_eq!(compare(&b, &a), Err(Mismatch::Lines { a: 6, b: 5 }));
    }

    #[test]
    fn a_changed_label() {
        let b = file(&[(1.0, 2.0)]);
        let a = b.replace("XM, YM", "XM, ZM");
        assert_eq!(compare(&a, &b), Err(Mismatch::Text { line: 3 }));
        // The count in front of "| # strips" is text too.
        let a = b.replace("  2   |", "  3   |");
        assert_eq!(compare(&a, &b), Err(Mismatch::Text { line: 4 }));
    }

    #[test]
    fn a_moved_number() {
        let b = file(&[(1.0, 2.0)]);
        let a = b.replace(&row(1.0, 2.0), &format!(" {}{}\n", es(1.0), es(2.0)));
        assert_eq!(compare(&a, &b), Err(Mismatch::Layout { line: 5 }));
        let a = b.replace(&row(1.0, 2.0), &format!("{}\n", es(1.0)));
        assert_eq!(compare(&a, &b), Err(Mismatch::Layout { line: 5 }));
    }

    #[test]
    fn non_numbers_compare_as_text() {
        let b = file(&[(1.0, 2.0)]) + "                    NaN\n";
        let a = file(&[(1.0, 2.0)]) + "               Infinity\n";
        assert_eq!(compare(&b, &b).unwrap().numbers, 2);
        assert_eq!(compare(&a, &b), Err(Mismatch::Text { line: 6 }));
    }
}
