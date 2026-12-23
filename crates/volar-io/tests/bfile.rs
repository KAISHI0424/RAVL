//! T186: bodies whose `BFILE` AVL can't use, against the reference AVL itself.
//!
//! Each file in `tests/data/avl-quirks/bfile/` (listed in `cases.txt`) has a
//! wing and one to three bodies, with good, missing, short (1 or 2 points),
//! unreadable or repeated body files. `bfile.txt` records, for each file, the
//! body count AVL printed after loading, the FB (body forces) row of every
//! body it built (index, length, name) and its messages; it was made in that
//! folder by running
//!
//! ```text
//! printf 'LOAD <name>.avl\nOPER\nX\nFB\n\n\nQUIT\n' | xvfb-run -a reference/build/avl-3.52/bin/avl
//! ```
//!
//! on every file. VOLAR's [`read_body_shapes`] must keep exactly the bodies AVL
//! keeps, in order, with the same names, and each kept shape must have AVL's
//! length. Two deliberate differences are asserted case by case:
//!
//! - When a body file can't be opened or read, AVL tests the point count left
//!   over from the previous file and, if it is above 2, builds the body from
//!   that earlier file's points (`b03`, `b09`, `b19`). VOLAR drops the body.
//! - A body with 3 points: AVL's length comes from its `GETCAM` spline
//!   (3.078016 for points spanning x = 0..4). That length, and every other
//!   body length here, is checked against the thread line in `volar-geom`'s
//!   `body_thread_port` test (T201); here only the shape is checked.
//!
//! [`parse_avl`] does not read body files, so it can't know a body will be
//! dropped: it applies a later `YDUPLICATE 0.0` on the symmetry plane to the
//! body and refuses the file (`b15`), where AVL just reports a misplaced
//! line. [`parse_avl_in`] reads each `BFILE` when its line comes, as AVL does
//! (T189): it drops the body at once, so the following lines are misplaced as
//! in AVL, and it loads every file here with exactly AVL's bodies and
//! misplaced lines.

use std::collections::BTreeMap;

use volar_io::avl::{BodyShape, parse_avl, parse_avl_in, read_body_shapes};
use volar_testdata::workspace_root;

/// What AVL printed for one scenario file.
#[derive(Default, Debug)]
struct AvlRun {
    count: Option<usize>,
    /// (length, name) of each body AVL built, in order.
    bodies: Vec<(f64, String)>,
    says: Vec<String>,
}

