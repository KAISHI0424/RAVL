//! T217: a surface with no surface-level `Nspanwise` (none, or 0) whose
//! sections' `Nspan` (all but the last section's) add up to more than 500.
//! AVL 3.52 prints "*** MAKESURF: Array overflow. Increase KSMAX to N" when
//! it builds the surface, and stops; VOLAR refuses the file with an error on
//! the surface's `Nchordwise` line that quotes AVL's message.
//!
//! Each file in `tests/data/avl-quirks/nspan-sum/` was loaded in that folder
//! with `printf 'LOAD <name>.avl\nQUIT\n' | reference/build/avl-3.52/bin/avl`,
//! and `nspan-sum.txt` records whether AVL stopped (with its message) or
//! loaded it.

use proptest::prelude::*;
use volar_io::avl::{parse_avl, parse_avl_in};
use volar_io::lexer::LexError;
use volar_testdata::workspace_root;

#[test]
fn refuses_exactly_what_avl_stops_on() {
    let dir = workspace_root().join("tests/data/avl-quirks/nspan-sum");
    let log = std::fs::read_to_string(dir.with_file_name("nspan-sum.txt")).unwrap();
    let (mut stops, mut loads) = (0, 0);
    for line in log.lines().filter(|l| !l.starts_with('#')) {
        let line = line.trim_end_matches('\r');
        let (name, rest) = line.split_once(' ').unwrap();
        let src = std::fs::read_to_string(dir.join(format!("{name}.avl")))
            .unwrap()
            .replace("\r\n", "\n");
        let got = parse_avl_in(&src, &dir);
        if let Some(msg) = rest.strip_prefix("stops ") {
            let e = got.expect_err(name);
            let total: i64 = msg.rsplit(' ').next().unwrap().parse().unwrap();
            // The surface AVL stopped on: the last SURFACE before its error.
            let lines: Vec<&str> = src.lines().collect();
            let surface = lines
                .iter()
                .enumerate()
                .filter(|(_, l)| l.starts_with("SURFACE"))
                .map(|(i, _)| i)
                .find(|&i| {
                    let end = lines[i + 1..]
                        .iter()
                        .position(|l| l.starts_with("SURFACE") || l.starts_with("BODY"))
                        .map_or(lines.len(), |k| i + 1 + k);
                    let sum: i64 = lines[i..end]
                        .windows(2)
                        .filter(|w| w[0] == "SECTION")
                        .map(|w| {
                            let f: Vec<&str> = w[1].split_whitespace().collect();
                            f.get(5).map_or(0, |v| v.parse::<i64>().unwrap())
                        })
                        .collect::<Vec<_>>()
                        .split_last()
                        .map_or(0, |(_, rest)| rest.iter().sum());
                    sum == total
                })
                .unwrap();
            assert_eq!(
                e,
                LexError {
                    line: surface + 3,
                    column: 1,
                    message: format!(
                        "surface '{}': its sections' Nspanwise add up to {total}, over AVL's \
                         limit of 500; AVL 3.52 prints \"{msg}\" and stops",
                        lines[surface + 1]
                    ),
                },
                "{name}"
            );
            stops += 1;
        } else {
            let n: usize = rest.strip_prefix("loads ").unwrap().parse().unwrap();
            let f = got.unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let s: usize = f
                .surfaces
                .iter()
                .map(|s| 1 + usize::from(s.y_duplicate.is_some()))
                .sum();
            assert_eq!(s, n, "{name}");
            loads += 1;
        }
    }
    assert_eq!((stops, loads), (7, 3));
}

const HEAD: &str = "T\n0\n0 0 0\n1 1 1\n0 0 0\n";

fn surface(p: &str, spans: &[Option<i32>]) -> String {
    let mut s = format!("SURFACE\nW\n{p}\n");
    for (i, n) in spans.iter().enumerate() {
        match n {
            Some(n) => s += &format!("SECTION\n0 {i} 0 1 0 {n} 1.0\n"),
            None => s += &format!("SECTION\n0 {i} 0 1 0\n"),
        }
    }
    s
}

#[test]
fn closed_by_surface_body_eof_or_end() {
    let bad = surface("4 1", &[Some(300), Some(300), None]);
    for tail in ["", "EOF\n", "BODY\nB\n4 1\n", "SURFACE\nX\n4 1\n"] {
        let e = parse_avl(&format!("{HEAD}{bad}{tail}")).unwrap_err();
        assert_eq!((e.line, e.column), (8, 1), "{tail:?}");
    }
    // The error comes before anything wrong after the surface.
    let e = parse_avl(&format!("{HEAD}{bad}BODY\nB\nabc def\n")).unwrap_err();
    assert_eq!(e.line, 8);
    // A surface after the end-of-file line is never read.
    assert!(parse_avl(&format!("{HEAD}EOF\n{bad}")).is_ok());
}

proptest! {
    /// Refused exactly when the surface-level Nspanwise is absent or 0 and
    /// the sections' Nspan, the last one left out, add to more than 500.
    #[test]
    fn sum_rule(
        level in prop_oneof![Just(None), Just(Some(0)), (1i32..600).prop_map(Some)],
        spans in proptest::collection::vec(prop::option::of(0i32..400), 2..6),
    ) {
        let p = match level {
            Some(n) => format!("4 1 {n} 1"),
            None => "4 1".to_string(),
        };
        let total: i64 = spans
            .iter()
            .take(spans.len().saturating_sub(1))
            .map(|n| i64::from(n.unwrap_or(0)))
            .sum();
        let r = parse_avl(&format!("{HEAD}{}", surface(&p, &spans)));
        let refused = level.unwrap_or(0) == 0 && total > 500;
        prop_assert_eq!(r.is_err(), refused, "{:?}", r.err());
        if let Err(e) = r {
            prop_assert_eq!(e.line, 8);
            let needle = format!("add up to {total},");
            prop_assert!(e.message.contains(&needle));
        }
    }
}
