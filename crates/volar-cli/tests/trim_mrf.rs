//! T902: `volar trim --mrf DIR` writes AVL's machine-readable files of each
//! trimmed case (`ft-N.txt`, `st-N.txt`, `sb-N.txt`, `sm-N.txt`,
//! `fn-N.txt`, `fs-N.txt` for run case N) into a folder, as
//! `volar solve --mrf` does.
//!
//! - plane case 1 and bd case 2 (both need trim): every file equals the
//!   one `volar solve --mrf` writes for the same case byte for byte, and
//!   the listing on stdout is unchanged by `--mrf`.
//! - `--case all` writes every case's files (vanilla's five cases).
//! - A folder that can't be made: the exact message, exit code 1;
//!   `--json` can't go with `--mrf`.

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

/// A fresh scratch folder path for this test (removed first).
fn scratch(tag: &str) -> PathBuf {
    // A counter keeps parallel tests that use the same tag apart.
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!(
        "volar-trim-mrf-{}-{n}-{tag}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    d
}

const KINDS: [&str; 6] = ["ft", "st", "sb", "sm", "fn", "fs"];

/// The file names in `dir`, sorted.
fn names(dir: &Path) -> Vec<String> {
    let mut n: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    n.sort();
    n
}

/// `volar <command> FILE --case CASE --mrf DIR`: (stdout, the folder).
fn with_mrf(dir: &Path, command: &str, file: &str, case: &str) -> (Output, PathBuf) {
    let out_dir = scratch(&format!("{command}-{file}-{case}"));
    let mrf = format!("--mrf={}", out_dir.display());
    let out = volar(dir, &[command, file, "--case", case, &mrf]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{command} {file} {case}: {}",
        text(&out.stderr)
    );
    (out, out_dir)
}

#[test]
fn files_equal_solves() {
    let dir = runs_dir();
    for (file, case) in [("plane.avl", "1"), ("bd.avl", "2")] {
        let at = format!("{file} case {case}");
        let (trim, trim_dir) = with_mrf(&dir, "trim", file, case);
        let (_, solve_dir) = with_mrf(&dir, "solve", file, case);
        let plain = volar(&dir, &["trim", file, "--case", case]);
        assert_eq!(trim.stdout, plain.stdout, "{at}: stdout unchanged");
        let mut want: Vec<String> = KINDS.iter().map(|k| format!("{k}-{case}.txt")).collect();
        want.sort();
        assert_eq!(names(&trim_dir), want, "{at}");
        assert_eq!(names(&solve_dir), want, "{at}");
        for name in &want {
            let a = std::fs::read(trim_dir.join(name)).unwrap();
            let b = std::fs::read(solve_dir.join(name)).unwrap();
            assert!(!a.is_empty(), "{at} {name}");
            assert!(a == b, "{at} {name}: differs from volar solve's");
        }
        std::fs::remove_dir_all(&trim_dir).unwrap();
        std::fs::remove_dir_all(&solve_dir).unwrap();
    }
}

#[test]
fn every_case_of_vanilla() {
    let dir = runs_dir();
    let (_, all) = with_mrf(&dir, "trim", "vanilla.avl", "all");
    let mut want: Vec<String> = (1..=5)
        .flat_map(|n| KINDS.iter().map(move |k| format!("{k}-{n}.txt")))
        .collect();
    want.sort();
    assert_eq!(names(&all), want);
    for n in ["1", "4"] {
        let (_, one) = with_mrf(&dir, "trim", "vanilla.avl", n);
        for name in names(&one) {
            let a = std::fs::read(all.join(&name)).unwrap();
            let b = std::fs::read(one.join(&name)).unwrap();
            assert!(a == b, "case {n} {name}");
        }
        std::fs::remove_dir_all(&one).unwrap();
    }
    std::fs::remove_dir_all(&all).unwrap();
}

#[test]
fn refusals() {
    let dir = runs_dir();
    let blocked = scratch("blocked");
    std::fs::write(&blocked, "a file, not a folder").unwrap();
    let target = blocked.join("sub");
    let mrf = format!("--mrf={}", target.display());
    let out = volar(&dir, &["trim", "plane.avl", &mrf]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    let err = text(&out.stderr);
    assert!(
        err.starts_with(&format!(
            "volar trim: can't make the folder {}: ",
            target.display()
        )),
        "{err}"
    );
    assert_eq!(err.lines().count(), 1, "{err}");
    std::fs::remove_file(&blocked).unwrap();
    let out = volar(&dir, &["trim", "plane.avl", "--json", "--mrf=x"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stdout).is_empty());
}
