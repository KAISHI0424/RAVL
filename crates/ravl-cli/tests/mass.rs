//! T113: `ravl mass <file.mass>` prints the mass summary AVL prints after
//! `MASS` (or after `LOAD`, which reads `<name>.mass` beside the `.avl`
//! file), with the reference point of the `.avl` file.

use std::path::Path;

use assert_cmd::Command;
use predicates::prelude::*;
use ravl_testdata::{outputs_dir, sample_cases, sample_path, workspace_root};

fn ravl() -> Command {
    Command::cargo_bin("ravl").unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

/// The lines AVL's `MASSHO` printed after loading `<case>.mass`, if it did.
fn avl_mass_summary(case: &str) -> Option<String> {
    let log = std::fs::read_to_string(outputs_dir().join(case).join("avl.log"))
        .unwrap()
        .replace("\r\n", "\n");
    let start = log.find(" Mass distribution read ...\n")?;
    let block = &log[start..];
    let block = &block[block.find('\n').unwrap() + 1..];
    let end = block.find(" - - - -").unwrap();
    Some(block[..end].to_string())
}

fn samples() -> std::path::PathBuf {
    sample_path("vanilla.avl").parent().unwrap().to_path_buf()
}

#[test]
fn prints_avls_summary_for_every_sample() {
    let mut checked = Vec::new();
    for case in sample_cases() {
        let Some(expected) = avl_mass_summary(&case) else {
            continue;
        };
        // The .avl beside the mass file gives the reference point.
        let out = ravl()
            .current_dir(samples())
            .args(["mass", &format!("{case}.mass")])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "{case}");
        assert_eq!(text(&out.stdout), expected, "{case}");
        assert_eq!(text(&out.stderr), "", "{case}");
        // Naming it gives the same.
        let out = ravl()
            .current_dir(samples())
            .args([
                "mass",
                &format!("{case}.mass"),
                "--avl",
                &format!("{case}.avl"),
            ])
            .output()
            .unwrap();
        assert_eq!(text(&out.stdout), expected, "{case}");
        checked.push(case);
    }
    assert_eq!(
        checked,
        [
            "allegro", "b737", "bd", "bd2", "bdc", "plane", "supergee", "supra", "supra0", "suprad"
        ]
    );
}

#[test]
fn another_avl_file_gives_its_reference_point() {
    // b737.avl's reference point is not supra.avl's.
    let avl = std::fs::read_to_string(sample_path("b737.avl")).unwrap();
    let xyz_ref = ravl_io::avl::parse_avl(&avl).unwrap().header.xyz_ref;
    let supra = std::fs::read_to_string(sample_path("supra.avl")).unwrap();
    assert_ne!(
        xyz_ref,
        ravl_io::avl::parse_avl(&supra).unwrap().header.xyz_ref
    );
    let mass = ravl_io::mass::read_mass_file(&sample_path("supra.mass")).unwrap();
    ravl()
        .current_dir(samples())
        .args(["mass", "supra.mass", "--avl", "b737.avl"])
        .assert()
        .code(0)
        .stdout(mass.report(xyz_ref))
        .stderr("");
}

#[test]
fn without_an_avl_file_the_reference_point_is_the_origin() {
    // mass-units/ has no .avl beside its mass files.
    let dir = workspace_root().join("tests/data/avl-quirks/mass-units");
    let name = "n30_inertia_30_bytes.mass";
    assert!(!dir.join("n30_inertia_30_bytes.avl").exists());
    let mass = ravl_io::mass::read_mass_file(&dir.join(name)).unwrap();
    ravl()
        .current_dir(&dir)
        .args(["mass", name])
        .assert()
        .code(0)
        .stdout(mass.report([0.0; 3]))
        .stderr(format!(
            "{name}: note: no .avl file, so the reference point is 0 0 0\n"
        ));
    // With the .avl file AVL ran it with, the output is AVL's summary.
    let avl = std::fs::read(dir.join("n30_inertia_30_bytes.summary")).unwrap();
    let avl = text(&avl).replace("\r\n", "\n");
    ravl()
        .current_dir(&dir)
        .args(["mass", name, "--avl", "../latin1-mass/c02_ascii.avl"])
        .assert()
        .code(0)
        .stdout(avl)
        .stderr("");
}

#[test]
fn warnings_go_to_stderr_with_their_lines() {
    let dir = workspace_root().join("tests/data/avl-quirks/utf8-mass");
    let name = "v07_row_split.mass";
    let mass = ravl_io::mass::read_mass_file(&dir.join(name)).unwrap();
    assert_eq!(mass.warnings.len(), 1);
    let out = ravl()
        .current_dir(&dir)
        .args(["mass", name, "--avl", "../latin1-mass/c02_ascii.avl"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        text(&out.stderr),
        format!("{name}:4: warning: bad data line ignored: expected a number, found '\u{fffd}'\n")
    );
    assert_eq!(text(&out.stdout), mass.report([0.0; 3]));
}

#[test]
fn errors_exit_with_code_1() {
    let dir = workspace_root().join("tests/data/avl-quirks/mass-units");
    // An .avl file that can't be read.
    ravl()
        .current_dir(&dir)
        .args(["mass", "n30_inertia_30_bytes.mass", "--avl", "missing.avl"])
        .assert()
        .code(1)
        .stdout("")
        .stderr(predicate::str::starts_with(
            "ravl mass: can't read missing.avl: ",
        ));
    // An .avl file AVL refuses: its error, as `ravl check` gives it.
    let refused = workspace_root().join("tests/data/avl-quirks/two-sections");
    let bad = std::fs::read_dir(&refused)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            p.extension().is_some_and(|x| x == "avl")
                && ravl_geom::input::load_avl_bytes(
                    &std::fs::read(p).unwrap(),
                    p.parent().unwrap_or(Path::new("")),
                )
                .is_err()
        })
        .expect("a refused file in two-sections/");
    let err =
        ravl_geom::input::load_avl_bytes(&std::fs::read(&bad).unwrap(), &refused).unwrap_err();
    let bad = bad.display().to_string();
    ravl()
        .current_dir(&dir)
        .args(["mass", "n30_inertia_30_bytes.mass", "--avl", &bad])
        .assert()
        .code(1)
        .stdout("")
        .stderr(format!(
            "ravl mass: {bad}:{}:{}: error: {}\n",
            err.line, err.column, err.message
        ));
}
