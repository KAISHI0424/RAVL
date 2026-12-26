//! T1355: `--wave-drag KAPPA` on the other polar commands: derivs, hinge,
//! shear, loads, grid and run (through `volar solve`'s path), modes,
//! response and locus (their own polar trim) and `volar polars`.
//!
//! - test.avl with test.polars, the run file at Mach 0.5 (below every
//!   strip's critical Mach): every output byte for byte unchanged.
//! - The run file at Mach 0.7: every output differs.
//! - `--wave-drag` without `--polars` exits 2 (not for `volar polars`,
//!   which finds its side file by default).

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::{runs_dir, workspace_root};

/// A folder with test.avl, its polars (also as test.polars beside it)
/// and the run file at Mach `mach` ("0.50000" or "0.70000").
fn folder(name: &str, mach: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("volar-wavec-{name}-{}", volar_testdata::test_id()));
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
    std::fs::write(
        dir.join("test.run"),
        run.replace(mach0, &format!(" Mach      =   {mach}")),
    )
    .unwrap();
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

fn commands() -> Vec<Vec<&'static str>> {
    let p = ["--polars", "test.polars"];
    vec![
        [&["derivs", "test.avl"][..], &p].concat(),
        [&["hinge", "test.avl"][..], &p].concat(),
        [&["shear", "test.avl"][..], &p].concat(),
        [&["loads", "test.avl"][..], &p].concat(),
        [&["grid", "test.avl", "--vary", "alpha=0:4:2"][..], &p].concat(),
        [&["run", "test.run", "--avl", "test.avl"][..], &p].concat(),
        [&["modes", "test.avl", "-q"][..], &p].concat(),
        [
            &[
                "response",
                "test.avl",
                "--control",
                "elevator",
                "--step",
                "1",
                "--time",
                "1",
                "-q",
            ][..],
            &p,
        ]
        .concat(),
        [&["bode", "test.avl", "--control", "elevator", "-q"][..], &p].concat(),
        [&["locus", "test.avl", "--speed", "20:30:2", "-q"][..], &p].concat(),
        vec!["polars", "test.avl", "--alpha", "0,4", "-q"],
    ]
}

#[test]
fn below_unchanged_above_changed() {
    let low = folder("low", "0.50000");
    let high = folder("high", "0.70000");
    for base in commands() {
        let with = [&base[..], &["--wave-drag", "0.87"]].concat();
        assert_eq!(stdout(&low, &with), stdout(&low, &base), "{base:?}");
        assert_ne!(stdout(&high, &with), stdout(&high, &base), "{base:?}");
    }
    std::fs::remove_dir_all(low).unwrap();
    std::fs::remove_dir_all(high).unwrap();
}

#[test]
fn wave_drag_needs_polars() {
    for cmd in commands() {
        let Some(i) = cmd.iter().position(|a| *a == "--polars") else {
            continue;
        };
        let args = [&cmd[..i], &["--wave-drag", "0.87"]].concat();
        let out = volar(&runs_dir(), &args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("--polars"));
    }
}

/// T1432: in docs/cli.md (the commands' help), every command's
/// `--wave-drag` row says that the JSON's `cdw` is the wave drag's share
/// of CD; the thirteen commands that take it are the ones expected.
#[test]
fn wave_drag_help_names_cdw() {
    let cli = volar_testdata::doc_text("docs/cli.md");
    let mut current = "";
    let mut with = Vec::new();
    for line in cli.lines() {
        if let Some(h) = line.strip_prefix("## `volar ") {
            current = h.trim_end_matches('`');
        } else if line.starts_with("| `--wave-drag` |") {
            assert!(line.contains("cdw is its share of CD"), "{current}: {line}");
            with.push(current);
        }
    }
    with.sort_unstable();
    assert_eq!(
        with,
        [
            "bode", "derivs", "grid", "hinge", "loads", "locus", "modes", "polars", "response",
            "run", "shear", "solve", "trim"
        ]
    );
}
