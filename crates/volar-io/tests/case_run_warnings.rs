//! T649: the case loader gives the `.run` file's warnings (T621) as
//! `volar check` prints a file's warnings: `<run file>:<line>: warning:
//! <message>`.
//!
//! - A case whose `.run` file is the `runget` probe's scenario
//!   `w01_silent` (every kind of warning): exact text, in line order.
//! - A `.run` file that ends at a read error: the warnings before it.
//! - No `.run` file: none. Every sample with a `.run` file: none.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use volar_io::case::{RunFile, load};
use volar_testdata::{AVL_VERSION, workspace_root};

const AVL: &str = "Warnings T649\n0.0\n0 0 0.0\n1.0 1.0 1.0\n0.0 0.0 0.0\n\
SURFACE\nWing\n4 1.0 8 1.0\n\
SECTION\n0 0 0 1 0\nCONTROL\nflap 1.0 0.7 0 1 0 1\n\
SECTION\n0 2 0 1 0\nCONTROL\nflap 1.0 0.7 0 1 0 1\n";

fn temp_dir() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!(
        "volar-t649-{}-{}",
        volar_testdata::test_id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The lines of the `runget` probe's scenario `name`.
fn scenario(name: &str) -> Vec<String> {
    let text = std::fs::read_to_string(workspace_root().join("tools/probes/data/runget_files.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut out = None;
    for line in text.lines() {
        if let Some(head) = line.strip_prefix("=== ") {
            if out.is_some() {
                break;
            }
            if head.split(" | ").next().unwrap().trim() == name {
                out = Some(Vec::new());
            }
        } else if let Some(v) = out.as_mut() {
            v.push(line.trim_end_matches(' ').to_string());
        }
    }
    out.unwrap()
}

/// Write `x.avl` and (if given) `x.run` in a new folder; load the case.
fn case_with(run: Option<&[String]>) -> (PathBuf, volar_io::case::Case) {
    let d = temp_dir();
    std::fs::write(d.join("x.avl"), AVL).unwrap();
    if let Some(lines) = run {
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(d.join("x.run"), text).unwrap();
    }
    let case = load(&d.join("x.avl")).unwrap();
    (d, case)
}

#[test]
fn every_kind_of_warning() {
    let (d, case) = case_with(Some(&scenario("w01_silent")));
    let run = d.join("x.run").display().to_string();
    let w = |line: usize, m: &str| format!("{run}:{line}: warning: {m}");
    let before = "value line before the first run case header is ignored";
    let past = "text past column 80 is ignored (AVL reads 80 columns)";
    let out = |i: i64| {
        format!(
            "run case index {i} is outside 1..25; the lines up to the next run case are ignored"
        )
    };
    let after = |i: i64| format!("value line in run case {i} (outside 1..25) is ignored");
    assert_eq!(
        case.run_warnings(),
        [
            w(1, before),
            w(2, before),
            w(4, past),
            w(6, past),
            w(7, past),
            w(8, "Ignoring unrecognized parameter: bogus"),
            w(9, "Ignoring unrecognized constraint: bogus"),
            w(10, "Ignoring unrecognized variable: nothing"),
            w(11, &out(26)),
            w(12, &after(26)),
            w(13, &after(26)),
            w(17, &out(0)),
            w(18, &after(0)),
            w(19, &out(99)),
            w(20, &after(99)),
        ]
    );
    // The same as the report's own warnings, line for line.
    let report = case.run.report().unwrap();
    assert_eq!(report.warnings.len(), 15);
    for (s, r) in case.run_warnings().iter().zip(&report.warnings) {
        assert!(s.ends_with(&r.message()));
        assert_eq!(r.text(), format!("line {}: {}", r.line, r.message()));
    }
    assert!(matches!(case.run, RunFile::Read { .. }));
}

#[test]
fn warnings_before_a_read_error() {
    let lines: Vec<String> = [
        " Run case  1:  a",
        " bogus = 1",
        " Mach = bad",
        " other = 2",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let (d, case) = case_with(Some(&lines));
    assert!(matches!(case.run, RunFile::ReadError { .. }));
    assert_eq!(
        case.run_warnings(),
        [format!(
            "{}:2: warning: Ignoring unrecognized parameter: bogus",
            d.join("x.run").display()
        )]
    );
}

#[test]
fn no_run_file() {
    let (_, case) = case_with(None);
    assert!(case.run.report().is_none());
    assert!(case.run_warnings().is_empty());
}

#[test]
fn samples_have_none() {
    let runs = workspace_root().join(format!("reference/avl-{AVL_VERSION}/runs"));
    let mut names: Vec<PathBuf> = std::fs::read_dir(&runs)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "avl"))
        .collect();
    names.sort();
    let mut with_run = 0;
    for p in &names {
        let case = load(Path::new(p)).unwrap();
        if case.run.report().is_some() {
            with_run += 1;
        }
        assert_eq!(case.run_warnings(), Vec::<String>::new(), "{}", p.display());
    }
    assert_eq!((names.len(), with_run), (55, 16));
}
