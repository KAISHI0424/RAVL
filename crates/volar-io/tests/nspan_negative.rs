//! T222: a negative section `Nspan` on a surface without a surface-level
//! `Nspanwise`. AVL 3.52 loads such files but builds the strips by writing
//! outside its arrays (`nspan-negative.txt`: strip counts and CL that are not
//! the file's). VOLAR refuses them, deliberately, with an error on the first
//! such section's line. A negative Nspan on the last section (never used),
//! one that AVL rounds to 0 (`INT(x + 0.001)`), or one on a surface with its
//! own Nspanwise (sections' Nspan ignored) is fine, as in AVL. Note that
//! AVL reads -1 as 0, a legitimate empty interval (with T220's shift).

use proptest::prelude::*;
use volar_io::avl::{parse_avl, parse_avl_in};
use volar_io::lexer::LexError;
use volar_testdata::workspace_root;

/// The files VOLAR refuses: the line of the first negative Nspan and the
/// count AVL reads there (`INT(x + 0.001)`: -5 is -4, -2 is -1, and -1 is 0,
/// so the `m1` files are fine; `g08`'s -2 is on its last section, never used).
const REFUSED: &[(&str, usize, i32)] = &[
    ("g02_first_m5", 10, -4),
    ("g04_middle_m5", 12, -4),
    ("g06_last_interval_m5", 14, -4),
];

fn error(line: usize, n: i32) -> LexError {
    LexError {
        line,
        column: 1,
        message: format!(
            "surface 'Wing': section Nspan is negative (AVL reads {n}); AVL 3.52 then writes \
             its strips outside its arrays, so VOLAR refuses it"
        ),
    }
}

#[test]
fn refuses_what_avl_builds_outside_its_arrays() {
    let dir = workspace_root().join("tests/data/avl-quirks/nspan-negative");
    let log = std::fs::read_to_string(dir.with_file_name("nspan-negative.txt")).unwrap();
    let names: Vec<&str> = log
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            // AVL loaded every one of them.
            assert!(l.contains(" loads strips "), "{l}");
            l.split_whitespace().next().unwrap()
        })
        .collect();
    assert_eq!(names.len(), 11);
    let mut refused = 0;
    for name in names {
        let src = std::fs::read_to_string(dir.join(format!("{name}.avl")))
            .unwrap()
            .replace("\r\n", "\n");
        let got = parse_avl_in(&src, &dir);
        match REFUSED.iter().find(|r| r.0 == name) {
            Some(&(_, line, n)) => {
                assert_eq!(got.unwrap_err(), error(line, n), "{name}");
                refused += 1;
            }
            None => {
                got.unwrap_or_else(|e| panic!("{name}: {e:?}"));
            }
        }
    }
    assert_eq!(refused, REFUSED.len());
}

const HEAD: &str = "T\n0\n0 0 0\n1 1 1\n0 0 0\n";

proptest! {
    /// Refused exactly when the surface has no Nspanwise (or 0) and some
    /// section before the last has a negative Nspan; the error names the
    /// first one.
    #[test]
    fn rule(
        level in prop_oneof![Just(None), Just(Some(0)), (1i32..20).prop_map(Some)],
        spans in proptest::collection::vec(-4i32..6, 2..6),
    ) {
        let mut src = format!("{HEAD}SURFACE\nWing\n");
        src += &match level {
            Some(n) => format!("4 1 {n} 1\n"),
            None => "4 1\n".to_string(),
        };
        for (i, n) in spans.iter().enumerate() {
            src += &format!("SECTION\n0 {i} 0 1 0 {n} 1\n");
        }
        let r = parse_avl(&src);
        // AVL's INT(n + 0.001) for a whole number n.
        let avl = |n: i32| if n < 0 { n + 1 } else { n };
        let first = spans[..spans.len() - 1].iter().position(|&n| avl(n) < 0);
        match (level.unwrap_or(0), first) {
            (0, Some(k)) => prop_assert_eq!(r.unwrap_err(), error(10 + 2 * k, avl(spans[k]))),
            _ => prop_assert!(r.is_ok(), "{:?}", r.err()),
        }
    }
}
