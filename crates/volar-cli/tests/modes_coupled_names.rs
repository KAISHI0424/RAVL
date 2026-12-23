//! T1902: mode names when the longitudinal and lateral motions couple.
//! bd's run case 4 is a 30 degree bank: `volar_dyn::names::mode_infos`
//! then finds neither exactly four longitudinal modes nor exactly two real
//! lateral ones, names each mode alone, and calls the slow real root a
//! phugoid root, so no mode is named spiral (docs/dynamics.md, "Names in a
//! banked turn"; a sweep's `spiral.*` cells are `NaN` there, docs/sweep.md).

use assert_cmd::Command;
use volar_testdata::{GLIBC_MATH, runs_dir};

#[test]
fn bd_case_4_has_no_spiral() {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(runs_dir())
        .args(["modes", "bd.avl", "--case", "4", "--json", "-q"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let modes = v["cases"][0]["modes"].as_array().unwrap();
    let names: Vec<&str> = modes.iter().map(|m| m["name"].as_str().unwrap()).collect();
    assert_eq!(names.len(), 8);
    if GLIBC_MATH {
        assert_eq!(
            names,
            [
                "roll",
                "short_period",
                "short_period",
                "dutch_roll",
                "dutch_roll",
                "phugoid",
                "phugoid",
                "phugoid"
            ]
        );
        // The slow real root named a phugoid root.
        let last = &modes[7];
        assert_eq!(last["im"].as_f64(), Some(0.0));
        assert!(last["re"].as_f64().unwrap() < 0.0);
    }
    // Level cases of the same file keep a spiral (cases 1 to 3).
    for case in ["1", "2", "3"] {
        let out = Command::cargo_bin("volar")
            .unwrap()
            .current_dir(runs_dir())
            .args(["modes", "bd.avl", "--case", case, "--json", "-q"])
            .output()
            .unwrap();
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert!(
            v["cases"][0]["modes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m["name"] == "spiral"),
            "case {case}"
        );
    }
}

/// T1903: `--table` notes a run case without a spiral or phugoid name,
/// and only then.
#[test]
fn table_notes_the_missing_name() {
    let table = |file: &str, case: &str| {
        let out = Command::cargo_bin("volar")
            .unwrap()
            .current_dir(runs_dir())
            .args(["modes", file, "--case", case, "--table", "-q"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0));
        String::from_utf8(out.stdout).unwrap()
    };
    let note = "   no mode named spiral (see docs/dynamics.md, \"Names in a banked turn\")\n";
    let bd4 = table("bd.avl", "4");
    if GLIBC_MATH {
        assert!(bd4.ends_with(note), "{bd4}");
    }
    // The note is there exactly when no row is the spiral.
    let spiral_rows = bd4.lines().filter(|l| l.starts_with("   spiral ")).count();
    assert_eq!(
        bd4.matches("no mode named").count(),
        usize::from(spiral_rows == 0)
    );
    for (file, case) in [("bd.avl", "1"), ("plane.avl", "1"), ("b737.avl", "1")] {
        let t = table(file, case);
        assert!(!t.contains("no mode named"), "{file} {case}: {t}");
    }
}
