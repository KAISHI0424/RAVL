//! T114, T115: `volar run FILE.run [--avl FILE.avl] [--json]` runs every run
//! case of a run-case file on its configuration (`NAME.avl` beside
//! `NAME.run` by default) and prints AVL's total forces of each.
//!
//! - It prints what `volar solve NAME.avl --case all --run FILE.run` prints
//!   (text and JSON, stdout, stderr with `volar run:` for `volar solve:`,
//!   exit code), on plane, vanilla, supra, bd and test.
//! - plane's totals are AVL's FT listing (`reference/outputs/plane/text/
//!   ft-1.txt`) to every printed digit (a printed zero may differ in sign:
//!   VOLAR trims from a fresh session).
//! - `--avl` names another configuration; the errors are exact.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::{outputs_dir, runs_dir};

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

#[test]
fn run_is_solve_case_all() {
    let dir = runs_dir();
    for name in ["plane", "vanilla", "supra", "bd", "test"] {
        let (run, avl) = (format!("{name}.run"), format!("{name}.avl"));
        for json in [false, true] {
            let mut a = vec!["run", run.as_str()];
            let mut b = vec![
                "solve",
                avl.as_str(),
                "--case",
                "all",
                "--run",
                run.as_str(),
            ];
            if json {
                a.push("--json");
                b.push("--json");
            }
            let (got, want) = (volar(&dir, &a), volar(&dir, &b));
            assert_eq!(got.status.code(), want.status.code(), "{name} {json}");
            assert_eq!(
                got.status.code(),
                Some(0),
                "{name} {json}: {}",
                text(&got.stderr)
            );
            assert!(!got.stdout.is_empty(), "{name} {json}");
            assert_eq!(got.stdout, want.stdout, "{name} {json}");
            assert_eq!(
                text(&got.stderr),
                text(&want.stderr).replace("volar solve:", "volar run:"),
                "{name} {json}"
            );
        }
    }
}

#[test]
fn plane_totals_are_avls() {
    let dir = runs_dir();
    let out = volar(&dir, &["run", "plane.run"]);
    assert_eq!(out.status.code(), Some(0));
    let avl = std::fs::read_to_string(outputs_dir().join("plane/text/ft-1.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let unsigned = |s: &str| s.replace("-0.00000", " 0.00000");
    let got = text(&out.stdout);
    assert_eq!(got.lines().count(), avl.lines().count());
    assert_eq!(unsigned(&got), unsigned(&avl));
    // Only zeros differ, and only in sign.
    let differ = got.lines().zip(avl.lines()).filter(|(a, b)| a != b).count();
    assert!(differ <= 8, "{differ}");
}

#[test]
fn avl_option_and_errors() {
    let dir = runs_dir();
    // vanilla's run cases on a copy of vanilla.avl under another name.
    let scratch = std::env::temp_dir().join(format!("volar-run-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).unwrap();
    for f in ["vanilla.avl", "vanilla.run", "sd7037.dat"] {
        std::fs::copy(dir.join(f), scratch.join(f)).unwrap();
    }
    std::fs::rename(scratch.join("vanilla.avl"), scratch.join("other.avl")).unwrap();
    let got = volar(&scratch, &["run", "vanilla.run", "--avl", "other.avl"]);
    let want = volar(&dir, &["run", "vanilla.run"]);
    assert_eq!(got.status.code(), Some(0), "{}", text(&got.stderr));
    assert_eq!(got.stdout, want.stdout);

    // Without --avl there is no vanilla.avl beside it now.
    let out = volar(&scratch, &["run", "vanilla.run"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(
        text(&out.stderr).starts_with("volar run: can't read vanilla.avl: "),
        "{}",
        text(&out.stderr)
    );
    // A missing run file.
    let out = volar(&dir, &["run", "nosuch.run", "--avl", "vanilla.avl"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out.stderr).starts_with("volar run: can't read nosuch.run: "),
        "{}",
        text(&out.stderr)
    );
    // --output writes the text there.
    let out_file = scratch.join("out.txt");
    let out = volar(
        &scratch,
        &[
            "run",
            "vanilla.run",
            "--avl",
            "other.avl",
            "--output",
            out_file.to_str().unwrap(),
        ],
    );
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty());
    assert_eq!(std::fs::read(&out_file).unwrap(), want.stdout);
    let again = volar(
        &scratch,
        &[
            "run",
            "vanilla.run",
            "--avl",
            "other.avl",
            "--output",
            out_file.to_str().unwrap(),
        ],
    );
    assert_eq!(again.status.code(), Some(1));
    let out = volar(&scratch, &["run", "vanilla.run", "--force"]);
    assert_eq!(out.status.code(), Some(2));
    std::fs::remove_dir_all(&scratch).unwrap();
}
