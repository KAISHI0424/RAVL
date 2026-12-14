//! T1354: `ravl solve/trim --polars FILE --wave-drag KAPPA` adds Lock's
//! wave drag to each strip's profile drag.
//!
//! - test.avl's trimmed case with test.polars at Mach 0.5 (below every
//!   strip's critical Mach): solve and trim byte for byte unchanged.
//! - At Mach 0.7 the trim converges with a larger CDvis and CDtot, and a
//!   supercritical kappa (0.95) gives less wave drag than 0.87.
//! - `--wave-drag` without `--polars`, or with 0 or a negative KAPPA,
//!   exits 2.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use ravl_testdata::{runs_dir, workspace_root};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ravl-wave-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["test.avl", "sd7037.dat"] {
        std::fs::copy(runs_dir().join(f), dir.join(f)).unwrap();
    }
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

/// The number after `name =` in a listing.
fn value(text: &str, name: &str) -> f64 {
    let at = text
        .find(&format!("{name} ="))
        .unwrap_or_else(|| panic!("{name}"));
    text[at..]
        .split('=')
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

#[test]
fn below_unchanged_above_more_drag() {
    let dir = folder("solve");
    for cmd in ["solve", "trim"] {
        let base = [cmd, "test.avl", "--polars", "test.polars", "--mach"];
        let low = [&base[..], &["0.5"]].concat();
        assert_eq!(
            stdout(&dir, &[&low[..], &["--wave-drag", "0.87"]].concat()),
            stdout(&dir, &low),
            "{cmd}"
        );
    }
    let high = [
        "solve",
        "test.avl",
        "--polars",
        "test.polars",
        "--mach",
        "0.7",
    ];
    let plain = stdout(&dir, &high);
    let conv = stdout(&dir, &[&high[..], &["--wave-drag", "0.87"]].concat());
    let sup = stdout(&dir, &[&high[..], &["--wave-drag", "0.95"]].concat());
    let (p, c, s) = (
        value(&plain, "CDvis"),
        value(&conv, "CDvis"),
        value(&sup, "CDvis"),
    );
    assert!(c > p && s > p && c > s, "{p} {c} {s}");
    assert!(value(&conv, "CDtot") > value(&plain, "CDtot"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn usage_errors() {
    let dir = runs_dir();
    for args in [
        &["solve", "test.avl", "--wave-drag", "0.87"][..],
        &["trim", "test.avl", "--wave-drag", "0.87"],
        &[
            "solve",
            "test.avl",
            "--polars",
            "x.polars",
            "--wave-drag",
            "0",
        ],
        &[
            "solve",
            "test.avl",
            "--polars",
            "x.polars",
            "--wave-drag",
            "-1",
        ],
    ] {
        let out = ravl(&dir, args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty());
    }
}
