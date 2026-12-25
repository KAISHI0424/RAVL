//! T381: `volar solve --alpha DEG --beta DEG --mach M --control NAME=DEG`
//! set the run case's values directly. Each overridden run equals, bit
//! for bit (stdout and stderr), the same run without overrides on a `.run`
//! file edited the same way: the variable's line becomes
//! `name -> name = value` (and `Mach = value` for the Mach number).
//!
//! - test.avl with nonzero roll and yaw rates (so the body rates depend
//!   on alpha): alpha, beta, Mach, one and two controls, and all at once.
//! - plane.avl case 1, which needs trim: alpha and every trimmed control
//!   set directly make it direct, equal to the edited file; with alpha
//!   alone the controls are trimmed (T759), also equal to the edited file.
//! - testdes.avl (no `.run`, AVL's default case): the printed state is the
//!   overridden one.
//! - An unknown control name: exact error, exit 1; malformed values exit 2.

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

/// A copy of the samples' folder.
fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-solve-ovr-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        if p.is_file() {
            std::fs::copy(&p, d.join(p.file_name().unwrap())).unwrap();
        }
    }
    d
}

/// `run` with the constraint line of `var` set to `var -> var = value`
/// (`var` = `Mach`: the parameter line `Mach = value`).
fn edit(run: &str, var: &str, value: &str) -> String {
    let (prefix, line) = if var == "Mach" {
        (
            " Mach      =".to_string(),
            format!(" {:<10}=   {value}", "Mach"),
        )
    } else {
        (
            format!(" {var:<12} ->"),
            format!(" {var:<12} ->  {var:<12}=   {value}"),
        )
    };
    let mut n = 0;
    let out = run
        .split_inclusive('\n')
        .map(|l| {
            if l.starts_with(&prefix) {
                n += 1;
                format!("{line}\n")
            } else {
                l.to_string()
            }
        })
        .collect();
    assert_eq!(n, 1, "{var} once");
    out
}

/// Runs `volar solve file args` on `base` (written as the `.run` file) and
/// the plain run on `base` edited by `edits`; asserts equal outputs and
/// returns the exit code.
fn same(dir: &Path, stem: &str, base: &str, args: &[&str], edits: &[(&str, &str)]) -> i32 {
    let run_path = dir.join(format!("{stem}.run"));
    let file = format!("{stem}.avl");
    std::fs::write(&run_path, base).unwrap();
    let mut a = vec!["solve", file.as_str()];
    a.extend_from_slice(args);
    let got = volar(dir, &a);
    let mut edited = base.to_string();
    for (var, value) in edits {
        edited = edit(&edited, var, value);
    }
    std::fs::write(&run_path, edited).unwrap();
    let want = volar(dir, &["solve", &file]);
    assert_eq!(text(&got.stdout), text(&want.stdout), "{args:?}");
    assert_eq!(text(&got.stderr), text(&want.stderr), "{args:?}");
    assert_eq!(got.status.code(), want.status.code(), "{args:?}");
    got.status.code().unwrap()
}

/// The arguments of a run and the `.run` file edits they stand for.
type Case<'a> = (&'a [&'a str], &'a [(&'a str, &'a str)]);

