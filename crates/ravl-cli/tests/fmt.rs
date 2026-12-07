//! T624: `ravl fmt <file.avl>` prints the file rewritten by `write_avl`.
//!
//! On every sample and every scenario file: the exit code is `ravl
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
use ravl_io::avl::{AvlFile, Body, Surface};
use ravl_testdata::{runs_dir, workspace_root};

fn ravl(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("ravl")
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

/// The warning lines of `ravl check`'s stdout.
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
        let fmt = ravl(&dir, &["fmt", &name]);
        let check = ravl(&dir, &["check", &name]);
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
        let original = ravl_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
        if !fmt.status.success() {
            // Only a value the writer can't put in a file AVL reads back.
            assert!(fmt.stdout.is_empty(), "{what}");
            let tail = String::from_utf8(fmt.stderr[warnings.len()..].to_vec()).unwrap();
            assert_eq!(fmt.stderr[..warnings.len()], warnings[..], "{what}");
            unwritable.push(format!("{name}: {tail}"));
            continue;
        }
        assert_eq!(fmt.stderr, warnings, "{what}");
        let latin1 = ravl_io::text::decode(&bytes).latin1;
        latin1_files += usize::from(latin1);
        // The output is read the same way as the input (Latin-1 stays
        // Latin-1) and gives the same model.
        assert_eq!(ravl_io::text::decode(&fmt.stdout).latin1, latin1, "{what}");
        let back = ravl_geom::input::load_avl_bytes(&fmt.stdout, &dir)
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(kept(&back), kept(&original), "{what}");
        for w in &back.warnings {
            assert!(
                !w.message.starts_with("line ignored") && !w.message.starts_with("misplaced line"),
                "{what}: {w:?}"
            );
        }
        // Formatting the output gives the output.
        let again = ravl_io::avl::write_avl(&back).unwrap();
        let again = ravl_io::text::latin1_bytes(&again)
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
            "c08_nan.avl: ravl fmt: can't write c08_nan.avl in RAVL's layout: \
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
    let out = ravl(&runs_dir(), &["fmt", "vanilla.avl"]);
    assert!(out.status.success());
    assert!(out.stderr.is_empty());
    let expected = std::fs::read_to_string(
        workspace_root().join("crates/ravl-cli/tests/snapshots/fmt-vanilla.avl"),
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
    let out = ravl(&dir, &["fmt", "no-such-file.avl"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        format!("ravl fmt: can't read no-such-file.avl: {os}\n")
    );
}

#[test]
fn usage_errors() {
    let dir = runs_dir();
    let out = ravl(&dir, &["fmt"]);
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(
        err.starts_with("error: the following required arguments were not provided:\n  <FILE>\n"),
        "{err}"
    );
    assert!(err.contains("Usage: ravl fmt <FILE>"), "{err}");
    let out = ravl(&dir, &["fmt", "a.avl", "b.avl"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .starts_with("error: unexpected argument 'b.avl'"),
    );
}
