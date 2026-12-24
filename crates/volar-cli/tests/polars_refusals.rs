//! T1165: the `--polars` refusals of every command that takes the flag.
//!
//! - A side file that can't be read: exit 1, nothing on stdout, and the
//!   last stderr line is exactly `volar <command>: can't read
//!   missing.polars: <the OS error>` (the error the test itself gets
//!   reading that path, so the line holds on every system).
//! - `grid --polars --fast`: exit 2 (usage), nothing on stdout.
//!
//! The same command lines are rows of docs/cli-exit-codes.md.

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

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-polars-refusals-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::copy(runs_dir().join("test.avl"), d.join("polar.avl")).unwrap();
    let polars = workspace_root().join("tests/data/polars");
    for (from, to) in [
        ("test.run", "polar.run"),
        ("test.polars", "polar.polars"),
        ("root.csv", "root.csv"),
        ("tip.csv", "tip.csv"),
    ] {
        std::fs::copy(polars.join(from), d.join(to)).unwrap();
    }
    d
}

#[test]
fn an_unreadable_side_file_is_one_error_line_in_every_command() {
    let dir = scratch("missing");
    let os = std::fs::read(dir.join("missing.polars"))
        .unwrap_err()
        .to_string();
    for (command, extra) in [
        ("solve", &[][..]),
        ("trim", &[][..]),
        ("derivs", &[][..]),
        ("hinge", &[][..]),
        ("shear", &[][..]),
        ("loads", &[][..]),
        ("run", &[][..]),
        ("grid", &["--vary", "alpha=0:2:2"][..]),
    ] {
        let mut args = vec![command, "polar.avl", "--polars", "missing.polars"];
        args.extend_from_slice(extra);
        let out = volar(&dir, &args);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{command}: {err}");
        assert!(out.stdout.is_empty(), "{command}");
        assert_eq!(
            err.lines().last(),
            Some(format!("volar {command}: can't read missing.polars: {os}").as_str()),
            "{command}: {err}"
        );
        // Every other line is a geometry warning of the file itself.
        for line in err.lines().rev().skip(1) {
            assert!(line.starts_with("polar.avl:"), "{command}: {line}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn grid_polars_refuses_fast() {
    let dir = scratch("fast");
    let out = volar(
        &dir,
        &[
            "grid",
            "polar.avl",
            "--polars",
            "polar.polars",
            "--fast",
            "--vary",
            "alpha=0:2:2",
        ],
    );
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.starts_with("error: the argument '--polars <FILE>' cannot be used with '--fast'\n"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
