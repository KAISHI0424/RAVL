//! T1346: `volar grid --polars FILE --karman-tsien` names, once, the
//! strips past Korn's critical Mach at any state of the grid.
//!
//! - test.avl's trimmed case with test.polars, `--vary mach=0.3:0.8:6`:
//!   the grid's list is the union of `volar solve --karman-tsien`'s lists
//!   at each state (the case's alpha and elevator from the grid's CSV, the
//!   state's Mach number), and not empty.
//! - Without the switch, and with Mach numbers below every strip's
//!   critical Mach (0 to 0.5), there is no such line.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::{runs_dir, workspace_root};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-grid-mcr-{name}-{}",
        volar_testdata::test_id()
    ));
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

fn volar(dir: &Path, args: &[&str]) -> Output {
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
    out
}

/// The strips the critical-Mach warning on stderr names (empty without
/// one).
fn strips(out: &Output) -> BTreeSet<usize> {
    let err = String::from_utf8_lossy(&out.stderr);
    let lines: Vec<&str> = err
        .lines()
        // The past-the-critical line (T1045's "drag rise is near" line
        // aside).
        .filter(|l| l.contains("critical Mach") && !l.ends_with("(drag rise is near)"))
        .collect();
    assert!(lines.len() <= 1, "{err}");
    let Some(line) = lines.first() else {
        return BTreeSet::new();
    };
    assert!(line.ends_with(" (the Karman-Tsien rule no longer holds there)"));
    let list = line.split(" on strip").nth(1).unwrap();
    let list = list.trim_start_matches('s').trim_start();
    let list = &list[..list.find(" (").unwrap()];
    let mut set = BTreeSet::new();
    for part in list.split(", ") {
        match part.split_once('-') {
            Some((a, b)) => set.extend(a.parse::<usize>().unwrap()..=b.parse().unwrap()),
            None => {
                set.insert(part.parse().unwrap());
            }
        }
    }
    set
}

#[test]
fn grid_list_is_the_union_of_the_states() {
    let dir = folder("union");
    let base = [
        "grid",
        "test.avl",
        "--polars",
        "test.polars",
        "--vary",
        "mach=0.3:0.8:6",
    ];
    let out = volar(&dir, &[&base[..], &["--karman-tsien"]].concat());
    let grid = strips(&out);
    assert!(!grid.is_empty());
    let csv = String::from_utf8(out.stdout).unwrap();
    let head: Vec<&str> = csv.lines().next().unwrap().split(',').collect();
    let col = |row: &str, name: &str| -> String {
        let i = head.iter().position(|h| *h == name).unwrap();
        row.split(',').nth(i).unwrap().to_string()
    };
    let first = csv.lines().nth(1).unwrap();
    let alpha = col(first, "alpha").parse::<f64>().unwrap().to_degrees();
    let elevator = col(first, "d3");
    let mut union = BTreeSet::new();
    for mach in ["0.3", "0.4", "0.5", "0.6", "0.7", "0.8"] {
        let a = alpha.to_string();
        let e = format!("elevator={elevator}");
        let args = [
            "solve",
            "test.avl",
            "--polars",
            "test.polars",
            "--karman-tsien",
            "--alpha",
            &a,
            "--control",
            &e,
            "--mach",
            mach,
        ];
        union.extend(strips(&volar(&dir, &args)));
    }
    assert_eq!(grid, union);
    // Without the switch, no line.
    assert!(strips(&volar(&dir, &base)).is_empty());
    // Below every strip's critical Mach, no line.
    let low = [
        "grid",
        "test.avl",
        "--polars",
        "test.polars",
        "--karman-tsien",
        "--vary",
        "mach=0:0.5:3",
    ];
    assert!(strips(&volar(&dir, &low)).is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}