#[test]
fn overrides_equal_an_edited_run_file() {
    let dir = scratch("test");
    let base = std::fs::read_to_string(runs_dir().join("test.run"))
        .unwrap()
        .replace("\r\n", "\n");
    let base = edit(&edit(&base, "pb/2V", "0.05"), "rb/2V", "-0.02");
    let plain = volar(&dir, &["solve", "test.avl"]);
    let cases: [Case; 6] = [
        (&["--alpha", "3.25"], &[("alpha", "3.25")]),
        (&["--beta=-1.5"], &[("beta", "-1.5")]),
        (&["--mach", "0.3"], &[("Mach", "0.3")]),
        (&["--control", "flap=2.5"], &[("flap", "2.5")]),
        (
            &["--control", "elevator=-3", "--control", "aileron=1"],
            &[("elevator", "-3"), ("aileron", "1")],
        ),
        (
            &[
                "--alpha=-2",
                "--beta",
                "4",
                "--mach",
                "0.45",
                "--control",
                "rudder=7",
            ],
            &[
                ("alpha", "-2"),
                ("beta", "4"),
                ("Mach", "0.45"),
                ("rudder", "7"),
            ],
        ),
    ];
    for (args, edits) in cases {
        assert_eq!(same(&dir, "test", &base, args, edits), 0, "{args:?}");
        // Each override changes the listing.
        std::fs::write(dir.join("test.run"), &base).unwrap();
        let mut a = vec!["solve", "test.avl"];
        a.extend_from_slice(args);
        assert_ne!(volar(&dir, &a).stdout, plain.stdout, "{args:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn overrides_on_a_trimmed_case() {
    let dir = scratch("plane");
    let base = std::fs::read_to_string(runs_dir().join("plane.run"))
        .unwrap()
        .replace("\r\n", "\n");
    // Alpha alone: aileron, elevator and rudder are still trimmed (T759),
    // as in the edited file.
    assert_eq!(
        same(&dir, "plane", &base, &["--alpha", "4"], &[("alpha", "4")]),
        0
    );
    let code = same(
        &dir,
        "plane",
        &base,
        &[
            "--alpha",
            "4",
            "--control",
            "aileron=0",
            "--control",
            "elevator=-2",
            "--control",
            "rudder=0.5",
        ],
        &[
            ("alpha", "4"),
            ("aileron", "0"),
            ("elevator", "-2"),
            ("rudder", "0.5"),
        ],
    );
    assert_eq!(code, 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The value printed after `label =` in a listing.
fn printed(listing: &str, label: &str) -> String {
    let at = listing.find(&format!("{label} =")).unwrap() + label.len() + 2;
    listing[at..].split_whitespace().next().unwrap().to_string()
}

#[test]
fn the_default_case_takes_overrides() {
    let dir = runs_dir();
    let out = volar(
        &dir,
        &[
            "solve",
            "testdes.avl",
            "--alpha",
            "2",
            "--beta=-1",
            "--mach",
            "0.2",
        ],
    );
    assert_eq!(out.status.code(), Some(0));
    let l = text(&out.stdout);
    assert_eq!(printed(&l, "Alpha"), "2.00000");
    assert_eq!(printed(&l, "Beta "), "-1.00000");
    assert_eq!(printed(&l, "Mach "), "0.200");
    assert_ne!(printed(&l, "CLtot"), "0.00000");
}

#[test]
fn unknown_controls_and_malformed_values() {
    let dir = runs_dir();
    let out = volar(&dir, &["solve", "test.avl", "--control", "flapp=2"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(
        text(&out.stderr),
        "volar solve: --control flapp=2: test.avl has no control named \"flapp\" (its controls: \
         flap, aileron, elevator, rudder); did you mean `flap`?\n"
    );
    let out = volar(&dir, &["solve", "circle.avl", "--control", "flap=1"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        "volar solve: --control flap=1: circle.avl has no control named \"flap\" (it has none)\n"
    );
    for (bad, msg) in [
        ("--alpha=nan", "must be a finite number"),
        ("--beta=inf", "must be a finite number"),
        ("--mach=x", "must be a finite number"),
        ("--control=flap", "must be NAME=DEG (a control name"),
        ("--control==3", "the control name is missing"),
        ("--control=flap=x", "\"x\" is not a finite number"),
    ] {
        let out = volar(&dir, &["solve", "test.avl", bad]);
        assert_eq!(out.status.code(), Some(2), "{bad}");
        assert!(
            text(&out.stderr).contains(msg),
            "{bad}: {}",
            text(&out.stderr)
        );
    }
}
