//! T1902: mode names when the longitudinal and lateral motions couple.
//! bd's run case 4 is a 30 degree bank: `ravl_dyn::names::mode_infos`
//! then finds neither exactly four longitudinal modes nor exactly two real
//! lateral ones, names each mode alone, and calls the slow real root a
//! phugoid root, so no mode is named spiral (docs/dynamics.md, "Names in a
//! banked turn"; a sweep's `spiral.*` cells are `NaN` there, docs/sweep.md).

use assert_cmd::Command;
use ravl_testdata::{GLIBC_MATH, runs_dir};

#[test]
fn bd_case_4_has_no_spiral() {
    let out = Command::cargo_bin("ravl")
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
        let out = Command::cargo_bin("ravl")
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
