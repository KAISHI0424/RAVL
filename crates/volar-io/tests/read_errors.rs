//! T178: `.avl` lines AVL cannot read, against the reference AVL itself.
//!
//! Each file in `tests/data/avl-quirks/read-errors/` is the same small
//! configuration (`r00_base`, which AVL loads) with one line spoilt, as
//! listed in `cases.txt`: a bad value, too few values, or a value of the
//! wrong kind, on every keyword line AVL reads with `READ(LINE,*)` or
//! `GETFLT`. `read-errors.txt` records what AVL did with each, made in that
//! folder with
//!
//! ```text
//! for f in r*.avl; do
//!   printf "LOAD $f\nQUIT\n" | xvfb-run -a reference/build/avl-3.52/bin/avl > log 2>&1
//!   # read-error N: "** Read error on line N"; runtime-error: "Fortran runtime error";
//!   # stop: "Bad control data" (AVL's STOP); loaded: the file was read
//! done
//! ```
//!
//! (with the path to the AVL binary adjusted). AVL stops loading at a read
//! error, and stops the whole program on a runtime error or `STOP`; VOLAR
//! reports an error naming the same line in all three cases.

use std::collections::BTreeMap;

use volar_io::avl::parse_avl;
use volar_testdata::workspace_root;

fn quirks(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join("tests/data/avl-quirks").join(path))
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn every_spoilt_line_is_an_error_where_avl_fails() {
    let cases: Vec<(String, usize, String)> = quirks("read-errors/cases.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let mut p = l.splitn(3, ' ');
            let name = p.next().unwrap().to_string();
            let n = p.next().unwrap().parse().unwrap();
            (name, n, p.next().unwrap_or("").to_string())
        })
        .collect();
    let avl: BTreeMap<String, String> = quirks("read-errors.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let (a, b) = l.split_once(' ').unwrap();
            (a.to_string(), b.to_string())
        })
        .collect();
    assert_eq!(avl.len(), cases.len());

    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for (name, bad, text) in &cases {
        let src = quirks(&format!("read-errors/{name}.avl"));
        if *bad > 0 {
            assert_eq!(src.lines().nth(bad - 1), Some(text.as_str()), "{name}");
        }
        let verdict = &avl[name];
        let result = parse_avl(&src);
        match verdict.split_once(' ') {
            Some(("read-error", n)) => {
                let n: usize = n.parse().unwrap();
                assert_eq!(n, *bad, "{name}: AVL names line {n}");
                let e = result.expect_err(name);
                assert_eq!(e.line, n, "{name}: {e}");
                *kinds.entry("read-error").or_default() += 1;
            }
            None if verdict == "runtime-error" || verdict == "stop" => {
                let e = result.expect_err(name);
                assert_eq!(e.line, *bad, "{name}: {e}");
                *kinds.entry(verdict.as_str()).or_default() += 1;
            }
            None if verdict == "loaded" => {
                assert_eq!(*bad, 0, "{name}");
                let f = result.unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!(f.surfaces.len(), 1);
                assert_eq!(f.bodies.len(), 1);
                *kinds.entry("loaded").or_default() += 1;
            }
            _ => panic!("{name}: unknown verdict {verdict:?}"),
        }
    }
    let want: BTreeMap<&str, usize> = [
        ("loaded", 1),
        ("read-error", 28),
        ("runtime-error", 3),
        ("stop", 1),
    ]
    .into_iter()
    .collect();
    assert_eq!(kinds, want);
}
