//! T1515: `volar fmt -q` and `volar stl -q` leave out the `.avl` file's
//! warnings on stderr, as the solving commands' `-q` does.
//!
//! - `volar fmt` on b737.avl without its airfoil file a1.dat: without
//!   `-q` stderr holds one `b737.avl:LINE: warning: airfoil file not
//!   found: a1.dat ...` line per section that names it; with `-q` (or
//!   `--quiet`) nothing, and stdout is the same byte for byte.
//! - `volar stl` on suprabad.avl (its body file is missing, so AVL drops
//!   the body: one warning; the surfaces still mesh): the warning without
//!   `-q`, none with it, the same file byte for byte and the same summary
//!   line.
//! - A refused file is still an error with `-q` (exit 1, the error line).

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

/// b737.avl alone in a fresh folder (no a1.dat beside it).
fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("volar-quiet-{tag}-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::copy(runs_dir().join("b737.avl"), d.join("b737.avl")).unwrap();
    d
}

/// The airfoil warnings of `stderr`.
fn airfoil_warnings(stderr: &[u8]) -> Vec<String> {
    text(stderr)
        .lines()
        .filter(|l| {
            l.starts_with("b737.avl:") && l.contains(": warning: airfoil file not found: a1.dat")
        })
        .map(String::from)
        .collect()
}

/// The number of AFILE lines naming a1.dat in b737.avl.
fn a1_lines() -> usize {
    std::fs::read_to_string(runs_dir().join("b737.avl"))
        .unwrap()
        .lines()
        .zip(
            std::fs::read_to_string(runs_dir().join("b737.avl"))
                .unwrap()
                .lines()
                .skip(1),
        )
        .filter(|(k, next)| {
            k.trim_start().to_ascii_uppercase().starts_with("AFIL") && next.contains("a1.dat")
        })
        .count()
}

#[test]
fn fmt_quiet_drops_the_warnings() {
    let d = scratch("fmt");
    let loud = volar(&d, &["fmt", "b737.avl"]);
    assert_eq!(loud.status.code(), Some(0), "{}", text(&loud.stderr));
    let n = a1_lines();
    assert!(n > 0);
    assert_eq!(
        airfoil_warnings(&loud.stderr).len(),
        n,
        "{}",
        text(&loud.stderr)
    );
    for q in ["-q", "--quiet"] {
        let quiet = volar(&d, &["fmt", "b737.avl", q]);
        assert_eq!(quiet.status.code(), Some(0));
        assert_eq!(text(&quiet.stderr), "", "{q}");
        assert_eq!(quiet.stdout, loud.stdout, "{q}");
    }
    // A refused file still fails with its error.
    std::fs::write(d.join("refused.avl"), "Title\n").unwrap();
    let refused = volar(&d, &["fmt", "refused.avl", "-q"]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(
        text(&refused.stderr).contains("error"),
        "{}",
        text(&refused.stderr)
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn stl_quiet_drops_the_warnings() {
    let d = std::env::temp_dir().join(format!("volar-quiet-stl-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        if p.is_file() {
            std::fs::copy(&p, d.join(p.file_name().unwrap())).unwrap();
        }
    }
    let warnings = |stderr: &[u8]| -> Vec<String> {
        text(stderr)
            .lines()
            .filter(|l| l.contains(": warning: "))
            .map(String::from)
            .collect()
    };
    let loud = volar(&d, &["stl", "suprabad.avl", "-o", "loud.stl"]);
    assert_eq!(loud.status.code(), Some(0), "{}", text(&loud.stderr));
    let w = warnings(&loud.stderr);
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(
        w[0].starts_with("suprabad.avl:20: warning: body \"Fuse pod\" dropped"),
        "{w:?}"
    );
    let quiet = volar(&d, &["stl", "suprabad.avl", "-o", "quiet.stl", "-q"]);
    assert_eq!(quiet.status.code(), Some(0));
    let err = text(&quiet.stderr);
    assert!(warnings(&quiet.stderr).is_empty(), "{err}");
    // Everything else on stderr stays, the file named as given.
    let rest = |s: &str, name: &str| {
        s.lines()
            .filter(|l| !l.contains(": warning: "))
            .map(|l| l.replacen(name, "OUT", 1))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        rest(&err, "quiet.stl"),
        rest(&text(&loud.stderr), "loud.stl")
    );
    assert!(
        err.lines()
            .any(|l| l.starts_with("volar stl: wrote quiet.stl: ")),
        "{err}"
    );
    assert_eq!(
        std::fs::read(d.join("quiet.stl")).unwrap(),
        std::fs::read(d.join("loud.stl")).unwrap()
    );
    let _ = std::fs::remove_dir_all(&d);
}
