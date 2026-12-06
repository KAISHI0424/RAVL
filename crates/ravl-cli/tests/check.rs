//! T190: `ravl check <file.avl>`, run as a user runs it.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use ravl_io::avl::{AvlFile, parse_avl_in};
use ravl_testdata::{outputs_dir, sample_cases, sample_path, workspace_root};

/// Run `ravl check <name>` in `dir`.
fn check(dir: &Path, name: &str) -> std::process::Output {
    Command::cargo_bin("ravl")
        .unwrap()
        .current_dir(dir)
        .args(["check", name])
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

/// The surface and body counts AVL prints, images included.
fn counts(f: &AvlFile) -> (usize, usize) {
    let s = f
        .surfaces
        .iter()
        .map(|s| 1 + usize::from(s.y_duplicate.is_some()))
        .sum();
    let b = f
        .bodies
        .iter()
        .map(|b| 1 + usize::from(b.y_duplicate.is_some()))
        .sum();
    (s, b)
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// What `ravl check` must print for a file that loads.
fn expected_report(name: &str, f: &AvlFile) -> String {
    let mut out: String = f
        .warnings
        .iter()
        .map(|w| format!("{name}:{}: warning: {}\n", w.line, w.message))
        .collect();
    let (s, b) = counts(f);
    out += &format!(
        "{name}: loaded, {} and {} (images included), {}\n",
        plural(s, "surface", "surfaces"),
        plural(b, "body", "bodies"),
        plural(f.warnings.len(), "warning", "warnings"),
    );
    out
}

fn avl_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            avl_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "avl") {
            out.push(p);
        }
    }
}

/// Every scenario file checked against AVL in `tests/data/avl-quirks/`:
/// output and exit code exactly as the library's result says.
#[test]
fn every_scenario_file() {
    let mut files = Vec::new();
    avl_files(&workspace_root().join("tests/data/avl-quirks"), &mut files);
    files.sort();
    let (mut loaded, mut refused) = (0, 0);
    for path in &files {
        let dir = path.parent().unwrap();
        let name = path.file_name().unwrap().to_str().unwrap();
        let src = String::from_utf8_lossy(&std::fs::read(path).unwrap()).into_owned();
        let out = check(dir, name);
        match parse_avl_in(&src, dir) {
            Ok(f) => {
                assert_eq!(out.status.code(), Some(0), "{name}");
                assert_eq!(text(&out.stdout), expected_report(name, &f), "{name}");
                assert_eq!(text(&out.stderr), "", "{name}");
                loaded += 1;
            }
            Err(e) => {
                assert_eq!(out.status.code(), Some(1), "{name}");
                assert_eq!(text(&out.stdout), "", "{name}");
                assert_eq!(
                    text(&out.stderr),
                    format!("{name}:{}:{}: error: {}\n", e.line, e.column, e.message),
                    "{name}"
                );
                refused += 1;
            }
        }
    }
    // All scenario files so far (T175, T177-T179, T186-T189, T194, T197).
    assert_eq!(files.len(), 164);
    assert_eq!((loaded, refused), (89, 75));
}

/// The first number on the AVL log line that ends with `label`, if AVL
/// printed it once.
fn avl_count(log: &str, label: &str) -> Option<usize> {
    let counts: Vec<usize> = log
        .lines()
        .filter_map(|l| l.trim().strip_suffix(label))
        .filter_map(|n| n.trim().parse().ok())
        .collect();
    match counts.as_slice() {
        [n] => Some(*n),
        _ => None,
    }
}

/// Every sample loads, and the counts equal AVL's own summary lines.
#[test]
fn every_sample_loads_with_avls_counts() {
    let runs = sample_path("");
    let mut compared = 0;
    for case in sample_cases() {
        let name = format!("{case}.avl");
        let out = check(&runs, &name);
        assert_eq!(out.status.code(), Some(0), "{name}: {}", text(&out.stderr));
        let stdout = text(&out.stdout);
        let last = stdout.lines().last().unwrap();
        assert!(last.starts_with(&format!("{name}: loaded, ")), "{last}");
        let Ok(log) = std::fs::read_to_string(outputs_dir().join(&case).join("avl.log")) else {
            continue;
        };
        let (s, b) = (avl_count(&log, "Solid surfaces"), avl_count(&log, "Bodies"));
        let (s, b) = (s.unwrap(), b.unwrap());
        assert!(
            last.starts_with(&format!(
                "{name}: loaded, {} and {} (images included), ",
                plural(s, "surface", "surfaces"),
                plural(b, "body", "bodies")
            )),
            "{name}: AVL has {s} surfaces and {b} bodies; RAVL: {last}"
        );
        compared += 1;
    }
    assert_eq!(compared, 55);
}

#[test]
fn unreadable_file() {
    let out = check(&workspace_root(), "no-such-file.avl");
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    let err = text(&out.stderr);
    assert!(
        err.starts_with("ravl check: can't read no-such-file.avl: "),
        "{err}"
    );
    assert!(err.ends_with("(os error 2)\n"), "{err}");
}

/// Body files are read relative to the `.avl` file's folder, not the
/// current one.
#[test]
fn body_files_are_found_next_to_the_avl_file() {
    let dir = workspace_root().join("tests/data/avl-quirks");
    let out = check(&dir, "bfile/b01_good.avl");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        text(&out.stdout),
        "bfile/b01_good.avl: loaded, 1 surface and 1 body (images included), 0 warnings\n"
    );
}
