//! T1342: `volar polars --karman-tsien` reads the sweep's tables (NAME.polars
//! beside the .avl file, or --polars FILE) with the Karman-Tsien rule.
//!
//! - test.avl with test.polars at Mach 0: the CSV is byte for byte the
//!   plain sweep's, with the side file found by default and given.
//! - At Mach 0.5 (`--mach 0.5`) every strip's `mach` column is 0.5, the
//!   strips are the same, and the strips' cd column differs.
//! - `--json --karman-tsien` adds `"karman_tsien": true`; without the
//!   switch the key is absent.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use volar_testdata::{runs_dir, workspace_root};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-polars-kt-{name}-{}",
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
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(!text.is_empty(), "{args:?}");
    text
}

/// The CSV column `name` of every row.
fn column(csv: &str, name: &str) -> Vec<String> {
    let mut lines = csv.lines();
    let head: Vec<&str> = lines.next().unwrap().split(',').collect();
    let i = head.iter().position(|h| *h == name).unwrap();
    lines
        .map(|l| l.split(',').nth(i).unwrap().to_string())
        .collect()
}

#[test]
fn mach_zero_is_unchanged_and_mach_half_is_not() {
    let dir = folder("csv");
    for base in [
        vec!["polars", "test.avl", "--alpha", "0,4", "-q"],
        vec![
            "polars",
            "test.avl",
            "--alpha",
            "0,4",
            "--polars",
            "test.polars",
            "-q",
        ],
    ] {
        let plain = stdout(&dir, &base);
        let kt = stdout(&dir, &[&base[..], &["--karman-tsien"]].concat());
        assert_eq!(kt, plain, "{base:?}");
        let half = [&base[..], &["--mach", "0.5"]].concat();
        let plain = stdout(&dir, &half);
        let kt = stdout(&dir, &[&half[..], &["--karman-tsien"]].concat());
        assert!(
            column(&kt, "mach")
                .iter()
                .all(|m| m.parse::<f64>().unwrap() == 0.5)
        );
        assert_eq!(column(&kt, "strip"), column(&plain, "strip"));
        assert_ne!(column(&kt, "cd"), column(&plain, "cd"), "{base:?}");
        assert_ne!(kt, plain, "{base:?}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn json_names_the_rule() {
    let dir = folder("json");
    let base = ["polars", "test.avl", "--alpha", "0", "--json", "-q"];
    let plain: serde_json::Value = serde_json::from_str(&stdout(&dir, &base)).unwrap();
    assert!(plain.get("karman_tsien").is_none());
    let kt: serde_json::Value =
        serde_json::from_str(&stdout(&dir, &[&base[..], &["--karman-tsien"]].concat())).unwrap();
    assert_eq!(kt["karman_tsien"], serde_json::Value::Bool(true));
    let mut stripped = kt.clone();
    stripped.as_object_mut().unwrap().remove("karman_tsien");
    assert_eq!(stripped, plain, "Mach 0: only the key differs");
    std::fs::remove_dir_all(dir).unwrap();
}