fn avl_runs() -> BTreeMap<String, AvlRun> {
    let text = std::fs::read_to_string(workspace_root().join("tests/data/avl-quirks/bfile.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut runs: BTreeMap<String, AvlRun> = BTreeMap::new();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let (name, rest) = line.split_once(' ').unwrap();
        let run = runs.entry(name.to_string()).or_default();
        let (kind, rest) = rest.split_once(' ').unwrap();
        match kind {
            "bodies" => {
                assert!(run.count.is_none(), "{line}");
                run.count = Some(rest.parse().unwrap());
            }
            "body" => {
                let mut f = rest.splitn(3, ' ');
                let index: usize = f.next().unwrap().parse().unwrap();
                assert_eq!(index, run.bodies.len() + 1, "{line}");
                let length: f64 = f.next().unwrap().parse().unwrap();
                run.bodies.push((length, f.next().unwrap().to_string()));
            }
            "says" => run.says.push(rest.to_string()),
            _ => panic!("bad line: {line}"),
        }
    }
    runs
}

/// Files [`parse_avl`] refuses because it doesn't read body files, with the
/// exact error; [`parse_avl_in`] loads them.
const PARSE_ERROR: &[(&str, &str)] = &[(
    "b15_bad_then_yduplicate",
    "line 21, column 1: cannot duplicate body 'Pod' on the symmetry plane",
)];

/// Parse a scenario file, or check it fails as [`PARSE_ERROR`] says (then
/// AVL dropped every body of it).
fn load(dir: &std::path::Path, name: &str, run: &AvlRun) -> Option<volar_io::avl::AvlFile> {
    let src = std::fs::read_to_string(dir.join(format!("{name}.avl")))
        .unwrap()
        .replace("\r\n", "\n");
    // AVL refused the file: both parsers must refuse it on the same line.
    if let Some(n) = run
        .says
        .iter()
        .find_map(|s| s.strip_prefix("** Read error on line"))
    {
        let n: usize = n.trim().trim_end_matches("...").trim().parse().unwrap();
        assert!(run.count.is_none(), "{name}");
        assert!(
            run.says
                .iter()
                .any(|s| s == "** Cannot duplicate body on symmetry plane")
        );
        let e = format!("line {n}, column 1: cannot duplicate body 'Pod' on the symmetry plane");
        assert_eq!(parse_avl(&src).unwrap_err().to_string(), e, "{name}");
        let dir = workspace_root().join("tests/data/avl-quirks/bfile");
        assert_eq!(
            parse_avl_in(&src, &dir).unwrap_err().to_string(),
            e,
            "{name}"
        );
        return None;
    }
    match PARSE_ERROR.iter().find(|(n, _)| *n == name) {
        Some((_, e)) => {
            assert_eq!(parse_avl(&src).unwrap_err().to_string(), *e);
            assert_eq!(run.count, Some(0), "{name}");
            None
        }
        None => Some(parse_avl(&src).unwrap_or_else(|e| panic!("{name}: {e}"))),
    }
}

/// AVL kept these bodies with points left over from an earlier file.
const STALE: &[(&str, usize)] = &[
    ("b03_missing_after_afile", 0),
    ("b09_read_error_after_afile", 0),
    ("b19_missing_after_good_body", 1),
];

#[test]
fn bodies_kept_and_dropped_as_avl_does() {
    let dir = workspace_root().join("tests/data/avl-quirks/bfile");
    let cases: Vec<String> = std::fs::read_to_string(dir.join("cases.txt"))
        .unwrap()
        .replace("\r\n", "\n")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split_once(':').unwrap().0.to_string())
        .collect();
    let avl = avl_runs();
    assert_eq!(cases.len(), 28);
    assert_eq!(avl.keys().collect::<Vec<_>>(), {
        let mut c: Vec<&String> = cases.iter().collect();
        c.sort();
        c
    });

    let (mut kept_total, mut dropped_total, mut missing_total, mut lengths_checked) = (0, 0, 0, 0);
    for name in &cases {
        let run = &avl[name];
        let Some(file) = load(&dir, name, run) else {
            continue;
        };
        let count = run.count.unwrap_or_else(|| panic!("{name}: no body count"));
        assert_eq!(count, run.bodies.len(), "{name}");
        let shapes = read_body_shapes(&file, &dir);
        assert_eq!(shapes.len(), file.bodies.len(), "{name}");

        // AVL's bodies, without the ones it built from stale points.
        let mut expected = run.bodies.clone();
        if let Some(&(_, i)) = STALE.iter().find(|(n, _)| n == name) {
            let (_, stale_name) = expected.remove(i);
            // AVL could not read the file, yet built the body.
            assert!(
                run.says.iter().any(|s| s.starts_with("File OPEN error:")
                    || s.starts_with("File READ error:")),
                "{name}"
            );
            assert!(
                !run.says.iter().any(|s| s.contains("Error reading body")),
                "{name}"
            );
            let body = file.bodies.iter().find(|b| b.name == stale_name).unwrap();
            let j = file
                .bodies
                .iter()
                .position(|b| b.name == stale_name)
                .unwrap();
            let BodyShape::Dropped(w) = &shapes[j] else {
                panic!("{name}: {:?}", shapes[j])
            };
            assert_eq!(w.line, body.file().unwrap().line, "{name}");
        }

        // VOLAR's kept bodies, with AVL's image bodies after mirrored ones.
        let mut volar: Vec<(Option<f64>, String)> = Vec::new();
        for (body, shape) in file.bodies.iter().zip(&shapes) {
            let length = match shape {
                BodyShape::Shape(c) => {
                    let xs = c.points.iter().map(|p| p[0]);
                    let max = xs.clone().fold(f64::NEG_INFINITY, f64::max);
                    let min = xs.fold(f64::INFINITY, f64::min);
                    // Lengths from 3 points wait for GETCAM (T035).
                    (c.points.len() > 3).then_some(max - min)
                }
                BodyShape::Missing => {
                    missing_total += 1;
                    Some(0.0)
                }
                BodyShape::Dropped(w) => {
                    dropped_total += 1;
                    // The warning names a BFILE line of this body.
                    assert!(body.files.iter().any(|f| f.line == w.line), "{name}: {w}");
                    assert!(
                        w.message
                            .starts_with(&format!("body \"{}\" dropped", body.name))
                    );
                    continue;
                }
            };
            kept_total += 1;
            volar.push((length, body.name.clone()));
            if body.y_duplicate.is_some() {
                volar.push((length, format!("{} (YDUP)", body.name)));
            }
        }
        assert_eq!(
            volar.len(),
            expected.len(),
            "{name}: {volar:?} vs AVL {expected:?}"
        );
        for ((len, n), (avl_len, avl_n)) in volar.iter().zip(&expected) {
            assert_eq!(n, avl_n, "{name}");
            if let Some(len) = len {
                // AVL prints 6 decimals.
                assert!(
                    (len - avl_len).abs() <= 5e-7 + 1e-12,
                    "{name}: {len} vs {avl_len}"
                );
                lengths_checked += 1;
            }
        }
    }
    assert_eq!(kept_total, 17);
    assert_eq!(dropped_total, 16);
    assert_eq!(missing_total, 3);
    assert_eq!(lengths_checked, 18);
}

