//! T1671: `--mass FILE` reads the mass, inertia, gravity, density and
//! units from another .mass file instead of the one beside the .avl file,
//! on every command that takes `--run FILE`.
//!
//! - bd with `--mass` naming a copy of bd.mass: each command's output is
//!   byte for byte the output without it (solve, derivs, hinge, modes,
//!   trim --velocity, shear, loads, grid; T3140: response, bode and locus,
//!   whose option is --mass-file).
//! - A copy whose Lunit differs (0.03 m for 0.0254 m): `volar modes` gives
//!   other eigenvalues, `volar trim --velocity` another trimmed alpha and
//!   response, bode and locus other numbers, equal to those with the changed file copied over bd.mass.
//! - A missing file: `can't read FILE: ...` from the system (exit 1,
//!   nothing on stdout), for each command.
//! - T1716: `volar sweep` and `volar replay` refuse `--mass` (exit 2,
//!   nothing on stdout) with a pointer to where their mass file comes
//!   from, before reading anything (the files named need not exist), and
//!   their help says so.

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

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = volar(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        text(&out.stderr)
    );
    text(&out.stdout)
}

/// A folder holding the samples, `same.mass` (a copy of bd.mass) and
/// `other.mass` (bd.mass with Lunit 0.03 m).
fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-mass-option-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_file() {
            std::fs::copy(e.path(), d.join(e.file_name())).unwrap();
        }
    }
    std::fs::copy(d.join("bd.mass"), d.join("same.mass")).unwrap();
    // Windows checks the samples out with CRLF line ends.
    let mass = std::fs::read_to_string(d.join("bd.mass"))
        .unwrap()
        .replace("\r\n", "\n");
    assert!(mass.contains("\nLunit = 0.0254 m\n"));
    std::fs::write(
        d.join("other.mass"),
        mass.replace("\nLunit = 0.0254 m\n", "\nLunit = 0.03 m\n"),
    )
    .unwrap();
    d
}

/// The commands of the check, each with its arguments for bd case 1.
const COMMANDS: [&[&str]; 11] = [
    &["solve", "bd.avl", "--case", "1"],
    &["derivs", "bd.avl", "--case", "1"],
    &["hinge", "bd.avl", "--case", "1"],
    &["modes", "bd.avl", "--case", "1"],
    &["trim", "bd.avl", "--case", "1", "--velocity", "10"],
    &["shear", "bd.avl", "--case", "1"],
    &["loads", "bd.avl", "--case", "1"],
    &["grid", "bd.avl", "--case", "1", "--vary", "alpha=0:2:3"],
    &["response", "bd.avl", "--gust", "w", "--step", "1"],
    &["bode", "bd.avl", "--gust", "w", "--summary"],
    &["locus", "bd.avl", "--speed", "10:12:2"],
];

/// `--mass FILE` for the command, which `volar locus` calls `--mass-file`:
/// its `--mass` sweeps the mass (T3140).
fn with_mass<'a>(args: &[&'a str], file: &'a str) -> Vec<&'a str> {
    let option = match args[0] {
        "locus" => "--mass-file",
        _ => "--mass",
    };
    [args, &[option, file]].concat()
}

#[test]
fn a_copy_of_the_mass_file_gives_the_same_output() {
    let d = scratch("same");
    for args in COMMANDS {
        let beside = ok(&d, args);
        let given = ok(&d, &with_mass(args, "same.mass"));
        assert_eq!(given, beside, "{args:?}");
        assert!(!beside.is_empty(), "{args:?}");
    }
}

#[test]
fn another_mass_file_gives_other_modes_and_trims() {
    let d = scratch("other");
    let modes: &[&str] = &["modes", "bd.avl", "--case", "1"];
    let trim: &[&str] = &["trim", "bd.avl", "--case", "1", "--velocity", "10"];
    let dynamics = &COMMANDS[8..];
    let given: Vec<String> = dynamics
        .iter()
        .map(|args| {
            let other = ok(&d, &with_mass(args, "other.mass"));
            assert_ne!(other, ok(&d, args), "{args:?}");
            other
        })
        .collect();
    let (modes_bd, trim_bd) = (ok(&d, modes), ok(&d, trim));
    let modes_other = ok(&d, &[modes, &["--mass", "other.mass"]].concat());
    let trim_other = ok(&d, &[trim, &["--mass", "other.mass"]].concat());
    assert_ne!(modes_other, modes_bd);
    let alpha = |listing: &str| {
        listing
            .lines()
            .find(|l| l.trim_start().starts_with("Alpha ="))
            .unwrap_or_else(|| panic!("no Alpha line in\n{listing}"))
            .to_string()
    };
    assert_ne!(alpha(&trim_other), alpha(&trim_bd));
    // The same as with the changed file in bd.mass's place.
    std::fs::copy(d.join("other.mass"), d.join("bd.mass")).unwrap();
    assert_eq!(ok(&d, modes), modes_other);
    assert_eq!(ok(&d, trim), trim_other);
    for (args, given) in dynamics.iter().zip(&given) {
        assert_eq!(&ok(&d, args), given, "{args:?}");
    }
}

#[test]
fn a_missing_mass_file_is_refused() {
    let d = scratch("missing");
    let message = std::fs::read(d.join("nope.mass")).unwrap_err().to_string();
    for args in COMMANDS {
        let out = volar(&d, &with_mass(args, "nope.mass"));
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        assert_eq!(text(&out.stdout), "", "{args:?}");
        assert_eq!(
            text(&out.stderr),
            format!("can't read nope.mass: {message}\n"),
            "{args:?}"
        );
    }
}

#[test]
fn sweep_and_replay_point_to_their_own_mass_file() {
    let dir = std::env::temp_dir();
    for (args, want) in [
        (
            &["sweep", "no-such.sweep.toml", "--mass", "x.mass"][..],
            "volar sweep: --mass is not an option here: the sweep file's mass key names the mass file (docs/sweep.md)\n",
        ),
        (
            &["sweep", "--mass=x.mass", "no-such.sweep.toml"][..],
            "volar sweep: --mass is not an option here: the sweep file's mass key names the mass file (docs/sweep.md)\n",
        ),
        (
            &["replay", "no-such.avl", "no-such.keys", "--mass", "x.mass"][..],
            "volar replay: --mass is not an option here: the mass file is the one beside the .avl file, \
             and a MASS command in the keystrokes reads another, as in AVL\n",
        ),
    ] {
        let out = volar(&dir, args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert_eq!(text(&out.stdout), "", "{args:?}");
        assert_eq!(text(&out.stderr), want, "{args:?}");
    }
    // `--massive` is no `--mass`: clap refuses it as usual.
    let out = volar(&dir, &["sweep", "--massive"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        text(&out.stderr).contains("unexpected argument '--massive'"),
        "{}",
        text(&out.stderr)
    );
    // The help says where the mass file comes from, and has no --mass.
    let help = ok(&dir, &["sweep", "--help"]);
    assert!(
        help.contains("The sweep file's mass key names the mass file (there is no --mass here)."),
        "{help}"
    );
    assert!(!help.contains("--mass <FILE>"), "{help}");
    let help = ok(&dir, &["replay", "--help"]);
    assert!(
        help.contains(
            "The mass file is the one beside the .avl file; the keystrokes' MASS command reads another, \
             as in AVL (there is no --mass here)."
        ),
        "{help}"
    );
    assert!(!help.contains("--mass <FILE>"), "{help}");
}
