//! T1211: `volar loads --json --case all -o DIR` writes one
//! `NAME_caseK.json` per run case, each equal to `volar loads --json
//! --case K` byte for byte; an existing file is refused without
//! `--force`.
//! - T1213: without `-o` the refusal names the JSON files.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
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

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-loads-json-cases-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in ["vanilla.avl", "vanilla.run", "vanilla.mass"] {
        if runs_dir().join(f).is_file() {
            std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
        }
    }
    d
}

#[test]
fn each_case_file_is_the_single_case_json() {
    let d = scratch("files");
    let all = [
        "loads",
        "vanilla.avl",
        "--json",
        "--case",
        "all",
        "-o",
        "out",
    ];
    let out = volar(&d, &all);
    let err = text(&out.stderr);
    // Every case of vanilla.run is written (or named as skipped).
    let listed: Vec<String> = text(&out.stdout).lines().map(String::from).collect();
    assert!(!listed.is_empty(), "{err}");
    let sep = std::path::MAIN_SEPARATOR;
    for line in &listed {
        let k = line
            .strip_prefix(&format!("out{sep}vanilla_case"))
            .and_then(|r| r.strip_suffix(".json"))
            .unwrap_or_else(|| panic!("{line}"));
        let single = volar(&d, &["loads", "vanilla.avl", "--json", "--case", k]);
        assert_eq!(single.status.code(), Some(0), "case {k}");
        let file = std::fs::read_to_string(d.join(line)).unwrap();
        assert_eq!(file, text(&single.stdout), "case {k}");
        let v: serde_json::Value = serde_json::from_str(&file).unwrap();
        assert_eq!(v["case"].to_string(), k);
    }
    // Again: refused without --force.
    let again = volar(&d, &all);
    assert_eq!(again.status.code(), Some(1));
    assert_eq!(text(&again.stdout), "");
    assert!(
        text(&again.stderr).ends_with(&format!(
            "volar loads: can't write {}: it exists; add --force to replace it\n",
            listed[0]
        )),
        "{}",
        text(&again.stderr)
    );
    let forced = volar(&d, &[&all[..], &["--force"]].concat());
    assert_eq!(text(&forced.stdout), text(&out.stdout));
    // The CSV files of the same run are .csv, not .json.
    let csv = volar(&d, &["loads", "vanilla.avl", "--case", "all", "-o", "csv"]);
    assert!(text(&csv.stdout).lines().all(|l| l.ends_with(".csv")));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn several_cases_without_a_folder_name_the_json_files() {
    let d = scratch("refused");
    for (json, ext) in [(true, "json"), (false, "csv")] {
        let mut args = vec!["loads", "vanilla.avl", "--case", "all"];
        if json {
            args.push("--json");
        }
        let out = volar(&d, &args);
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(text(&out.stdout), "");
        assert_eq!(
            text(&out.stderr),
            format!(
                "volar loads: several run cases need --output DIR: each case's loads go into \
                 DIR/NAME_case<k>.{ext}\n"
            )
        );
    }
}
