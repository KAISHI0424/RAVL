//! T188: `CDCL` polars ordered exactly as AVL orders them, against the
//! reference AVL itself.
//!
//! AVL 3.52 sorts a polar's three (CL, CD) points into CLneg, CL@CDmin and
//! CLpos with its LMIN/LMAX search (first smallest and first largest CL,
//! strict comparisons; the middle one is `LMID = 6 - (LMIN + LMAX)`) and
//! prints them with `F8.3` and `F10.5`. Before a section polar it warns
//! "previous section defined with no polar" when the section before has
//! CDmin <= 0 (its own polar, else the surface's, else none). The files in
//! `tests/data/avl-quirks/cdcl/` (listed in `cases.txt`) cover all orders,
//! ties, `-0.0`, exponents, wide values, comments and the warning; `cdcl.txt`
//! holds AVL's messages, made in that folder with
//!
//! ```text
//! printf 'LOAD <name>.avl\nQUIT\n' | xvfb-run -a reference/build/avl-3.52/bin/avl
//! ```
//!
//! VOLAR's parsed polars, printed the same way, must give AVL's text line for
//! line. One deliberate difference: when no CL is above or below the first
//! one (all equal, or NaN), AVL's search fails, `LMID` is 4 and AVL reads
//! past its arrays for the middle point, so that line (and whether the next
//! section warns) depends on leftover memory. AVL's CLneg and CLpos are then
//! both the first point, which is checked; VOLAR keeps the points as written
//! and warns instead.

use volar_io::avl::{CdCl, parse_avl};
use volar_testdata::workspace_root;

/// Fortran `Fw.d` for the values here: fixed notation, `w` asterisks if it
/// doesn't fit.
fn f(v: f64, w: usize, d: usize) -> String {
    let s = format!("{v:w$.d$}");
    if s.len() > w { "*".repeat(w) } else { s }
}

#[derive(Debug, PartialEq, Clone)]
enum Line {
    /// A line VOLAR must reproduce exactly.
    Exact(String),
    /// AVL's middle line of an unordered polar (leftover memory).
    Garbage,
    /// A "no polar" warning AVL may or may not print after an unordered polar.
    MaybeWarning,
}

fn polar_lines(kind: &str, c: &CdCl) -> Vec<Line> {
    let o = c.ordered();
    let mut v = vec![Line::Exact(format!("    Reading CD(CL) data for {kind}"))];
    let row = |label: &str, cd: &str, p: [f64; 2]| {
        Line::Exact(format!(
            "     {label} = {}  {cd} = {}",
            f(p[0], 8, 3),
            f(p[1], 10, 5)
        ))
    };
    if c.is_unordered() {
        // AVL: CLneg and CLpos are both the first point.
        v.push(row("CLneg   ", "CD@CLneg", c.points[0]));
        v.push(Line::Garbage);
        v.push(row("CLpos   ", "CD@CLpos", c.points[0]));
    } else {
        v.push(row("CLneg   ", "CD@CLneg", o[0]));
        v.push(row("CL@CDmin", "CDmin   ", o[1]));
        v.push(row("CLpos   ", "CD@CLpos", o[2]));
    }
    v
}

