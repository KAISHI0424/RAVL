//! T942: `volar loads --case all` or a list, with `--output DIR`, writes
//! one CSV per run case as `DIR/NAME_case<k>.csv` and lists the files.
//!
//! - vanilla `--case all`: five files, each byte for byte the single-case
//!   output of `volar loads --case k`, listed in order on stdout; DIR is
//!   made if missing.
//! - A list (`--case 3,1`) writes only those, in the order given.
//! - Without `--output`, several cases are refused with the exact message
//!   (exit code 1); an existing case file is refused without `--force`
//!   and replaced with it.
//! - tests/data/modefail: case 2's trim fails; it is named on stderr and
//!   skipped, case 1's file is written, exit code 1 with the summary.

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

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-loads-cases-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn single(dir: &Path, avl: &str, k: usize) -> String {
    let out = volar(dir, &["loads", avl, "--case", &k.to_string()]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    text(&out.stdout)
}

#[test]
fn every_case_gets_its_file() {
    let runs = runs_dir();
    let dir = scratch("all").join("nested");
    let d = dir.to_str().unwrap();
    let out = volar(&runs, &["loads", "vanilla.avl", "--case", "all", "-o", d]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(text(&out.stderr), "");
    let mut listed = String::new();
    for k in 1..=5 {
        let file = dir.join(format!("vanilla_case{k}.csv"));
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            single(&runs, "vanilla.avl", k),
            "case {k}"
        );
        listed.push_str(&format!("{}\n", file.display()));
    }
    assert_eq!(text(&out.stdout), listed);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 5);

    // Again: the files exist.
    let again = volar(&runs, &["loads", "vanilla.avl", "--case", "all", "-o", d]);
    assert_eq!(again.status.code(), Some(1));
    assert_eq!(
        text(&again.stderr),
        format!(
            "volar loads: can't write {}: it exists; add --force to replace it\n",
            dir.join("vanilla_case1.csv").display()
        )
    );
    std::fs::write(dir.join("vanilla_case4.csv"), "old").unwrap();
    let forced = volar(
        &runs,
        &["loads", "vanilla.avl", "--case", "all", "-o", d, "--force"],
    );
    assert_eq!(forced.status.code(), Some(0));
    assert_eq!(forced.stdout, out.stdout);
    assert_eq!(
        std::fs::read_to_string(dir.join("vanilla_case4.csv")).unwrap(),
        single(&runs, "vanilla.avl", 4)
    );
    std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
}

#[test]
fn a_list_writes_only_those() {
    let runs = runs_dir();
    let dir = scratch("list");
    let out = volar(
        &runs,
        &[
            "loads",
            "vanilla.avl",
            "--case",
            "3,1",
            "--output",
            dir.to_str().unwrap(),
            "--q",
            "50",
        ],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let files: Vec<PathBuf> = [3, 1]
        .iter()
        .map(|k| dir.join(format!("vanilla_case{k}.csv")))
        .collect();
    assert_eq!(
        text(&out.stdout),
        format!("{}\n{}\n", files[0].display(), files[1].display())
    );
    for (k, f) in [3, 1].iter().zip(&files) {
        let want = volar(
            &runs,
            &[
                "loads",
                "vanilla.avl",
                "--case",
                &k.to_string(),
                "--q",
                "50",
            ],
        );
        assert_eq!(std::fs::read(f).unwrap(), want.stdout, "case {k}");
    }
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn several_cases_need_a_folder() {
    let out = volar(&runs_dir(), &["loads", "vanilla.avl", "--case", "all"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(
        text(&out.stderr),
        "volar loads: several run cases need --output DIR: each case's loads go into \
         DIR/NAME_case<k>.csv\n"
    );
}

#[test]
fn a_failed_trim_is_skipped() {
    let src = workspace_root().join("tests/data/modefail");
    let solve = volar(&src, &["solve", "fail.avl", "--case", "all", "-q"]);
    let why = text(&solve.stderr)
        .lines()
        .find_map(|l| l.strip_prefix("volar solve: skipped ").map(String::from))
        .unwrap();
    let dir = scratch("fail");
    let out = volar(
        &src,
        &[
            "loads",
            "fail.avl",
            "--case",
            "all",
            "-o",
            dir.to_str().unwrap(),
        ],
    );
    assert_eq!(out.status.code(), Some(1));
    let file = dir.join("fail_case1.csv");
    assert_eq!(text(&out.stdout), format!("{}\n", file.display()));
    assert_eq!(
        text(&out.stderr),
        format!(
            "volar loads: skipped {why}\n\
             volar loads: 1 of 2 run cases failed to trim and was skipped\n"
        )
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        single(&src, "fail.avl", 1)
    );
    assert!(!dir.join("fail_case2.csv").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}
