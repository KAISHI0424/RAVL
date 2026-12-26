//! T2663: every command that takes `--polars` and `--json` names the side
//! file (`polars`), says whether it has the `swept` line (`swept`), and
//! gives the solved state's `clamped`, `re_range` and `re_range_at`: all of
//! them with the polars, none without, equal between the commands that
//! solve one state, and null ranges when no strip has a polar.
//! (`volar polars`, whose strips name their own clamps, has no `clamped`.)

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::Value;
use volar_testdata::{runs_dir, workspace_root};

const STATE: [&str; 3] = ["clamped", "re_range", "re_range_at"];

/// The commands, and whether the state's keys are in `cases` rather than
/// at the top.
const COMMANDS: [(&[&str], bool); 12] = [
    (&["solve", "test.avl"], true),
    (&["derivs", "test.avl"], true),
    (&["hinge", "test.avl"], true),
    (&["shear", "test.avl"], true),
    (&["trim", "test.avl"], true),
    (&["run", "test.run"], true),
    (&["modes", "test.avl"], true),
    (&["loads", "test.avl"], false),
    (&["loads", "test.avl", "--per-strip"], false),
    (
        &[
            "response",
            "test.avl",
            "--control",
            "elevator",
            "--step",
            "1",
        ],
        false,
    ),
    (&["bode", "test.avl", "--control", "elevator"], false),
    (&["locus", "test.avl", "--speed", "20:40:3"], false),
];

fn volar(dir: &Path, args: &[&str]) -> Value {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{args:?}: {err}");
    serde_json::from_slice(&out.stdout).unwrap()
}

fn scratch() -> PathBuf {
    let d = std::env::temp_dir().join(format!("volar-polar-keys-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in ["test.avl", "sd7037.dat"] {
        std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
    }
    let data = workspace_root().join("tests/data/polars");
    for f in ["test.run", "root.csv", "tip.csv"] {
        std::fs::copy(data.join(f), d.join(f)).unwrap();
    }
    let lines = std::fs::read_to_string(data.join("test.polars")).unwrap();
    std::fs::write(d.join("wing.polars"), &lines).unwrap();
    std::fs::write(d.join("swept.polars"), format!("swept\n{lines}")).unwrap();
    std::fs::write(d.join("none.polars"), "").unwrap();
    d
}

/// `v` without its keys `names`.
fn lacks(v: &Value, names: &[&str]) -> bool {
    let v = v.as_object().unwrap();
    names.iter().all(|n| !v.contains_key(*n))
}

#[test]
fn every_command_has_every_key() {
    let d = scratch();
    for (side, swept) in [
        ("wing.polars", false),
        ("swept.polars", true),
        ("none.polars", false),
    ] {
        let want = &volar(&d, &["solve", "test.avl", "--polars", side])["cases"][0];
        assert_eq!(
            want["clamped"].as_array().unwrap().is_empty(),
            side == "none.polars"
        );
        assert_eq!(want["re_range"].is_null(), side == "none.polars");
        assert_eq!(want["re_range_at"].is_null(), side == "none.polars");
        for (args, in_cases) in COMMANDS {
            let v = volar(&d, &[args, &["--polars", side]].concat());
            assert_eq!(v["polars"], side, "{args:?}");
            assert_eq!(v["swept"], swept, "{args:?}");
            let state = if in_cases {
                assert!(lacks(&v, &STATE), "{args:?}");
                &v["cases"][0]
            } else {
                &v
            };
            for key in STATE {
                // `lacks` tells a missing key from a null one.
                assert!(!lacks(state, &[key]), "{args:?} {side}: no {key}");
                assert_eq!(state[key], want[key], "{args:?} {side}: {key}");
            }
        }
        // The grid's rows have a state each and one range.
        let grid = [
            "grid",
            "test.avl",
            "--vary",
            "alpha=0:4:2",
            "--polars",
            side,
        ];
        let v = volar(&d, &grid);
        assert_eq!((&v["polars"], &v["swept"]), (&side.into(), &swept.into()));
        assert!(!lacks(&v, &["re_range"]) && !lacks(&v, &["re_range_at"]));
        assert_eq!(v["re_range"], want["re_range"]);
        assert_eq!(v["re_range_at"], want["re_range_at"]);
        let rows = v["rows"].as_array().unwrap();
        assert!(rows.len() > 1);
        assert!(rows.iter().all(|r| r["clamped"].is_array()));
        assert!(rows.iter().all(|r| lacks(r, &STATE[1..])));
        // `volar polars` prints the strips themselves.
        let v = volar(
            &d,
            &["polars", "test.avl", "--alpha", "0,2", "--polars", side],
        );
        assert_eq!((&v["polars"], &v["swept"]), (&side.into(), &swept.into()));
        assert_eq!(v["re_range"], want["re_range"]);
        assert_eq!(v["re_range_at"], want["re_range_at"]);
        // `volar check` reads the side file and solves nothing.
        let v = volar(&d, &["check", "test.avl", "--polars", side]);
        assert_eq!(v["polars"]["swept"], swept);
        assert!(lacks(&v, &STATE));
    }
    // Without `--polars`, none.
    for (args, in_cases) in COMMANDS {
        let v = volar(&d, args);
        assert!(lacks(&v, &["polars", "swept"]), "{args:?}");
        assert!(lacks(&v, &STATE), "{args:?}");
        if in_cases {
            assert!(lacks(&v["cases"][0], &STATE), "{args:?}");
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}
