//! T624: `volar fmt <file.avl>` prints the file rewritten by `write_avl`.
//!
//! On every sample and every scenario file: the exit code is `volar
//! check`'s (apart from the one file the writer refuses); a refused file
//! gives check's exact error on stderr and nothing on stdout; a loaded file
//! gives check's warning lines on stderr, and its output reads back (in the
//! file's folder, so AFILE/BFILE paths resolve) as the same model, gives no
//! warning about the layout, and formats to itself byte for byte. Exact
//! output for vanilla, exact messages for a missing file and the file the
//! writer refuses.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_io::avl::{AvlFile, Body, Surface};
use volar_testdata::{runs_dir, workspace_root};

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

/// Every sample `.avl` file and every scenario file, as (folder, name).
fn every_file() -> Vec<(PathBuf, String)> {
    let mut dirs = vec![runs_dir()];
    let quirks = workspace_root().join("tests/data/avl-quirks");
    let mut subs: Vec<PathBuf> = std::fs::read_dir(&quirks)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    subs.sort();
    dirs.extend(subs);
    let mut out = Vec::new();
    for dir in dirs {
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.ends_with(".avl"))
            .collect();
        names.sort();
        out.extend(names.into_iter().map(|n| (dir.clone(), n)));
    }
    out
}

fn placeless(s: &Surface) -> Surface {
    let mut s = s.clone();
    s.line = 0;
    s.closed_at = None;
    for sec in &mut s.sections {
        sec.line = 0;
    }
    s
}

fn placeless_body(b: &Body) -> Body {
    let mut b = b.clone();
    b.line = 0;
    for f in &mut b.files {
        f.line = 0;
    }
    b
}

/// What a written file keeps: no file positions, warnings or dropped
/// bodies.
fn kept(f: &AvlFile) -> AvlFile {
    AvlFile {
        header: f.header.clone(),
        surfaces: f.surfaces.iter().map(placeless).collect(),
        bodies: f.bodies.iter().map(placeless_body).collect(),
        warnings: Vec::new(),
        dropped_bodies: Vec::new(),
    }
}

/// The warning lines of `volar check`'s stdout.
fn check_warnings(stdout: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for line in stdout.split_inclusive(|&b| b == b'\n') {
        if line.windows(11).any(|w| w == b": warning: ") {
            out.extend_from_slice(line);
        }
    }
    out
}

#[test]
fn every_sample_and_scenario_file() {
    let (mut loaded, mut refused, mut warned, mut latin1_files) = (0, 0, 0, 0);
    let mut unwritable = Vec::new();
    for (dir, name) in every_file() {
        let what = dir.join(&name).display().to_string();
        let fmt = volar(&dir, &["fmt", &name]);
        let check = volar(&dir, &["check", &name]);
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        if !check.status.success() {
            // Refused: check's own error, nothing on stdout.
            assert_eq!(fmt.status.code(), Some(1), "{what}");
            assert!(fmt.stdout.is_empty(), "{what}");
            assert_eq!(fmt.stderr, check.stderr, "{what}");
            refused += 1;
            continue;
        }
        let warnings = check_warnings(&check.stdout);
        warned += usize::from(!warnings.is_empty());
        let original = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
        if !fmt.status.success() {
            // Only a value the writer can't put in a file AVL reads back.
            assert!(fmt.stdout.is_empty(), "{what}");
            let tail = String::from_utf8(fmt.stderr[warnings.len()..].to_vec()).unwrap();
            assert_eq!(fmt.stderr[..warnings.len()], warnings[..], "{what}");
            unwritable.push(format!("{name}: {tail}"));
            continue;
        }
        assert_eq!(fmt.stderr, warnings, "{what}");
        let latin1 = volar_io::text::decode(&bytes).latin1;
        latin1_files += usize::from(latin1);
        // The output is read the same way as the input (Latin-1 stays
        // Latin-1) and gives the same model.
        assert_eq!(volar_io::text::decode(&fmt.stdout).latin1, latin1, "{what}");
        let back = volar_geom::input::load_avl_bytes(&fmt.stdout, &dir)
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(kept(&back), kept(&original), "{what}");
        for w in &back.warnings {
            assert!(
                !w.message.starts_with("line ignored") && !w.message.starts_with("misplaced line"),
                "{what}: {w:?}"
            );
        }
        // Formatting the output gives the output.
        let again = volar_io::avl::write_avl(&back).unwrap();
        let again = volar_io::text::latin1_bytes(&again)
            .filter(|_| latin1)
            .unwrap_or_else(|| again.into_bytes());
        assert_eq!(again, fmt.stdout, "{what}");
        loaded += 1;
    }
    println!(
        "{loaded} formatted ({warned} with warnings, {latin1_files} Latin-1), \
         {refused} refused"
    );
    assert_eq!(
        unwritable,
        [
            "c08_nan.avl: volar fmt: can't write c08_nan.avl in VOLAR's layout: \
          CDCL is not a finite number\n"
        ]
    );
    assert!(loaded >= 400, "{loaded}");
    assert!(refused >= 50, "{refused}");
    assert!(warned >= 20, "{warned}");
    assert!(latin1_files >= 1, "{latin1_files}");
}