#[test]
fn polars_print_as_avl_prints_them() {
    let root = workspace_root().join("tests/data/avl-quirks");
    let log = std::fs::read_to_string(root.join("cdcl.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let cases: Vec<String> = std::fs::read_to_string(root.join("cdcl/cases.txt"))
        .unwrap()
        .replace("\r\n", "\n")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split_once(':').unwrap().0.to_string())
        .collect();
    assert_eq!(cases.len(), 8);

    let (mut polars, mut warnings, mut unordered, mut lines_checked) = (0, 0, 0, 0);
    for name in &cases {
        let avl: Vec<&str> = log
            .lines()
            .filter_map(|l| l.strip_prefix(&format!("{name} ")))
            .collect();
        let src = std::fs::read_to_string(root.join(format!("cdcl/{name}.avl")))
            .unwrap()
            .replace("\r\n", "\n");
        let file = parse_avl(&src).unwrap_or_else(|e| panic!("{name}: {e}"));

        // Line numbers of the CDCL keywords, in file order (all placed).
        let cdcl_lines: Vec<usize> = src
            .lines()
            .enumerate()
            .filter(|(_, l)| *l == "CDCL")
            .map(|(i, _)| i + 1)
            .collect();
        let warned = |line: usize, start: &str| {
            file.warnings
                .iter()
                .filter(|w| w.line == line && w.message.starts_with(start))
                .count()
        };

        let mut want: Vec<Line> = Vec::new();
        let mut k = 0;
        let mut after_unordered = false;
        for s in &file.surfaces {
            if let Some(c) = &s.cdcl {
                assert_eq!(warned(cdcl_lines[k], "previous section"), 0, "{name}");
                want.push(Line::Exact(
                    " ** Polar data for surface (all sections)".into(),
                ));
                want.extend(polar_lines("surface", c));
                after_unordered = c.is_unordered();
                k += 1;
            }
            for sec in &s.sections {
                let Some(c) = &sec.cdcl else {
                    continue;
                };
                let n = warned(cdcl_lines[k], "previous section");
                assert!(n <= 1, "{name}");
                if after_unordered {
                    // VOLAR's middle CD is the second point as written.
                    assert_eq!(n, 0, "{name}");
                    want.push(Line::MaybeWarning);
                } else if n == 1 {
                    want.push(Line::Exact(
                        " * AINPUT: previous section defined with no polar".into(),
                    ));
                    warnings += 1;
                }
                want.extend(polar_lines("section", c));
                after_unordered = c.is_unordered();
                assert_eq!(
                    warned(cdcl_lines[k], "the polar's CL values can't be ordered"),
                    usize::from(c.is_unordered()),
                    "{name}"
                );
                unordered += usize::from(c.is_unordered());
                k += 1;
            }
            after_unordered = false;
        }
        assert_eq!(k, cdcl_lines.len(), "{name}");
        polars += k;

        // Match AVL's lines against the expected ones.
        let mut i = 0;
        for w in &want {
            match w {
                Line::Exact(text) => {
                    assert_eq!(
                        avl.get(i).copied(),
                        Some(text.as_str()),
                        "{name}, AVL line {i}"
                    );
                    lines_checked += 1;
                    i += 1;
                }
                Line::Garbage => {
                    assert!(avl[i].starts_with("     CL@CDmin = "), "{name}");
                    i += 1;
                }
                Line::MaybeWarning => {
                    if avl[i] == " * AINPUT: previous section defined with no polar" {
                        i += 1;
                    }
                }
            }
        }
        assert_eq!(i, avl.len(), "{name}: AVL has more lines");
    }
    assert_eq!(polars, 50);
    assert_eq!(warnings, 5);
    assert_eq!(unordered, 2);
    assert!(lines_checked >= 200, "{lines_checked}");
}

mod props {
    use super::*;
    use proptest::prelude::*;

    /// CL values from a small set, so ties are common.
    fn cl() -> impl Strategy<Value = f64> {
        prop_oneof![
            Just(-0.5),
            Just(0.0),
            Just(-0.0),
            Just(0.5),
            Just(1.0),
            -2.0..2.0f64
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(5000))]

        /// The ordered points are the written ones, sorted by CL; among
        /// equal CLs the order follows AVL's rule (first smallest goes first,
        /// first largest goes last).
        #[test]
        fn ordered_is_avl_sort(cls in [cl(), cl(), cl()], cds in [0.0..1.0f64, 0.0..1.0f64, 0.0..1.0f64]) {
            let points = [[cls[0], cds[0]], [cls[1], cds[1]], [cls[2], cds[2]]];
            let c = CdCl { points };
            let o = c.ordered();
            let all_equal = cls[0] == cls[1] && cls[1] == cls[2];
            prop_assert_eq!(c.is_unordered(), all_equal);
            if all_equal {
                prop_assert_eq!(o, points);
            } else {
                prop_assert!(o[0][0] <= o[1][0] && o[1][0] <= o[2][0]);
                let mut idx: Vec<usize> = o.iter().map(|p| points.iter().position(|q| q == p).unwrap()).collect();
                // AVL: LMIN is the first index with the smallest CL, LMAX the
                // first with the largest.
                let min = cls.iter().copied().fold(f64::INFINITY, f64::min);
                let max = cls.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                prop_assert_eq!(idx[0], cls.iter().position(|&x| x == min).unwrap());
                prop_assert_eq!(idx[2], cls.iter().position(|&x| x == max).unwrap());
                idx.sort_unstable();
                prop_assert_eq!(idx, vec![0, 1, 2]);
            }
        }
    }
}
