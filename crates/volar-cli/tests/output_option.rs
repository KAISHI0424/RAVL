//! T904: `--output FILE` writes the listing (or JSON) to a file instead
//! of stdout in solve, derivs, hinge, shear and trim; an existing file is
//! refused unless `--force`.
//!
//! - vanilla (every case) and test: the file equals the stdout output byte
//!   for byte, text and JSON; nothing goes to stdout; stderr is the same.
//! - An existing file without `--force`: the exact message, exit code 1,
//!   and the file unchanged; with `--force` it is replaced.
//! - `--force` alone is a clap error (exit code 2); a path that can't be
//!   written gives the exact message and exit code 1.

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

/// A scratch file path for this test, removed first.
fn scratch(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "volar-output-{}-{tag}.txt",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_file(&p);
    p
}

/// Each command with the options that select its listing.
const COMMANDS: [&[&str]; 7] = [
    &["solve"],
    &["solve", "--json"],
    &["derivs", "--mixed"],
    &["hinge"],
    &["shear", "--json"],
    &["trim"],
    &["trim", "--json"],
];

#[test]
fn the_file_equals_stdout() {
    let dir = runs_dir();
    for (file, case) in [("vanilla.avl", "all"), ("test.avl", "1")] {
        for cmd in COMMANDS {
            let at = format!("{cmd:?} {file}");
            let mut args = cmd.to_vec();
            args.extend([file, "--case", case]);
            let plain = volar(&dir, &args);
            assert_eq!(plain.status.code(), Some(0), "{at}");
            assert!(!plain.stdout.is_empty(), "{at}");
            let out = scratch("same");
            let output = format!("--output={}", out.display());
            args.push(&output);
            let got = volar(&dir, &args);
            assert_eq!(got.status.code(), Some(0), "{at}: {}", text(&got.stderr));
            assert_eq!(text(&got.stdout), "", "{at}");
            assert_eq!(got.stderr, plain.stderr, "{at}");
            let written = std::fs::read(&out).unwrap();
            assert!(written == plain.stdout, "{at}: file differs from stdout");
            std::fs::remove_file(&out).unwrap();
        }
    }
}

#[test]
fn an_existing_file() {
    let dir = runs_dir();
    let out = scratch("existing");
    let output = format!("--output={}", out.display());
    for cmd in ["solve", "derivs", "hinge", "shear", "trim"] {
        std::fs::write(&out, "keep me\n").unwrap();
        let got = volar(&dir, &[cmd, "test.avl", &output]);
        assert_eq!(got.status.code(), Some(1), "{cmd}");
        assert_eq!(text(&got.stdout), "", "{cmd}");
        assert_eq!(
            text(&got.stderr),
            format!(
                "volar {cmd}: {} exists; add --force to replace it\n",
                out.display()
            ),
            "{cmd}"
        );
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "keep me\n", "{cmd}");
        let forced = volar(&dir, &[cmd, "test.avl", &output, "--force"]);
        assert_eq!(forced.status.code(), Some(0), "{cmd}");
        let plain = volar(&dir, &[cmd, "test.avl"]);
        assert!(std::fs::read(&out).unwrap() == plain.stdout, "{cmd}");
    }
    std::fs::remove_file(&out).unwrap();
}

#[test]
fn refusals() {
    let dir = runs_dir();
    for cmd in ["solve", "derivs", "hinge", "shear", "trim"] {
        let got = volar(&dir, &[cmd, "test.avl", "--force"]);
        assert_eq!(got.status.code(), Some(2), "{cmd}");
        assert_eq!(text(&got.stdout), "", "{cmd}");
        assert!(text(&got.stderr).contains("--output <FILE>"), "{cmd}");
    }
    let missing = std::env::temp_dir()
        .join(format!(
            "volar-output-{}-no-such-folder",
            volar_testdata::test_id()
        ))
        .join("out.txt");
    let output = format!("--output={}", missing.display());
    let got = volar(&dir, &["solve", "test.avl", &output]);
    assert_eq!(got.status.code(), Some(1));
    assert_eq!(text(&got.stdout), "");
    let err = text(&got.stderr);
    assert!(
        err.starts_with(&format!("volar solve: can't write {}: ", missing.display())),
        "{err}"
    );
    assert_eq!(err.lines().count(), 1, "{err}");
}
