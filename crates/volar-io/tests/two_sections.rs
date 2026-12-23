//! T218: a surface with fewer than 2 sections. AVL 3.52's MAKESURF prints
//! "*** Need at least 2 sections per surface." when it builds the surface
//! (the next `SURFACE`, `BODY`, `EOF` or the end of the file) and stops;
//! VOLAR refuses the file with an error on the surface's `Nchordwise` line.
//!
//! Each file in `tests/data/avl-quirks/two-sections/` was loaded in that
//! folder with `printf 'LOAD <name>.avl\nQUIT\n' | reference/build/avl-3.52/bin/avl`;
//! `two-sections.txt` records whether AVL stopped (with its message) or
//! loaded it.

use proptest::prelude::*;
use volar_io::avl::{parse_avl, parse_avl_in};
use volar_io::lexer::LexError;
use volar_testdata::workspace_root;

fn error(line: usize, name: &str, n: usize, msg: &str) -> LexError {
    LexError {
        line,
        column: 1,
        message: format!(
            "surface '{name}' has {n} section{}, AVL needs at least 2; AVL 3.52 prints \
             \"{msg}\" and stops",
            if n == 1 { "" } else { "s" }
        ),
    }
}

#[test]
fn refuses_exactly_what_avl_stops_on() {
    let dir = workspace_root().join("tests/data/avl-quirks/two-sections");
    let log = std::fs::read_to_string(dir.with_file_name("two-sections.txt")).unwrap();
    let (mut stops, mut loads) = (0, 0);
    for line in log.lines().filter(|l| !l.starts_with('#')) {
        let line = line.trim_end_matches('\r');
        let (name, rest) = line.split_once(' ').unwrap();
        let src = std::fs::read_to_string(dir.join(format!("{name}.avl")))
            .unwrap()
            .replace("\r\n", "\n");
        let got = parse_avl_in(&src, &dir);
        if let Some(msg) = rest.strip_prefix("stops ") {
            assert_eq!(msg, "*** Need at least 2 sections per surface.");
            // The first surface with fewer than 2 sections, counted up to
            // the next SURFACE, BODY or EOF line.
            let lines: Vec<&str> = src.lines().collect();
            let (at, n) = lines
                .iter()
                .enumerate()
                .filter(|(_, l)| l.starts_with("SURFACE"))
                .map(|(i, _)| {
                    let n = lines[i + 1..]
                        .iter()
                        .take_while(|l| {
                            !["SURFACE", "BODY", "EOF"].iter().any(|k| l.starts_with(k))
                        })
                        .filter(|l| l.starts_with("SECTION"))
                        .count();
                    (i, n)
                })
                .find(|&(_, n)| n < 2)
                .unwrap();
            assert_eq!(
                got.expect_err(name),
                error(at + 3, lines[at + 1], n, msg),
                "{name}"
            );
            stops += 1;
        } else {
            let n: usize = rest.strip_prefix("loads ").unwrap().parse().unwrap();
            let f = got.unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!(f.surfaces.len(), n, "{name}");
            loads += 1;
        }
    }
    assert_eq!((stops, loads), (8, 1));
}

const HEAD: &str = "T\n0\n0 0 0\n1 1 1\n0 0 0\n";
const MSG: &str = "*** Need at least 2 sections per surface.";

#[test]
fn checked_when_the_surface_closes() {
    let one = "SURFACE\nW\n4 1\nSECTION\n0 0 0 1 0\n";
    for tail in [
        "",
        "EOF\n",
        "BODY\nB\n4 1\n",
        "SURFACE\nX\n4 1\nSECTION\n0 0 0 1 0\n",
    ] {
        let e = parse_avl(&format!("{HEAD}{one}{tail}")).unwrap_err();
        assert_eq!(e, error(8, "W", 1, MSG), "{tail:?}");
    }
    // Before a bad line after it, and before the section-sum check (T217).
    let e = parse_avl(&format!("{HEAD}{one}BODY\nB\nabc def\n")).unwrap_err();
    assert_eq!(e, error(8, "W", 1, MSG));
    let e = parse_avl(&format!(
        "{HEAD}SURFACE\nW\n4 1\nSECTION\n0 0 0 1 0 900 1\n"
    ))
    .unwrap_err();
    assert_eq!(e, error(8, "W", 1, MSG));
    // Nothing after EOF is read.
    assert!(parse_avl(&format!("{HEAD}EOF\n{one}")).is_ok());
    // A misplaced SECTION (in a body) doesn't count.
    let e = parse_avl(&format!(
        "{HEAD}SURFACE\nW\n4 1\nSECTION\n0 0 0 1 0\nBODY\nB\n4 1\nSECTION\n0 1 0 1 0\n"
    ))
    .unwrap_err();
    assert_eq!(e, error(8, "W", 1, MSG));
}

proptest! {
    /// With k sections the file loads exactly when k >= 2.
    #[test]
    fn needs_two(k in 0usize..5, ydup in any::<bool>(), then_body in any::<bool>()) {
        let mut src = format!("{HEAD}SURFACE\nW\n4 1 2 1\n");
        if ydup {
            src += "YDUPLICATE\n1.0\n";
        }
        for i in 0..k {
            src += &format!("SECTION\n0 {i} 0 1 0\n");
        }
        if then_body {
            src += "BODY\nB\n4 1\n";
        }
        let r = parse_avl(&src);
        if k >= 2 {
            prop_assert!(r.is_ok(), "{:?}", r.err());
        } else {
            prop_assert_eq!(r.unwrap_err(), error(8, "W", k, MSG));
        }
    }
}
