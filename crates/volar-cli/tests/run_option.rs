//! T903: `--run FILE` reads the run cases from that file instead of the
//! `.run` file beside the `.avl` file, in solve, derivs, hinge, shear and
//! trim.
//!
//! - A copy of vanilla.run under another name (in another folder) gives
//!   the same stdout and stderr as the default, every case, each command.
//! - The given file's warnings name it, with AVL's line number.
//! - A missing file gives the exact message and exit code 1 (without
//!   `--run` a missing `.run` is AVL's default case).
//! - test.avl (one run case in its own test.run) reads vanilla.run's five
//!   cases through `--run`; a case past them names the file given.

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

/// A fresh, empty scratch folder for this test.
fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-run-option-{}-{tag}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The five commands, each with the options that select its listing.
const COMMANDS: [&[&str]; 6] = [
    &["solve"],
    &["derivs"],
    &["derivs", "--body"],
    &["hinge"],
    &["shear"],
    &["trim"],
];

#[test]
fn a_copy_gives_the_same_output() {
    let dir = runs_dir();
    let other = scratch("copy");
    let copy = other.join("other-name.run");
    std::fs::copy(dir.join("vanilla.run"), &copy).unwrap();
    let run = format!("--run={}", copy.display());
    for cmd in COMMANDS {
        let mut args = cmd.to_vec();
        args.extend(["vanilla.avl", "--case", "all"]);
        let default = volar(&dir, &args);
        args.push(&run);
        let given = volar(&dir, &args);
        assert_eq!(default.status.code(), Some(0), "{cmd:?}");
        assert_eq!(given.status.code(), Some(0), "{cmd:?}");
        assert!(!default.stdout.is_empty(), "{cmd:?}");
        assert_eq!(given.stdout, default.stdout, "{cmd:?}");
        assert_eq!(given.stderr, default.stderr, "{cmd:?}");
    }
    std::fs::remove_dir_all(&other).unwrap();
}

#[test]
fn warnings_name_the_file_given() {
    let dir = runs_dir();
    let other = scratch("warn");
    let bad = other.join("odd.run");
    let original = std::fs::read_to_string(dir.join("vanilla.run")).unwrap();
    let edited = original.replacen(" alpha     =   8.24035", " zzzz      =   1.0", 1);
    assert_ne!(edited, original);
    std::fs::write(&bad, edited).unwrap();
    let run = format!("--run={}", bad.display());
    for cmd in COMMANDS {
        let mut args = cmd.to_vec();
        args.extend(["vanilla.avl", "--case", "2", &run]);
        let out = volar(&dir, &args);
        assert_eq!(out.status.code(), Some(0), "{cmd:?}: {}", text(&out.stderr));
        assert_eq!(
            text(&out.stderr),
            format!(
                "{}:15: warning: Ignoring unrecognized parameter: zzzz\n",
                bad.display()
            ),
            "{cmd:?}"
        );
    }
    std::fs::remove_dir_all(&other).unwrap();
}

#[test]
fn a_missing_file() {
    let dir = runs_dir();
    let missing = std::env::temp_dir().join(format!(
        "volar-run-option-{}-no-such.run",
        volar_testdata::test_id()
    ));
    let run = format!("--run={}", missing.display());
    for cmd in COMMANDS {
        let mut args = cmd.to_vec();
        args.extend(["test.avl", &run]);
        let out = volar(&dir, &args);
        assert_eq!(out.status.code(), Some(1), "{cmd:?}");
        assert_eq!(text(&out.stdout), "", "{cmd:?}");
        let err = text(&out.stderr);
        assert!(
            err.starts_with(&format!(
                "volar {}: can't read {}: ",
                cmd[0],
                missing.display()
            )),
            "{cmd:?}: {err}"
        );
        assert_eq!(err.lines().count(), 1, "{err}");
    }
}

#[test]
fn another_configuration_reads_the_file() {
    let dir = runs_dir();
    let other = scratch("other");
    let copy = other.join("five.run");
    std::fs::copy(dir.join("vanilla.run"), &copy).unwrap();
    let run = format!("--run={}", copy.display());
    let cases = |out: &Output| text(&out.stdout).matches(" Run case: ").count();
    let default = volar(&dir, &["solve", "test.avl", "--case", "all"]);
    let given = volar(&dir, &["solve", "test.avl", "--case", "all", &run]);
    assert_eq!(given.status.code(), Some(0), "{}", text(&given.stderr));
    assert_eq!((cases(&default), cases(&given)), (1, 5));
    let out = volar(&dir, &["solve", "test.avl", "--case", "6", &run]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        format!(
            "volar solve: {}: run case 6 does not exist (5 read)\n",
            copy.display()
        )
    );
    std::fs::remove_dir_all(&other).unwrap();
}
