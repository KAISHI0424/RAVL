//! T355: `volar solve --timing` prints each run case's stage times on
//! stderr, and nothing else changes.
//!
//! - A direct case (test) prints setup, solve, listings and total, in
//!   that order; a trimmed case (vanilla) prints trim, listings and total.
//! - Each line is `volar solve: case N: <stage> <milliseconds> ms` with a
//!   finite number of zero or more; the stages add up to at most the
//!   total. The numbers themselves are not asserted.
//! - stdout is byte for byte what `volar solve` prints without `--timing`,
//!   for one case and for `--case all`, and every case gets its lines.
//! - `--timing` with `--json` is clap's error (exit code 2).

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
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

const SETUP: &str = "setup (AIC, LU, unit solutions, velocity matrices)";
const SOLVE: &str = "solve (GAMSUM, VELSUM, forces)";
const TRIM: &str = "trim (EXEC: setup and Newton steps)";

/// The (case, stage, milliseconds) of each `--timing` line of `stderr`;
/// every stderr line must be one.
fn timings(stderr: &str) -> Vec<(usize, String, f64)> {
    stderr
        .lines()
        .map(|line| {
            let rest = line
                .strip_prefix("volar solve: case ")
                .unwrap_or_else(|| panic!("not a timing line: {line:?}"));
            let (case, rest) = rest.split_once(": ").unwrap();
            let rest = rest.strip_suffix(" ms").unwrap();
            let (stage, ms) = rest.rsplit_once(' ').unwrap();
            let (whole, frac) = ms.split_once('.').unwrap();
            assert_eq!(frac.len(), 3, "{line}");
            assert!(whole.bytes().all(|b| b.is_ascii_digit()), "{line}");
            let ms: f64 = ms.parse().unwrap();
            assert!(ms.is_finite() && ms >= 0.0, "{line}");
            (case.parse().unwrap(), stage.to_string(), ms)
        })
        .collect()
}

/// The stage names of case `case`, in order, after checking that its
/// stages add up to at most its total (each printed to 0.001 ms).
fn stages(t: &[(usize, String, f64)], case: usize) -> Vec<String> {
    let mine: Vec<&(usize, String, f64)> = t.iter().filter(|x| x.0 == case).collect();
    let (last, rest) = mine.split_last().unwrap();
    assert_eq!(last.1, "total");
    let sum: f64 = rest.iter().map(|x| x.2).sum();
    assert!(
        sum <= last.2 + 0.0005 * mine.len() as f64,
        "case {case}: {sum} > {}",
        last.2
    );
    mine.iter().map(|x| x.1.clone()).collect()
}

#[test]
fn a_direct_case_times_setup_and_solve() {
    let dir = runs_dir();
    let plain = volar(&dir, &["solve", "test.avl"]);
    let timed = volar(&dir, &["solve", "test.avl", "--timing"]);
    assert_eq!(timed.status.code(), Some(0));
    assert_eq!(timed.stdout, plain.stdout);
    let t = timings(&text(&timed.stderr));
    assert_eq!(stages(&t, 1), [SETUP, SOLVE, "listings", "total"]);
    assert_eq!(t.len(), 4);
}

#[test]
fn a_trimmed_case_times_exec() {
    let dir = runs_dir();
    let plain = volar(&dir, &["solve", "vanilla.avl", "--case", "2"]);
    let timed = volar(&dir, &["solve", "vanilla.avl", "--case", "2", "--timing"]);
    assert_eq!(timed.status.code(), Some(0));
    assert_eq!(timed.stdout, plain.stdout);
    let t = timings(&text(&timed.stderr));
    assert_eq!(stages(&t, 2), [TRIM, "listings", "total"]);
    assert_eq!(t.len(), 3);
}

#[test]
fn every_case_gets_its_lines_in_order() {
    let dir = runs_dir();
    let plain = volar(
        &dir,
        &["solve", "vanilla.avl", "--case", "all", "--surfaces"],
    );
    let timed = volar(
        &dir,
        &[
            "solve",
            "vanilla.avl",
            "--case",
            "all",
            "--surfaces",
            "--timing",
        ],
    );
    assert_eq!(timed.status.code(), plain.status.code());
    assert_eq!(timed.stdout, plain.stdout);
    let t = timings(&text(&timed.stderr));
    let n = text(&plain.stdout).matches("Vortex Lattice Output").count();
    assert!(n > 1, "{n}");
    let cases: Vec<usize> = t.iter().map(|x| x.0).collect();
    let mut sorted = cases.clone();
    sorted.sort_unstable();
    assert_eq!(cases, sorted, "cases in order");
    for case in 1..=n {
        assert_eq!(stages(&t, case), [TRIM, "listings", "total"], "case {case}");
    }
    assert_eq!(t.len(), 3 * n);
}

#[test]
fn timing_and_json_conflict() {
    let dir = runs_dir();
    let out = volar(&dir, &["solve", "test.avl", "--timing", "--json"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        text(&out.stderr)
            .starts_with("error: the argument '--timing' cannot be used with '--json'\n"),
        "{}",
        text(&out.stderr)
    );
}
