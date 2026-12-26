//! T1341: `--karman-tsien` on modes, response and locus (the commands
//! that trim with `--polars` through their own `read_polars`).
//!
//! - test.avl with test.polars at the run file's Mach 0: the switch
//!   changes nothing, byte for byte (the modes JSON only gains
//!   `"karman_tsien": true`, T1350).
//! - The run file at Mach 0.5: every output differs from the plain polar
//!   one's.
//! - `--karman-tsien` without `--polars` exits 2 naming --polars.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::{runs_dir, workspace_root};

/// A folder of its own with test.avl, its polars and their tables, and
/// the run file at Mach `mach` (its text "0.00000" or "0.50000").
fn folder(name: &str, mach: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volar-ktd-{name}-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["test.avl", "sd7037.dat"] {
        std::fs::copy(runs_dir().join(f), dir.join(f)).unwrap();
    }
    let data = workspace_root().join("tests/data/polars");
    for f in ["test.polars", "root.csv", "tip.csv"] {
        std::fs::copy(data.join(f), dir.join(f)).unwrap();
    }
    let run = std::fs::read_to_string(data.join("test.run")).unwrap();
    let mach0 = " Mach      =   0.00000";
    assert!(run.contains(mach0));
    let run = run.replace(mach0, &format!(" Mach      =   {mach}"));
    std::fs::write(dir.join("test.run"), run).unwrap();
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

/// Each command's arguments with --polars.
fn commands() -> Vec<Vec<&'static str>> {
    let p = ["--polars", "test.polars", "-q"];
    vec![
        [&["modes", "test.avl", "--json"][..], &p].concat(),
        [
            &[
                "response",
                "test.avl",
                "--control",
                "elevator",
                "--step",
                "1",
                "--time",
                "2",
                "--dt",
                "0.05",
            ][..],
            &p,
        ]
        .concat(),
        [&["bode", "test.avl", "--control", "elevator"][..], &p].concat(),
        [&["locus", "test.avl", "--speed", "10:20:2"][..], &p].concat(),
    ]
}

#[test]
fn mach_zero_is_unchanged_and_mach_half_is_not() {
    let zero = folder("zero", "0.00000");
    let half = folder("half", "0.50000");
    for base in commands() {
        let with = [&base[..], &["--karman-tsien"]].concat();
        let (kt, plain) = (stdout(&zero, &with), stdout(&zero, &base));
        if base.contains(&"--json") {
            // T1350: the JSON names the rule; the rest is unchanged.
            let mut kt: serde_json::Value = serde_json::from_str(&kt).unwrap();
            assert_eq!(kt["karman_tsien"], serde_json::Value::Bool(true));
            kt.as_object_mut().unwrap().remove("karman_tsien");
            // T1385: modes cases name the critical strips (none at Mach 0).
            if let Some(cases) = kt.get_mut("cases").and_then(|c| c.as_array_mut()) {
                for case in cases {
                    let case = case.as_object_mut().unwrap();
                    for key in ["critical_mach_strips", "near_critical_strips"] {
                        if let Some(list) = case.remove(key) {
                            assert_eq!(list, serde_json::json!([]), "{base:?} {key}");
                        }
                    }
                }
            }
            let plain: serde_json::Value = serde_json::from_str(&plain).unwrap();
            assert!(kt == plain, "{base:?}");
        } else {
            assert_eq!(kt, plain, "{base:?}");
        }
        assert_ne!(stdout(&half, &with), stdout(&half, &base), "{base:?}");
    }
    std::fs::remove_dir_all(zero).unwrap();
    std::fs::remove_dir_all(half).unwrap();
}

#[test]
fn karman_tsien_needs_polars() {
    for cmd in commands() {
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
