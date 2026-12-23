//! T1340: `--karman-tsien` on derivs, hinge, shear, loads, grid and run
//! (the commands that solve through `volar solve`'s path with --polars).
//!
//! - test.avl with test.polars at the run file's Mach 0: the switch
//!   changes nothing, byte for byte.
//! - The same run file at Mach 0.5 (test05.run): every output differs
//!   from the plain polar solve's.
//! - `--karman-tsien` without `--polars` exits 2 naming --polars.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::{runs_dir, workspace_root};

/// A folder of its own with test.avl, its polars, their tables, and a copy
/// of the run file at Mach 0.5.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volar-ktc-{name}-{}", volar_testdata::test_id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(runs_dir().join("test.avl"), dir.join("test.avl")).unwrap();
    for f in ["test.run", "test.polars", "root.csv", "tip.csv"] {
        std::fs::copy(
            workspace_root().join("tests/data/polars").join(f),
            dir.join(f),
        )
        .unwrap();
    }
    let run = std::fs::read_to_string(dir.join("test.run")).unwrap();
    let mach0 = " Mach      =   0.00000";
    assert!(run.contains(mach0));
    let half = run.replace(mach0, " Mach      =   0.50000");
    std::fs::write(dir.join("test05.run"), half).unwrap();
    dir
}

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn stdout(dir: &Path, args: &[&str]) -> String {
    let out = volar(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(!text.is_empty(), "{args:?}");
    text
}

/// Each command's arguments with the run file `run` (test.run or
/// test05.run).
fn commands(run: &str) -> Vec<Vec<&str>> {
    let p = ["--polars", "test.polars"];
    vec![
        [&["derivs", "test.avl", "--run", run][..], &p].concat(),
        [&["hinge", "test.avl", "--run", run][..], &p].concat(),
        [&["shear", "test.avl", "--run", run][..], &p].concat(),
        [&["loads", "test.avl", "--run", run][..], &p].concat(),
        [
            &["grid", "test.avl", "--run", run, "--vary", "alpha=0:4:3"][..],
            &p,
        ]
        .concat(),
        [&["run", run, "--avl", "test.avl"][..], &p].concat(),
    ]
}

#[test]
fn mach_zero_is_unchanged_and_mach_half_is_not() {
    let dir = folder("cmds");
    for base in commands("test.run") {
        let plain = stdout(&dir, &base);
        let kt = stdout(&dir, &[&base[..], &["--karman-tsien"]].concat());
        assert_eq!(kt, plain, "{base:?}");
    }
    for base in commands("test05.run") {
        let plain = stdout(&dir, &base);
        let kt = stdout(&dir, &[&base[..], &["--karman-tsien"]].concat());
        assert_ne!(kt, plain, "{base:?}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn karman_tsien_needs_polars() {
    for cmd in commands("test.run") {
        let i = cmd.iter().position(|a| *a == "--polars").unwrap();
        let args = [&cmd[..i], &["--karman-tsien"]].concat();
        let out = volar(&runs_dir(), &args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty());
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("--polars"),
            "{args:?}"
        );
    }
}
