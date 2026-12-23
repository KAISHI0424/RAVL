//! T914: `volar trim --cl X` trims alpha to a lift coefficient instead of
//! the run case's alpha constraint.
//!
//! - plane (case 1) and bd (case 2) at two values each: the trimmed CLtot
//!   (JSON, full precision) equals X to 1e-10, and the text output equals
//!   `volar trim` on a copy of the `.run` file whose alpha line reads
//!   `alpha -> CL = X`, byte for byte.
//! - testdes (no `.run` file, AVL's default case): CLtot equals X to 1e-10.
//! - With `--alpha`, or a value that is not a finite number: clap errors,
//!   exit code 2.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
use volar_testdata::runs_dir;

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// The trimmed CLtot of `args` (with `--json` added).
fn cl(dir: &Path, args: &[&str]) -> f64 {
    let mut a = args.to_vec();
    a.push("--json");
    let out = volar(dir, &a);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        text(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    v["cases"][0]["totals"]["CL"].as_f64().unwrap()
}

/// A copy of the sample folder (airfoil and body files included) with, in
/// `name`'s `.run` file, every `alpha -> CL = ...` line's value
/// replaced by `x` (as RUNSAV writes it, F10.6).
fn edited_copy(name: &str, x: f64, tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("volar-trim-cl-{}-{tag}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_file() {
            std::fs::copy(e.path(), d.join(e.file_name())).unwrap();
        }
    }
    let run = std::fs::read_to_string(d.join(format!("{name}.run"))).unwrap();
    let head = " alpha        ->  CL          =";
    let mut edited = 0;
    let lines: Vec<String> = run
        .split_inclusive('\n')
        .map(|l| match l.strip_prefix(head) {
            Some(rest) => {
                edited += 1;
                let tail = &rest[10.min(rest.len())..];
                format!("{head}{x:10.6}{tail}")
            }
            None => l.to_string(),
        })
        .collect();
    assert!(edited > 0, "{name}");
    std::fs::write(d.join(format!("{name}.run")), lines.concat()).unwrap();
    d
}

#[test]
fn trims_to_the_lift_coefficient() {
    let dir = runs_dir();
    for (name, case, values) in [("plane", "1", [0.5, 0.25]), ("bd", "2", [0.9, 0.4])] {
        let file = format!("{name}.avl");
        for x in values {
            let xs = format!("{x}");
            let got = cl(&dir, &["trim", &file, "--case", case, "--cl", &xs]);
            assert!((got - x).abs() <= 1e-10, "{name} {x}: CL {got}");
            let ours = volar(&dir, &["trim", &file, "--case", case, "--cl", &xs]);
            assert_eq!(ours.status.code(), Some(0), "{name} {x}");
            let copy = edited_copy(name, x, &format!("{name}-{x}"));
            let edited = volar(&copy, &["trim", &file, "--case", case]);
            assert_eq!(edited.status.code(), Some(0), "{name} {x}");
            assert!(ours.stdout == edited.stdout, "{name} {x}");
            assert_ne!(
                ours.stdout,
                volar(&dir, &["trim", &file, "--case", case]).stdout,
                "{name} {x}"
            );
            std::fs::remove_dir_all(&copy).unwrap();
        }
    }
    let got = cl(&dir, &["trim", "testdes.avl", "--cl", "0.3"]);
    assert!((got - 0.3).abs() <= 1e-10, "testdes: CL {got}");
}

#[test]
fn clap_errors() {
    let dir = runs_dir();
    for args in [
        &["trim", "plane.avl", "--cl", "0.5", "--alpha", "2"][..],
        &["trim", "plane.avl", "--cl", "x"],
        &["trim", "plane.avl", "--cl=NaN"],
        &["trim", "plane.avl", "--cl=inf"],
        &["solve", "plane.avl", "--cl", "0.5"],
    ] {
        let out = volar(&dir, args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert_eq!(text(&out.stdout), "", "{args:?}");
    }
}
