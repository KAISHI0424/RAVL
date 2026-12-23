//! T1160: `volar loads --run FILE` reads the run cases from another run
//! file, as `volar solve --run` does.
//!
//! - vanilla: `--run` naming a copy of vanilla.run gives the CSV of the
//!   run file beside the .avl byte for byte (one case, and every case
//!   into a folder).
//! - testcdcl-section (no run file beside it in the samples) with
//!   tests/data/polars/section.run: the CSV equals the one with that file
//!   copied beside the .avl, and differs from the default case's.
//! - A missing run file: `volar loads: can't read FILE: ...` (exit 1,
//!   nothing on stdout), the line `volar solve` prints for it.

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

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = volar(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        text(&out.stderr)
    );
    text(&out.stdout)
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-loads-run-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn another_run_file_gives_the_same_loads() {
    let d = scratch("vanilla");
    for f in ["vanilla.avl", "vanilla.run"] {
        std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
    }
    std::fs::copy(d.join("vanilla.run"), d.join("other.run")).unwrap();
    let beside = ok(&d, &["loads", "vanilla.avl", "--case", "2"]);
    let other = ok(
        &d,
        &["loads", "vanilla.avl", "--case", "2", "--run", "other.run"],
    );
    assert_eq!(other, beside);
    let a = ok(&d, &["loads", "vanilla.avl", "--case", "all", "-o", "a"]);
    let b = ok(
        &d,
        &[
            "loads",
            "vanilla.avl",
            "--case",
            "all",
            "--run",
            "other.run",
            "-o",
            "b",
        ],
    );
    assert_eq!(a.replace("a/", "b/").replace("a\\", "b\\"), b);
    for line in a.lines() {
        let name = Path::new(line).file_name().unwrap();
        assert_eq!(
            std::fs::read(d.join("a").join(name)).unwrap(),
            std::fs::read(d.join("b").join(name)).unwrap(),
            "{line}"
        );
    }
}

#[test]
fn a_run_file_for_a_case_without_one() {
    let d = scratch("section");
    std::fs::copy(
        runs_dir().join("testcdcl-section.avl"),
        d.join("testcdcl-section.avl"),
    )
    .unwrap();
    let run = workspace_root().join("tests/data/polars/section.run");
    let default = ok(&d, &["loads", "testcdcl-section.avl"]);
    let with = ok(
        &d,
        &[
            "loads",
            "testcdcl-section.avl",
            "--run",
            run.to_str().unwrap(),
        ],
    );
    assert_ne!(with, default);
    std::fs::copy(&run, d.join("testcdcl-section.run")).unwrap();
    assert_eq!(ok(&d, &["loads", "testcdcl-section.avl"]), with);
}

#[test]
fn a_missing_run_file_is_refused() {
    let dir = runs_dir();
    let out = volar(&dir, &["loads", "vanilla.avl", "--run", "nosuch.run"]);
    let solve = volar(&dir, &["solve", "vanilla.avl", "--run", "nosuch.run"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    let err = text(&out.stderr);
    assert!(
        err.starts_with("volar loads: can't read nosuch.run: "),
        "{err}"
    );
    assert_eq!(
        err.replace("volar loads", "volar solve"),
        text(&solve.stderr)
    );
}
