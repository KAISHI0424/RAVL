//! T801: `ravl sweep FILE.toml` runs a sweep file
//! (`ravl_aero::sweep::run_sweep_file_with`): the CSV on stdout, into
//! `--output` or into the file's `csv` key, progress and a summary on
//! stderr, exit codes.

use assert_cmd::Command;
use ravl_aero::exec::AxisOptions;
use ravl_aero::sweep::{run_sweep_file, sweep_summary};
use ravl_testdata::workspace_root;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn data() -> PathBuf {
    workspace_root().join("tests/data/sweepfile")
}

/// A fresh folder with copies of tests/data/sweepfile and `sweep` as
/// `s.toml`.
fn folder(sweep: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!(
        "ravl-sweep-cmd-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in ["sub.avl", "sub.dat", "sub.run"] {
        std::fs::copy(data().join(f), d.join(f)).unwrap();
    }
    std::fs::write(d.join("s.toml"), sweep).unwrap();
    d
}

fn sweep_text() -> String {
    std::fs::read_to_string(data().join("sweep.toml")).unwrap()
}

fn ravl(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::cargo_bin("ravl")
        .unwrap()
        .current_dir(dir)
        .arg("sweep")
        .args(args)
        .output()
        .unwrap()
}

const SUMMARY: &str = "ravl sweep: 6 points: 6 solved, 0 failed\n";

#[test]
fn csv_on_stdout_and_the_summary_on_stderr() {
    let dir = folder(&sweep_text());
    let out = ravl(&dir, &["s.toml"]);
    assert_eq!(out.status.code(), Some(0));
    let want = run_sweep_file(&dir.join("s.toml"), AxisOptions::default(), None).unwrap();
    assert_eq!(String::from_utf8(out.stdout).unwrap(), want);
    let err = String::from_utf8(out.stderr).unwrap();
    let s = sweep_summary(&want).unwrap();
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(lines[0], SUMMARY.trim_end());
    assert_eq!(lines.len(), 1 + s.columns.len());
    // Each column: its range, the names padded to the longest.
    for (line, c) in lines[1..].iter().zip(&s.columns) {
        let (lo, i) = c.least.unwrap();
        let (hi, j) = c.greatest.unwrap();
        assert_eq!(
            *line,
            format!("  {:3}  {lo} (row {i}) to {hi} (row {j})", c.name)
        );
    }
    assert_eq!(
        lines[1],
        "  CL   -0.01666664145605879 (row 1) to 0.15104171188076249 (row 5)"
    );
    // --no-summary leaves it out.
    let out = ravl(&dir, &["s.toml", "--no-summary"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stderr.is_empty());
    assert_eq!(String::from_utf8(out.stdout).unwrap(), want);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fast_and_exact_override_the_file() {
    let dir = folder(&sweep_text());
    let path = dir.join("s.toml");
    let exact = run_sweep_file(&path, AxisOptions::default(), Some(false)).unwrap();
    let fast = run_sweep_file(&path, AxisOptions::default(), Some(true)).unwrap();
    assert_eq!(
        String::from_utf8(ravl(&dir, &["s.toml", "--exact"]).stdout).unwrap(),
        exact
    );
    assert_eq!(
        String::from_utf8(ravl(&dir, &["s.toml", "--fast"]).stdout).unwrap(),
        fast
    );
    let out = ravl(&dir, &["s.toml", "--fast", "--exact"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&out.stderr)
            .contains("the argument '--fast' cannot be used with '--exact'")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn output_file_and_the_csv_key() {
    let dir = folder(&sweep_text());
    let want = run_sweep_file(&dir.join("s.toml"), AxisOptions::default(), None).unwrap();
    let out = ravl(&dir, &["s.toml", "-o", "out.csv"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty());
    assert_eq!(std::fs::read_to_string(dir.join("out.csv")).unwrap(), want);
    assert_eq!(
        String::from_utf8(out.stderr).unwrap().lines().next(),
        Some("ravl sweep: 6 points: 6 solved, 0 failed; wrote out.csv")
    );
    // An existing file needs --force.
    let out = ravl(&dir, &["s.toml", "-o", "out.csv"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "ravl sweep: out.csv exists; add --force to replace it\n"
    );
    std::fs::write(dir.join("out.csv"), "old").unwrap();
    let out = ravl(&dir, &["s.toml", "-o", "out.csv", "--force"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(std::fs::read_to_string(dir.join("out.csv")).unwrap(), want);
    // The csv key, beside the sweep file (here run from another folder).
    let with_csv = format!("{}csv = \"k.csv\"\n", sweep_text());
    let dir2 = folder(&with_csv);
    let out = Command::cargo_bin("ravl")
        .unwrap()
        .current_dir(&dir)
        .arg("sweep")
        .arg(dir2.join("s.toml"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty());
    assert_eq!(std::fs::read_to_string(dir2.join("k.csv")).unwrap(), want);
    let out = Command::cargo_bin("ravl")
        .unwrap()
        .current_dir(&dir)
        .arg("sweep")
        .arg(dir2.join("s.toml"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        format!(
            "ravl sweep: {} exists; add --force to replace it\n",
            dir2.join("k.csv").display()
        )
    );
    // --output wins over the key.
    let out = ravl(&dir2, &["s.toml", "-o", "other.csv"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        std::fs::read_to_string(dir2.join("other.csv")).unwrap(),
        want
    );
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

#[test]
fn progress_lines() {
    let dir = folder(&sweep_text());
    let out = ravl(&dir, &["s.toml", "--progress", "--no-summary"]);
    assert_eq!(out.status.code(), Some(0));
    let err = String::from_utf8(out.stderr).unwrap();
    // One line per set of design changes: one here, all six points.
    assert_eq!(err, "ravl sweep: 6 of 6 points\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Failed rows are in the CSV and the counts; the exit code stays 0.
#[test]
fn failed_rows_are_counted() {
    let sweep = sweep_text().replace(
        "[[parameter]]\npath = \"rudder\"",
        "[[parameter]]\npath = \"Mach\"\nvalues = [0, 1.5]\n\n[[parameter]]\npath = \"rudder\"",
    );
    let dir = folder(&sweep);
    let out = ravl(&dir, &["s.toml"]);
    assert_eq!(out.status.code(), Some(0));
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(
        err.lines().next(),
        Some("ravl sweep: 12 points: 6 solved, 6 failed")
    );
    let text = String::from_utf8(out.stdout).unwrap();
    // The solved rows end with an empty error cell.
    assert_eq!(text.lines().filter(|l| l.ends_with(',')).count(), 6);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn refusals_are_exact() {
    let dir = folder(&sweep_text());
    let out = ravl(&dir, &["missing.toml"]);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(
        err.starts_with("ravl sweep: sweep file missing.toml: "),
        "{err}"
    );
    std::fs::write(
        dir.join("bad.toml"),
        "[sweep]\nmodel = \"sub.avl\"\n[[parameter]]\npath = \"flap\"\nvalues = [1]\n",
    )
    .unwrap();
    let out = ravl(&dir, &["bad.toml"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "ravl sweep: line 3: `flap` is not a run-case variable, control or design variable\n"
    );
    assert!(out.stdout.is_empty());
    // A refused sweep writes no file.
    let out = ravl(&dir, &["bad.toml", "-o", "x.csv"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(!dir.join("x.csv").exists());
    let _ = std::fs::remove_dir_all(&dir);
}