/// Every body AVL dropped is one VOLAR drops, and AVL said why.
#[test]
fn avl_messages_name_the_dropped_files() {
    let dir = workspace_root().join("tests/data/avl-quirks/bfile");
    let mut n = 0;
    for (name, run) in avl_runs() {
        let Some(file) = load(&dir, &name, &run) else {
            continue;
        };
        let shapes = read_body_shapes(&file, &dir);
        for s in run
            .says
            .iter()
            .filter_map(|s| s.strip_prefix("** Error reading body from "))
        {
            n += 1;
            assert!(
                file.bodies
                    .iter()
                    .zip(&shapes)
                    .any(|(b, sh)| { !sh.is_kept() && b.files.iter().any(|f| f.path == s) }),
                "{name}: {s}"
            );
        }
    }
    assert_eq!(n, 13);
}

/// T189: `parse_avl_in` reads each `BFILE` when its line comes and drops the
/// body at once, as AVL does.
#[test]
fn parse_avl_in_drops_bodies_as_avl_does() {
    let dir = workspace_root().join("tests/data/avl-quirks/bfile");
    let (mut files, mut misplaced, mut dropped) = (0, 0, 0);
    for (name, run) in avl_runs() {
        let src = std::fs::read_to_string(dir.join(format!("{name}.avl")))
            .unwrap()
            .replace("\r\n", "\n");
        if load(&dir, &name, &run).is_none() && !PARSE_ERROR.iter().any(|(n, _)| *n == name) {
            continue; // AVL refused it, and so does VOLAR (checked in `load`).
        }
        files += 1;
        let file = parse_avl_in(&src, &dir).unwrap_or_else(|e| panic!("{name}: {e}"));

        // The bodies, with AVL's image bodies, against AVL's list.
        let mut volar: Vec<String> = Vec::new();
        for b in &file.bodies {
            volar.push(b.name.clone());
            if b.y_duplicate.is_some() {
                volar.push(format!("{} (YDUP)", b.name));
            }
        }
        let mut avl: Vec<String> = run.bodies.iter().map(|(_, n)| n.clone()).collect();
        if let Some(&(_, i)) = STALE.iter().find(|(n, _)| *n == name) {
            avl.remove(i);
        }
        assert_eq!(volar, avl, "{name}");

        // The same as parsing without the files and then reading them,
        // where that loads.
        let shapes = read_body_shapes(&file, &dir);
        assert!(shapes.iter().all(BodyShape::is_kept), "{name}");
        if let Ok(plain) = parse_avl(&src) {
            let kept: Vec<&str> = plain
                .bodies
                .iter()
                .zip(read_body_shapes(&plain, &dir))
                .filter(|(_, s)| s.is_kept())
                .map(|(b, _)| b.name.as_str())
                .collect();
            let names: Vec<&str> = file.bodies.iter().map(|b| b.name.as_str()).collect();
            assert_eq!(names, kept, "{name}");
        } else {
            assert!(PARSE_ERROR.iter().any(|(n, _)| *n == name), "{name}");
        }

        // Misplaced lines: exactly AVL's.
        let avl_misplaced: Vec<usize> = run
            .says
            .iter()
            .filter_map(|s| s.strip_prefix("** Misplaced line"))
            .map(|s| s.trim().trim_end_matches("...").trim().parse().unwrap())
            .collect();
        let volar_misplaced: Vec<usize> = file
            .warnings
            .iter()
            .filter(|w| w.message.starts_with("misplaced line"))
            .map(|w| w.line)
            .collect();
        assert_eq!(
            volar_misplaced, avl_misplaced,
            "{name}: {:?}",
            file.warnings
        );
        misplaced += avl_misplaced.len();

        // One drop warning per body AVL says it couldn't read.
        let drops = file
            .warnings
            .iter()
            .filter(|w| w.message.contains("dropped, as AVL 3.52 drops it"))
            .count();
        let avl_drops = run
            .says
            .iter()
            .filter(|s| s.starts_with("** Error reading body"))
            .count();
        let stale = usize::from(STALE.iter().any(|(n, _)| *n == name));
        assert_eq!(drops, avl_drops + stale, "{name}");
        dropped += drops;
    }
    assert_eq!(files, 27);
    assert_eq!(misplaced, 2);
    assert_eq!(dropped, 17);
}
