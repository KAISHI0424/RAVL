//! T941: `volar check --solve` solves every run case after the file checks
//! and reports what went wrong as diagnostic lines.
//!
//! - Every sample `.avl` file: stdout is `volar check`'s output byte for
//!   byte plus one summary line, `NAME: solved N run case(s), 0 failed,
//!   0 warnings` (N the `.run` file's cases, or AVL's one default case),
//!   exit code 0.
//! - tests/data/modefail: its case 2 fails to trim: the line
//!   `fail.run: run case 2: error: <AVL's message>` (the message
//!   `volar solve` names for the skipped case), the summary, exit code 1.
//! - T995's 3e-7 two-wing case: `wings.avl: run case 1: warning: <the
//!   library's text>`, the summary with 1 warning, exit code 0, and no
//!   warning on stderr.
//! - `--solve` with `--json` is clap's error (exit code 2).

use std::path::Path;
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

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

#[test]
fn every_sample_solves_cleanly() {
    let dir = runs_dir();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    assert!(names.len() > 50, "{}", names.len());
    for name in &names {
        let plain = volar(&dir, &["check", name]);
        assert_eq!(plain.status.code(), Some(0), "{name}");
        let solved = volar(&dir, &["check", name, "--solve"]);
        assert_eq!(
            solved.status.code(),
            Some(0),
            "{name}: {}",
            text(&solved.stderr)
        );
        assert_eq!(solved.stderr, plain.stderr, "{name}");
        let case = volar_io::case::load(&dir.join(name)).unwrap();
        let n = match case.run {
            volar_io::case::RunFile::Read { tables, .. } => tables.nrun,
            _ => 1,
        };
        assert_eq!(
            text(&solved.stdout),
            format!(
                "{}{name}: solved {}, 0 failed, 0 warnings\n",
                text(&plain.stdout),
                plural(n, "run case", "run cases")
            ),
            "{name}"
        );
    }
}

#[test]
fn a_failed_trim_is_an_error_line() {
    let dir = workspace_root().join("tests/data/modefail");
    let plain = volar(&dir, &["check", "fail.avl"]);
    assert_eq!(plain.status.code(), Some(0));
    // AVL's message for the case, as `volar solve` names it.
    let solve = volar(&dir, &["solve", "fail.avl", "--case", "all", "-q"]);
    let stderr = text(&solve.stderr);
    let msg = stderr
        .lines()
        .find_map(|l| l.strip_prefix("volar solve: skipped run case 2 of fail.run: "))
        .unwrap_or_else(|| panic!("{stderr}"));
    assert!(msg.starts_with("Cannot trim."), "{msg}");
    let out = volar(&dir, &["check", "fail.avl", "--solve"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stderr, plain.stderr);
    assert_eq!(
        text(&out.stdout),
        format!(
            "{}fail.run: run case 2: error: {msg}\nfail.avl: solved 1 run case, 1 failed, 0 warnings\n",
            text(&plain.stdout)
        )
    );
}

#[test]
fn a_solver_warning_is_a_warning_line() {
    let text_avl = "Two wings, gap 3e-7\n0.0\n0 0 0.0\n4.0 1.0 4.0\n0.25 0.0 0.0\n\
         SURFACE\nWing\n4 1.0 8 1.0\nCOMPONENT\n1\n\
         SECTION\n0.0 0.0 0.0 1.0 0.0\nSECTION\n0.0 2.0 0.0 1.0 0.0\n\
         SURFACE\nWing copy\n4 1.0 8 1.0\nCOMPONENT\n1\n\
         SECTION\n0.0 0.0 3e-7 1.0 0.0\nSECTION\n0.0 2.0 3e-7 1.0 0.0\n";
    let dir = std::env::temp_dir().join(format!("volar-check-solve-{}", volar_testdata::test_id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("wings.avl");
    std::fs::write(&path, text_avl).unwrap();
    let case = volar_io::case::load(&path).unwrap();
    let mesh = volar_geom::mesh::Mesh::from_avl(&case.avl, &dir, false).unwrap();
    let axes = volar_aero::AxisOptions::default();
    let point =
        volar_aero::operating_point(&case.run, &case.avl.header, mesh.n_controls, 0, axes).unwrap();
    let warnings = volar_aero::solve(&case.avl, &mesh, &point, &[])
        .unwrap()
        .warnings;
    assert_eq!(warnings.len(), 1);
    let plain = volar(&dir, &["check", "wings.avl"]);
    let out = volar(&dir, &["check", "wings.avl", "--solve"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(out.stderr, plain.stderr);
    assert!(!text(&out.stderr).contains("nearly singular"));
    assert_eq!(
        text(&out.stdout),
        format!(
            "{}wings.avl: run case 1: warning: {}\nwings.avl: solved 1 run case, 0 failed, 1 warning\n",
            text(&plain.stdout),
            warnings[0]
        )
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn solve_and_json_conflict() {
    let out = volar(&runs_dir(), &["check", "test.avl", "--solve", "--json"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        text(&out.stderr).starts_with("error: the argument '--solve' cannot be used with '--json'"),
        "{}",
        text(&out.stderr)
    );
}
