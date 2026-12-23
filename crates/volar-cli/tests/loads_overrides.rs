//! T2648: `volar loads` takes `--alpha`, `--beta`, `--mach` and
//! `--control` as `volar solve` and the other listings do.
//!
//! - On plane, bd (bodies) and supra, with each option alone and with all
//!   of them, the loads' `coefficients` (`--resultant --json`: the sum of
//!   the loads about the run case's reference point, with the run case's
//!   `CDo`) equal `volar solve --json`'s `CX CY CZ Cl Cm Cn` with the same
//!   options to 1e-12 of the largest, and differ from the plain loads'
//!   (each option reached the solve).
//! - `--case all` sets the option in every run case (bd.run's seven).
//! - A control the configuration lacks and a number that is not finite are
//!   refused with one line, as `volar solve` refuses them.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
use volar_testdata::runs_dir;

const KEYS: [&str; 6] = ["CX", "CY", "CZ", "Cl", "Cm", "Cn"];

fn volar(args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(runs_dir())
        .args(args)
        .output()
        .unwrap()
}

fn json(args: &[&str]) -> Value {
    let out = volar(args);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{args:?}: {err}");
    serde_json::from_slice(&out.stdout).unwrap()
}

fn six(v: &Value) -> [f64; 6] {
    KEYS.map(|k| v[k].as_f64().unwrap())
}

/// The largest difference of `a` and `b`, over the largest of `b`.
fn apart(a: [f64; 6], b: [f64; 6]) -> f64 {
    let peak = b.iter().fold(0.0, |m: f64, x| m.max(x.abs()));
    a.iter()
        .zip(b)
        .fold(0.0, |m: f64, (x, y)| m.max((x - y).abs()))
        / peak
}

#[test]
fn loads_with_each_option_add_up_to_the_solve() {
    for (file, controls) in [
        ("plane.avl", ["elevator=-3", "rudder=4"]),
        ("bd.avl", ["elevator=1.5", "rudder=-2"]),
        ("supra.avl", ["flap=5", "aileron=-3"]),
    ] {
        let loads = |o: &[&str]| {
            let args = [&["loads", file, "--resultant", "--json", "-q"], o].concat();
            six(&json(&args)["coefficients"])
        };
        let solved = |o: &[&str]| {
            let args = [&["solve", file, "--json", "-q"], o].concat();
            six(&json(&args)["cases"][0]["totals"])
        };
        let plain = loads(&[]);
        assert!(apart(plain, solved(&[])) < 1e-12, "{file}");
        let all = [
            "--alpha",
            "-2.5",
            "--beta",
            "4",
            "--mach",
            "0.35",
            "--control",
            controls[0],
            "--control",
            controls[1],
        ];
        for options in [&all[0..2], &all[2..4], &all[4..6], &all[6..8], &all] {
            let got = loads(options);
            let want = solved(options);
            assert!(
                apart(got, want) < 1e-12,
                "{file} {options:?}: {got:?} {want:?}"
            );
            assert!(apart(got, plain) > 1e-4, "{file} {options:?}: {got:?}");
        }
    }
}

#[test]
fn every_case_takes_the_option() {
    let dir = std::env::temp_dir().join(format!(
        "volar-loads-overrides-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let out = dir.to_str().unwrap();
    let options = ["--case", "all", "--mach", "0.2", "--control", "elevator=1"];
    let run = volar(
        &[
            &["loads", "bd.avl", "--resultant", "--json", "-q", "-o", out],
            &options[..],
        ]
        .concat(),
    );
    assert_eq!(run.status.code(), Some(0));
    let solved = json(&[&["solve", "bd.avl", "--json", "-q"], &options[..]].concat());
    let cases = solved["cases"].as_array().unwrap();
    assert!(cases.len() > 1);
    for c in cases {
        assert_eq!(c["state"]["Mach"], 0.2);
        let k = c["case"].as_u64().unwrap();
        let text = std::fs::read(Path::new(&dir).join(format!("bd_case{k}.json"))).unwrap();
        let v: Value = serde_json::from_slice(&text).unwrap();
        assert_eq!(v["case"], k);
        assert!(
            apart(six(&v["coefficients"]), six(&c["totals"])) < 1e-12,
            "case {k}"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn bad_options_are_refused_as_solve_refuses_them() {
    for (options, code) in [
        (["--control", "nosuch=2"], 1),
        (["--control", "elevator"], 2),
        (["--alpha", "nan"], 2),
        (["--mach", "x"], 2),
    ] {
        let said = |command: &str| {
            let out = volar(&[&[command, "bd.avl"], &options[..]].concat());
            assert_eq!(out.status.code(), Some(code), "{command} {options:?}");
            assert!(out.stdout.is_empty());
            let err = String::from_utf8(out.stderr).unwrap();
            err.lines().next().unwrap().replace(command, "COMMAND")
        };
        assert_eq!(said("loads"), said("solve"), "{options:?}");
    }
}
