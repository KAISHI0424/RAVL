//! T1517: `-q` with `--json` quiets stderr only. On suprabad.avl (its
//! body file is missing, so AVL drops the body: one `.avl` warning), with
//! supra's `.mass` and `.run` files beside it and a one-section side file
//! for `volar polars`, every quiet command that has `--json` prints the
//! same JSON byte for byte with and without `-q`; the `.avl` warning is
//! on stderr without `-q` and gone with it.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::{runs_dir, workspace_root};

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

/// The samples in a fresh folder, with suprabad.mass and suprabad.run
/// (supra's), root.csv and suprabad.polars (its first section on it).
fn scratch() -> PathBuf {
    let d = std::env::temp_dir().join(format!("volar-quiet-json-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        if p.is_file() {
            std::fs::copy(&p, d.join(p.file_name().unwrap())).unwrap();
        }
    }
    std::fs::copy(d.join("supra.mass"), d.join("suprabad.mass")).unwrap();
    std::fs::copy(d.join("supra.run"), d.join("suprabad.run")).unwrap();
    std::fs::copy(
        workspace_root().join("tests/data/polars/root.csv"),
        d.join("root.csv"),
    )
    .unwrap();
    std::fs::write(d.join("suprabad.polars"), "Inner Wing, 1, root.csv\n").unwrap();
    d
}

#[test]
fn quiet_json_is_the_same_json() {
    let d = scratch();
    let warning = "suprabad.avl:20: warning: body \"Fuse pod\" dropped";
    let runs: [&[&str]; 15] = [
        &["solve", "suprabad.avl", "--case", "all"],
        &["derivs", "suprabad.avl"],
        &["hinge", "suprabad.avl"],
        &["modes", "suprabad.avl"],
        &["trim", "suprabad.avl"],
        &["shear", "suprabad.avl"],
        &["loads", "suprabad.avl"],
        &["pressures", "suprabad.avl"],
        &["survey", "suprabad.avl", "--line=0,0,30:9,0,30:3"],
        &["grid", "suprabad.avl", "--vary", "alpha=0:2:2"],
        &[
            "response",
            "suprabad.avl",
            "--control",
            "flap",
            "--step",
            "1",
        ],
        &["bode", "suprabad.avl", "--control", "flap"],
        &["locus", "suprabad.avl", "--speed", "10:20:5"],
        &["polars", "suprabad.avl", "--alpha", "1"],
        &["run", "suprabad.run"],
    ];
    for args in runs {
        let loud = volar(&d, &[args, &["--json"]].concat());
        let err = String::from_utf8_lossy(&loud.stderr);
        assert_eq!(loud.status.code(), Some(0), "{args:?}: {err}");
        assert!(err.contains(warning), "{args:?}: {err}");
        let quiet = volar(&d, &[args, &["--json", "-q"]].concat());
        let qerr = String::from_utf8_lossy(&quiet.stderr);
        assert_eq!(quiet.status.code(), Some(0), "{args:?}: {qerr}");
        assert!(!qerr.contains(warning), "{args:?}: {qerr}");
        assert!(!quiet.stdout.is_empty(), "{args:?}");
        assert_eq!(quiet.stdout, loud.stdout, "{args:?}");
        // It is JSON.
        let _: serde_json::Value =
            serde_json::from_slice(&quiet.stdout).unwrap_or_else(|e| panic!("{args:?}: {e}"));
    }
    let _ = std::fs::remove_dir_all(&d);
}
