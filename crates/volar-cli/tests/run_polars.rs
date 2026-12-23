//! T1162: `volar run FILE.run --polars SIDE` solves (and trims) every run
//! case with the section polars, as `volar solve --case all --run FILE
//! --polars SIDE` does.
//!
//! - test.avl with tests/data/polars/test.run (elevator trimmed for Cm 0)
//!   and test.polars: text and JSON equal `solve`'s byte for byte, the
//!   clamp warning the same line under `volar run`, and the output differs
//!   from `volar run` without the polars.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::{runs_dir, workspace_root};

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

fn scratch() -> PathBuf {
    let d = std::env::temp_dir().join(format!("volar-run-polars-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in ["test.avl", "sd7037.dat"] {
        std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
    }
    let data = workspace_root().join("tests/data/polars");
    std::fs::copy(data.join("test.run"), d.join("trim.run")).unwrap();
    for f in ["test.polars", "root.csv", "tip.csv"] {
        std::fs::copy(data.join(f), d.join(f)).unwrap();
    }
    d
}

fn ok(dir: &Path, args: &[&str]) -> (String, String) {
    let out = volar(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        text(&out.stderr)
    );
    (text(&out.stdout), text(&out.stderr))
}

#[test]
fn run_equals_solve_all_with_the_polars() {
    let d = scratch();
    for json in [false, true] {
        let mut run = vec![
            "run",
            "trim.run",
            "--avl",
            "test.avl",
            "--polars",
            "test.polars",
        ];
        let mut solve = vec![
            "solve",
            "test.avl",
            "--case",
            "all",
            "--run",
            "trim.run",
            "--polars",
            "test.polars",
        ];
        if json {
            run.push("--json");
            solve.push("--json");
        }
        let (got, err) = ok(&d, &run);
        let (want, solve_err) = ok(&d, &solve);
        assert_eq!(got, want, "json {json}");
        assert!(err.starts_with("volar run: warning: run case 1 of test.avl: section polars"));
        assert_eq!(err.replace("volar run", "volar solve"), solve_err);
        let plain: Vec<&str> = run
            .iter()
            .copied()
            .filter(|a| *a != "--polars" && *a != "test.polars")
            .collect();
        let (plain, _) = ok(&d, &plain);
        assert_ne!(plain, got, "json {json}");
    }
}