#[test]
fn vanilla_is_exact() {
    let out = volar(&runs_dir(), &["fmt", "vanilla.avl"]);
    assert!(out.status.success());
    assert!(out.stderr.is_empty());
    let expected = std::fs::read_to_string(
        workspace_root().join("crates/volar-cli/tests/snapshots/fmt-vanilla.avl"),
    )
    .unwrap()
    .replace("\r\n", "\n");
    assert_eq!(String::from_utf8(out.stdout).unwrap(), expected);
}

#[test]
fn a_missing_file() {
    let dir = runs_dir();
    let os = std::fs::read(dir.join("no-such-file.avl"))
        .unwrap_err()
        .to_string();
    let out = volar(&dir, &["fmt", "no-such-file.avl"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        format!("volar fmt: can't read no-such-file.avl: {os}\n")
    );
}

#[test]
fn usage_errors() {
    let dir = runs_dir();
    let out = volar(&dir, &["fmt"]);
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(
        err.starts_with("error: the following required arguments were not provided:\n  <FILE>\n"),
        "{err}"
    );
    assert!(err.contains("Usage: volar fmt <FILE>"), "{err}");
    let out = volar(&dir, &["fmt", "a.avl", "b.avl"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .starts_with("error: unexpected argument 'b.avl'"),
    );
}

/// A fresh folder holding a copy of every file of the samples' folder.
fn copy_of_runs(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volar-fmt-{}-{tag}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        if p.is_file() {
            std::fs::copy(&p, dir.join(p.file_name().unwrap())).unwrap();
        }
    }
    dir
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

/// T625: `--check` and `--write` on vanilla, step by step.
#[test]
fn check_and_write_vanilla() {
    let dir = copy_of_runs("vanilla");
    let original = std::fs::read(dir.join("vanilla.avl")).unwrap();
    let printed = volar(&dir, &["fmt", "vanilla.avl"]).stdout;
    assert_ne!(printed, original);

    // An unformatted file: --check says so, changes nothing.
    let out = volar(&dir, &["fmt", "--check", "vanilla.avl"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(text(&out.stderr), "volar fmt: vanilla.avl would change\n");
    assert_eq!(std::fs::read(dir.join("vanilla.avl")).unwrap(), original);
    assert!(!dir.join("vanilla.avl.bak").exists());

    // --write keeps the original in vanilla.avl.bak and writes what plain
    // `volar fmt` prints.
    let out = volar(&dir, &["fmt", "vanilla.avl", "--write"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty());
    assert_eq!(
        text(&out.stderr),
        "volar fmt: rewrote vanilla.avl (the original is in vanilla.avl.bak)\n"
    );
    assert_eq!(
        std::fs::read(dir.join("vanilla.avl.bak")).unwrap(),
        original
    );
    assert_eq!(std::fs::read(dir.join("vanilla.avl")).unwrap(), printed);

    // A formatted file: --check and --write are silent and change nothing.
    for flag in ["--check", "--write"] {
        let out = volar(&dir, &["fmt", flag, "vanilla.avl"]);
        assert_eq!(out.status.code(), Some(0), "{flag}");
        assert!(out.stdout.is_empty(), "{flag}");
        assert!(out.stderr.is_empty(), "{flag}: {}", text(&out.stderr));
        assert_eq!(std::fs::read(dir.join("vanilla.avl")).unwrap(), printed);
        assert_eq!(
            std::fs::read(dir.join("vanilla.avl.bak")).unwrap(),
            original
        );
    }

    // An old backup is never overwritten.
    std::fs::write(dir.join("vanilla.avl"), &original).unwrap();
    std::fs::write(dir.join("vanilla.avl.bak"), b"older backup").unwrap();
    let out = volar(&dir, &["fmt", "--write", "vanilla.avl"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        "volar fmt: vanilla.avl.bak exists; move it away to rewrite vanilla.avl\n"
    );
    assert_eq!(std::fs::read(dir.join("vanilla.avl")).unwrap(), original);
    assert_eq!(
        std::fs::read(dir.join("vanilla.avl.bak")).unwrap(),
        b"older backup"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// T625 on every sample: `--write` then `--check` passes and the file is
/// what plain `volar fmt` printed; refused files and the unwritable one are
/// left alone with no backup; `--check`'s exit code says whether the file
/// equals its formatted text.
#[test]
fn check_and_write_every_sample() {
    let dir = copy_of_runs("all");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    let (mut rewritten, mut left) = (0, 0);
    for name in &names {
        let original = std::fs::read(dir.join(name)).unwrap();
        let print = volar(&dir, &["fmt", name]);
        let check = volar(&dir, &["fmt", "--check", name]);
        let write = volar(&dir, &["fmt", "--write", name]);
        let bak = dir.join(format!("{name}.bak"));
        if !print.status.success() {
            // Refused or unwritable: same stderr in every mode, nothing
            // touched.
            for out in [&check, &write] {
                assert_eq!(out.status.code(), Some(1), "{name}");
                assert_eq!(out.stderr, print.stderr, "{name}");
                assert!(out.stdout.is_empty(), "{name}");
            }
            assert_eq!(std::fs::read(dir.join(name)).unwrap(), original, "{name}");
            assert!(!bak.exists(), "{name}");
            left += 1;
            continue;
        }
        let same = print.stdout == original;
        assert_eq!(
            check.status.code(),
            Some(if same { 0 } else { 1 }),
            "{name}"
        );
        assert_eq!(write.status.code(), Some(0), "{name}");
        assert_eq!(
            std::fs::read(dir.join(name)).unwrap(),
            print.stdout,
            "{name}"
        );
        assert_eq!(bak.exists(), !same, "{name}");
        if !same {
            assert_eq!(std::fs::read(&bak).unwrap(), original, "{name}");
            rewritten += 1;
        }
        let again = volar(&dir, &["fmt", "--check", name]);
        assert_eq!(
            again.status.code(),
            Some(0),
            "{name}: {}",
            text(&again.stderr)
        );
    }
    println!("{rewritten} rewritten, {left} left alone");
    assert!(rewritten >= 30, "{rewritten}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// T625: an unreadable file, and both flags at once.
#[test]
fn check_and_write_errors() {
    let dir = runs_dir();
    let os = std::fs::read(dir.join("no-such-file.avl"))
        .unwrap_err()
        .to_string();
    for flag in ["--check", "--write"] {
        let out = volar(&dir, &["fmt", flag, "no-such-file.avl"]);
        assert_eq!(out.status.code(), Some(1), "{flag}");
        assert!(out.stdout.is_empty());
        assert_eq!(
            text(&out.stderr),
            format!("volar fmt: can't read no-such-file.avl: {os}\n")
        );
        assert!(!dir.join("no-such-file.avl.bak").exists());
    }
    let out = volar(&dir, &["fmt", "--check", "--write", "vanilla.avl"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        text(&out.stderr)
            .starts_with("error: the argument '--check' cannot be used with '--write'\n"),
        "{}",
        text(&out.stderr)
    );
}
