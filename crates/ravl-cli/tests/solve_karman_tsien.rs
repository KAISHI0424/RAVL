//! T1339: `ravl solve --polars FILE --karman-tsien` and `ravl trim ...`
//! read the Mach-0 polar tables with the Karman-Tsien rule.
//!
//! - test.avl (Mach 0) with test.polars: the switch changes nothing, byte
//!   for byte, for solve (with strips) and trim.
//! - At Mach 0.5 (`--mach 0.5`) the outputs differ from the plain polar
//!   solve's.
//! - `--karman-tsien` without `--polars` exits 2.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use ravl_testdata::{runs_dir, workspace_root};

/// A folder of its own with test.avl, its polars and their tables.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ravl-kt-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(runs_dir().join("test.avl"), dir.join("test.avl")).unwrap();
    for f in ["test.run", "test.polars", "root.csv", "tip.csv"] {
        std::fs::copy(
            workspace_root().join("tests/data/polars").join(f),
            dir.join(f),
        )
        .unwrap();
    }
    dir
}

fn ravl(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("ravl")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn stdout(dir: &Path, args: &[&str]) -> String {
    let out = ravl(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn mach_zero_is_unchanged_and_mach_half_is_not() {
    let dir = folder("solve");
    for base in [
        vec!["solve", "test.avl", "--polars", "test.polars", "--strips"],
        vec!["trim", "test.avl", "--polars", "test.polars"],
    ] {
        let plain = stdout(&dir, &base);
        let kt = stdout(&dir, &[&base[..], &["--karman-tsien"]].concat());
        assert_eq!(kt, plain, "{base:?}");
        let half = [&base[..], &["--mach", "0.5"]].concat();
        let plain = stdout(&dir, &half);
        let kt = stdout(&dir, &[&half[..], &["--karman-tsien"]].concat());
        assert_ne!(kt, plain, "{base:?}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn karman_tsien_needs_polars() {
    for cmd in ["solve", "trim"] {
        let out = ravl(&runs_dir(), &[cmd, "test.avl", "--karman-tsien"]);
        assert_eq!(out.status.code(), Some(2), "{cmd}");
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains("--polars"));
    }
}
