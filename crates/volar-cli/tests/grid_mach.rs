//! T1368: `volar grid --vary mach` writes a `mach` column after `wz` (and
//! a `mach` key in each JSON row), and `--states` takes each row's Mach
//! number from a table that has it.
//!
//! - b737 with `--vary mach=0.70:0.82:7`: the column holds the 7 values
//!   (`0.7 + k 0.02`, as the grid steps them) bit for bit, in order, and
//!   the JSON rows' `mach` are the same bits;
//! - the table read back through `--states` gives the same CSV byte for
//!   byte (each state solved at its own Mach number);
//! - with `--vary alpha=0:4:3` the header has no `mach` column and the
//!   JSON rows no `mach` key, and its table read back through `--states`
//!   also gives the same CSV.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use volar_testdata::runs_dir;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-grid-mach-{name}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["b737.avl", "b737.mass", "b737.run", "a1.dat"] {
        std::fs::copy(runs_dir().join(f), dir.join(f)).unwrap();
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

#[test]
fn mach_column_and_states_round_trip() {
    let dir = folder("mach");
    let base = ["grid", "b737.avl", "-q", "--vary", "mach=0.70:0.82:7"];
    let csv = stdout(&dir, &base);
    let mut lines = csv.lines();
    let head = lines.next().unwrap();
    assert!(head.starts_with("alpha,beta,wx,wy,wz,mach,d1,"), "{head}");
    let machs: Vec<f64> = lines
        .map(|l| l.split(',').nth(5).unwrap().parse().unwrap())
        .collect();
    assert_eq!(machs.len(), 7);
    let v: serde_json::Value =
        serde_json::from_str(&stdout(&dir, &[&base[..], &["--json"]].concat())).unwrap();
    for (k, m) in machs.iter().enumerate() {
        let want = 0.7 + k as f64 * ((0.82 - 0.7) / 6.0);
        assert!((m - want).abs() <= 1e-15, "{k}: {m} {want}");
        assert_eq!(
            v["rows"][k]["mach"].as_f64().unwrap().to_bits(),
            m.to_bits()
        );
    }
    assert_eq!(machs[0], 0.7);
    assert_eq!(machs[6], 0.82);
    std::fs::write(dir.join("states.csv"), &csv).unwrap();
    let again = stdout(&dir, &["grid", "b737.avl", "-q", "--states", "states.csv"]);
    assert_eq!(again, csv);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn no_column_without_mach() {
    let dir = folder("alpha");
    let base = ["grid", "b737.avl", "-q", "--vary", "alpha=0:4:3"];
    let csv = stdout(&dir, &base);
    assert!(csv.starts_with("alpha,beta,wx,wy,wz,d1,"));
    let v: serde_json::Value =
        serde_json::from_str(&stdout(&dir, &[&base[..], &["--json"]].concat())).unwrap();
    assert!(v["rows"][0].get("mach").is_none());
    std::fs::write(dir.join("states.csv"), &csv).unwrap();
    let again = stdout(&dir, &["grid", "b737.avl", "-q", "--states", "states.csv"]);
    assert_eq!(again, csv);
    std::fs::remove_dir_all(dir).unwrap();
}
