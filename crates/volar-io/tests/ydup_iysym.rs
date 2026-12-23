//! T187: `YDUPLICATE 0.0` together with `iYsym`, against the reference AVL.
//!
//! AVL 3.52 reads the `YDUPLICATE` value and, if `iYsym` is not 0 and the
//! value is exactly zero, prints "ERROR: Redundant y-symmetry
//! specifications..." and ends the program (`STOP`), for surfaces and bodies
//! alike. VOLAR refuses such a file with its own error on the value's line, so
//! both refuse the same files. Each file in
//! `tests/data/avl-quirks/ydup-iysym/` (listed in `cases.txt`) was loaded in
//! that folder with
//!
//! ```text
//! printf 'LOAD <name>.avl\nQUIT\n' | xvfb-run -a reference/build/avl-3.52/bin/avl
//! ```
//!
//! and `ydup-iysym.txt` records whether AVL stopped, or loaded the file (with
//! its surface and body counts, images included, and its misplaced and
//! ignored lines).
//!
//! A `YDUPLICATE` line after a body AVL dropped (bad `BFILE`) is just a
//! misplaced line to AVL (`y16`). [`parse_avl_in`], which reads body files as
//! AVL does, matches that (T189); [`parse_avl`], which doesn't read them,
//! still applies the line to the body and refuses the file.

use std::collections::BTreeMap;

use volar_io::avl::{parse_avl, parse_avl_in, read_body_shapes};
use volar_testdata::workspace_root;

#[derive(Debug, Default)]
struct AvlRun {
    stops: bool,
    loads: Option<(usize, usize)>,
    /// Misplaced and ignored lines.
    warned: Vec<usize>,
}

/// Files [`parse_avl`] refuses because it doesn't read body files, with the
/// exact error; [`parse_avl_in`] loads them.
const PARSE_ERROR: &[(&str, &str)] = &[(
    "y16_after_dropped_body",
    "line 21, column 1: YDUPLICATE 0.0 repeats the y-symmetry already set by iYsym; \
     use one or the other",
)];

fn dir() -> std::path::PathBuf {
    workspace_root().join("tests/data/avl-quirks/ydup-iysym")
}

fn avl_runs() -> BTreeMap<String, AvlRun> {
    let text =
        std::fs::read_to_string(workspace_root().join("tests/data/avl-quirks/ydup-iysym.txt"))
            .unwrap()
            .replace("\r\n", "\n");
    let mut runs: BTreeMap<String, AvlRun> = BTreeMap::new();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split(' ').collect();
        let run = runs.entry(f[0].to_string()).or_default();
        match f[1] {
            "stops" => run.stops = true,
            "loads" => run.loads = Some((f[2].parse().unwrap(), f[3].parse().unwrap())),
            "misplaced" | "ignored" => run.warned.push(f[2].parse().unwrap()),
            _ => panic!("bad line: {line}"),
        }
    }
    runs
}

#[test]
fn volar_refuses_what_avl_stops_on() {
    let cases: Vec<String> = std::fs::read_to_string(dir().join("cases.txt"))
        .unwrap()
        .replace("\r\n", "\n")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split_once(':').unwrap().0.to_string())
        .collect();
    let avl = avl_runs();
    assert_eq!(cases.len(), 17);
    assert_eq!(avl.len(), cases.len());

    let (mut stops, mut loads) = (0, 0);
    for name in &cases {
        let run = &avl[name];
        assert!(run.stops != run.loads.is_some(), "{name}");
        let src = std::fs::read_to_string(dir().join(format!("{name}.avl")))
            .unwrap()
            .replace("\r\n", "\n");
        let result = parse_avl_in(&src, &dir());
        match PARSE_ERROR.iter().find(|(n, _)| n == name) {
            Some((_, e)) => {
                assert_eq!(parse_avl(&src).unwrap_err().to_string(), *e, "{name}");
                assert!(run.loads.is_some(), "{name}");
            }
            None => assert_eq!(
                parse_avl(&src).map_err(|e| e.to_string()),
                result.clone().map_err(|e| e.to_string()),
                "{name}"
            ),
        }
        if run.stops {
            stops += 1;
            let e = result.expect_err(name);
            // The value line after the (only) YDUPLICATE keyword.
            let lines: Vec<&str> = src.lines().collect();
            let key: Vec<usize> = (0..lines.len())
                .filter(|&i| lines[i] == "YDUPLICATE")
                .collect();
            assert_eq!(key.len(), 1, "{name}");
            assert_eq!(e.line, key[0] + 2, "{name}: {e}");
            assert_eq!(
                e.message,
                "YDUPLICATE 0.0 repeats the y-symmetry already set by iYsym; use one or the other",
                "{name}"
            );
        } else {
            loads += 1;
            let (n_surf, n_body) = run.loads.unwrap();
            let f = result.unwrap_or_else(|e| panic!("{name}: {e}"));
            let surfaces: usize = f
                .surfaces
                .iter()
                .map(|s| 1 + usize::from(s.y_duplicate.is_some()))
                .sum();
            assert_eq!(surfaces, n_surf, "{name}");
            let bodies: usize = f
                .bodies
                .iter()
                .zip(read_body_shapes(&f, &dir()))
                .filter(|(_, s)| s.is_kept())
                .map(|(b, _)| 1 + usize::from(b.y_duplicate.is_some()))
                .sum();
            assert_eq!(bodies, n_body, "{name}");
            // Body drops (AVL: "Error reading body") apart.
            let (drops, rest): (Vec<_>, Vec<_>) = f
                .warnings
                .iter()
                .partition(|w| w.message.contains("dropped, as AVL 3.52 drops it"));
            let drop_lines: Vec<usize> = drops.iter().map(|w| w.line).collect();
            let expect: &[usize] = if name == "y16_after_dropped_body" {
                &[19]
            } else {
                &[]
            };
            assert_eq!(drop_lines, expect, "{name}");
            let warned: Vec<usize> = rest.iter().map(|w| w.line).collect();
            assert_eq!(warned, run.warned, "{name}: {:?}", f.warnings);
        }
    }
    assert_eq!(stops, 11);
    assert_eq!(loads, 6);
}

/// Any nonzero iYsym with an exact zero is refused; anything else is kept.
#[test]
fn zero_test_is_exact() {
    for iysym in [-1000, -2, -1, 0, 1, 2, 1000] {
        for (y, zero) in [
            ("0", true),
            ("-0.0", true),
            ("0.0E+5", true),
            ("0d0", true),
            ("1e-300", false),
            ("-1e-300", false),
            ("2.5", false),
        ] {
            let src = format!(
                "T\n0\n{iysym} 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n4 1\nYDUPLICATE\n{y}\n\
                 SECTION\n0 0 0 1 0\nSECTION\n0 1 0 1 0\n"
            );
            let r = parse_avl(&src);
            if iysym != 0 && zero {
                assert_eq!(r.unwrap_err().line, 10, "{iysym} {y}");
            } else {
                let f = r.unwrap_or_else(|e| panic!("{iysym} {y}: {e}"));
                assert!(f.surfaces[0].y_duplicate.is_some());
            }
        }
    }
}
