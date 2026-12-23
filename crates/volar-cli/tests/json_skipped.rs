//! T905: the `--json` of `volar derivs`, `volar hinge`, `volar shear` and
//! `volar trim` list a run case whose trim fails under `skipped` with
//! AVL's message, as `volar solve --json` does, keep the other cases under
//! `cases`, and exit with code 1.
//!
//! The fixture is circle with three run cases: 1 and 3 as in circle.run
//! (alpha set directly), 2 asking for CL 9, which can't trim.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
use volar_testdata::runs_dir;

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn fixture() -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("volar-json-skipped-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(runs_dir().join("circle.avl"), dir.join("circle.avl")).unwrap();
    let one = std::fs::read_to_string(runs_dir().join("circle.run"))
        .unwrap()
        .replace("\r\n", "\n");
    let line = " alpha        ->  alpha       =   5.72958    \n";
    assert!(one.contains(line));
    let case = |n: usize, alpha: &str| {
        one.replace("Run case  1:", &format!("Run case  {n}:"))
            .replace(line, alpha)
    };
    let run = case(1, line)
        + &case(2, " alpha        ->  CL          =   9.00000    \n")
        + &case(3, line);
    std::fs::write(dir.join("circle.run"), run).unwrap();
    dir
}

#[test]
fn failed_trims_are_skipped() {
    let dir = fixture();
    let mut checked = 0;
    for args in [
        &["solve"][..],
        &["derivs"],
        &["derivs", "--body"],
        &["derivs", "--mixed"],
        &["hinge"],
        &["shear"],
        &["trim"],
    ] {
        let mut all = args.to_vec();
        all.extend(["--json", "--case", "all", "circle.avl"]);
        let out = volar(&dir, &all);
        assert_eq!(out.status.code(), Some(1), "{all:?}: {}", text(&out.stderr));
        assert_eq!(text(&out.stderr), "", "{all:?}");
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        let cases: Vec<u64> = v["cases"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["case"].as_u64().unwrap())
            .collect();
        assert_eq!(cases, [1, 3], "{all:?}");
        let skipped = v["skipped"].as_array().unwrap();
        assert_eq!(skipped.len(), 1, "{all:?}");
        assert_eq!(skipped[0]["case"], 2, "{all:?}");
        let why = skipped[0]["message"].as_str().unwrap();
        assert!(
            why.starts_with("run case 2 of circle.run: Cannot trim.  Alpha too large.  a =   "),
            "{all:?}: {why}"
        );
        // The same message as the text output's.
        let mut plain = args.to_vec();
        plain.extend(["--case", "2", "circle.avl"]);
        let out = volar(&dir, &plain);
        assert_eq!(out.status.code(), Some(1), "{plain:?}");
        assert_eq!(
            text(&out.stderr),
            format!("volar {}: {why}\n", args[0]),
            "{plain:?}"
        );
        checked += 1;
    }
    assert_eq!(checked, 7);
    std::fs::remove_dir_all(&dir).unwrap();
}
