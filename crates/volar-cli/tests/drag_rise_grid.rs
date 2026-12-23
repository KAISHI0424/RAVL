//! T1357: a drag-rise curve from a Mach grid with the Karman-Tsien rule
//! and Lock's wave drag: `volar grid --polars --karman-tsien --wave-drag
//! 0.87 --vary mach=0.5:0.8:7` on test.avl's trimmed case.
//!
//! - At Mach 0.5 (no strip past its critical Mach) the row is the plain
//!   grid's bit for bit.
//! - Past it, the grid's CD is above the plain grid's, and the excess
//!   grows with every step in Mach.
//! - Each row's CD is `volar solve --json` at that state (the grid's alpha
//!   and elevator, the row's Mach number) to 1e-12 relative.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use volar_testdata::{runs_dir, workspace_root};

fn folder() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volar-drag-rise-{}", volar_testdata::test_id()));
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

fn stdout(dir: &Path, args: &[&str]) -> String {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// Column `name` of every row of a grid CSV, as text.
fn column(csv: &str, name: &str) -> Vec<String> {
    let mut lines = csv.lines();
    let head: Vec<&str> = lines.next().unwrap().split(',').collect();
    let i = head.iter().position(|h| *h == name).unwrap();
    lines
        .map(|l| l.split(',').nth(i).unwrap().to_string())
        .collect()
}

#[test]
fn drag_rises_past_the_critical_mach() {
    let dir = folder();
    let base = [
        "grid",
        "test.avl",
        "--polars",
        "test.polars",
        "--karman-tsien",
        "--vary",
        "mach=0.5:0.8:7",
    ];
    let plain = stdout(&dir, &base);
    let waved = stdout(&dir, &[&base[..], &["--wave-drag", "0.87"]].concat());
    let (p, w) = (column(&plain, "CD"), column(&waved, "CD"));
    assert_eq!(p.len(), 7);
    assert_eq!(p[0], w[0], "Mach 0.5");
    let excess: Vec<f64> = p
        .iter()
        .zip(&w)
        .map(|(a, b)| b.parse::<f64>().unwrap() - a.parse::<f64>().unwrap())
        .collect();
    for k in 1..7 {
        assert!(excess[k] > excess[k - 1] && excess[k] > 0.0, "{excess:?}");
    }
    // Each row against a solve at its state.
    let alpha = column(&waved, "alpha");
    let elevator = column(&waved, "d3");
    for k in 0..7 {
        let mach = 0.5 + 0.05 * k as f64;
        let a = alpha[k].parse::<f64>().unwrap().to_degrees().to_string();
        let e = format!("elevator={}", elevator[k]);
        let m = mach.to_string();
        let json = stdout(
            &dir,
            &[
                "solve",
                "test.avl",
                "--polars",
                "test.polars",
                "--karman-tsien",
                "--wave-drag",
                "0.87",
                "--alpha",
                &a,
                "--control",
                &e,
                "--mach",
                &m,
                "--json",
            ],
        );
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let cd = v["cases"][0]["totals"]["CD"].as_f64().unwrap();
        let grid: f64 = w[k].parse().unwrap();
        assert!(
            (cd - grid).abs() <= 1e-12 * cd.abs(),
            "Mach {m}: {cd} {grid}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}
