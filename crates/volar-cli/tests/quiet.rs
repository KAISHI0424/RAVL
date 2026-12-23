//! T916: `--quiet` (`-q`) in solve, derivs, hinge, shear, trim and modes
//! leaves out the `.avl` and `.run` files' warnings on stderr.
//!
//! - bd.avl without its airfoil and body files (7 warnings) and a `.run`
//!   file with an unknown parameter (1 warning): without `--quiet` stderr
//!   is exactly the warning lines `volar check` prints, in order; with it
//!   stderr is empty, stdout and the exit code unchanged.
//! - Errors are still printed with `--quiet`.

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

/// bd's `.avl`, `.run` and `.mass` alone (no airfoil or body files), its
/// `.run` file's first `beta` parameter line renamed to an unknown one.
fn fixture() -> PathBuf {
    let d = std::env::temp_dir().join(format!("volar-quiet-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for ext in ["avl", "run", "mass"] {
        std::fs::copy(
            runs_dir().join(format!("bd.{ext}")),
            d.join(format!("bd.{ext}")),
        )
        .unwrap();
    }
    let run = std::fs::read_to_string(d.join("bd.run")).unwrap();
    let edited = run.replacen(" beta      =   0.00000", " zzzz      =   1.0", 1);
    assert_ne!(edited, run);
    std::fs::write(d.join("bd.run"), edited).unwrap();
    d
}

#[test]
fn warnings_left_out() {
    let dir = fixture();
    let check = text(&volar(&dir, &["check", "bd.avl"]).stdout);
    let warnings: String = check
        .lines()
        .filter(|l| l.contains(": warning: "))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_eq!(warnings.lines().count(), 8, "{check}");
    assert_eq!(
        warnings
            .lines()
            .filter(|l| l.starts_with("bd.run:"))
            .count(),
        1
    );
    for cmd in [
        &["solve"][..],
        &["derivs", "--body"],
        &["hinge"],
        &["shear"],
        &["trim"],
        &["modes", "--case", "2"],
    ] {
        let mut args = cmd.to_vec();
        args.push("bd.avl");
        let loud = volar(&dir, &args);
        assert_eq!(text(&loud.stderr), warnings, "{cmd:?}");
        for q in ["--quiet", "-q"] {
            let mut a = args.clone();
            a.push(q);
            let quiet = volar(&dir, &a);
            assert_eq!(text(&quiet.stderr), "", "{cmd:?} {q}");
            assert_eq!(quiet.stdout, loud.stdout, "{cmd:?} {q}");
            assert_eq!(quiet.status.code(), loud.status.code(), "{cmd:?} {q}");
            assert!(!quiet.stdout.is_empty(), "{cmd:?}");
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn errors_still_printed() {
    let dir = runs_dir();
    for cmd in ["solve", "derivs", "hinge", "shear", "trim", "modes"] {
        let out = volar(&dir, &[cmd, "missing.avl", "--quiet"]);
        assert_eq!(out.status.code(), Some(1), "{cmd}");
        let err = text(&out.stderr);
        assert!(
            err.starts_with(&format!("volar {cmd}: can't read missing.avl: ")),
            "{cmd}: {err}"
        );
    }
    let out = volar(&dir, &["solve", "vanilla.avl", "--case", "9", "-q"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        "volar solve: vanilla.run: run case 9 does not exist (5 read)\n"
    );
}
