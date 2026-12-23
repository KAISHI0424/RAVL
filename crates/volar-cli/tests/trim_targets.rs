//! T1631: more trim targets in `volar trim`.
//!
//! - `--cm-zero`, `--roll-zero`, `--yaw-zero CONTROL`: the listing equals
//!   `volar trim` on a copy of the `.run` file whose line for that control
//!   reads `CONTROL -> Cm pitchmom = 0` (or `Cl roll mom`, `Cn yaw  mom`),
//!   byte for byte (both sides run the same code, so on every system).
//! - `--velocity V`: OPER's C1 menu then `V`: alpha trimmed to the CL of
//!   level flight, 2 m g / (rho Sref V^2) with Sref in the mass file's
//!   length unit squared; the trimmed state and totals equal `volar trim
//!   --cl` at that CL exactly (b737, bank 0, rates zero either way).
//! - Errors: an unknown control, a control also given to `--control`, the
//!   same control twice, no `.run` file; clap: `--velocity` with `--alpha`
//!   or `--cl`, a velocity that is not above zero.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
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

/// A copy of the sample folder with each line of `name`'s `.run` file that
/// starts with `from` replaced by `to`; `count` lines must match.
fn edited_copy(name: &str, edits: &[(&str, &str, usize)], tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-trim-targets-{}-{tag}",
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
    let path = d.join(format!("{name}.run"));
    let mut run = std::fs::read_to_string(&path).unwrap();
    for (from, to, count) in edits {
        assert_eq!(run.matches(from).count(), *count, "{name}: {from:?}");
        run = run.replace(from, to);
    }
    std::fs::write(&path, run).unwrap();
    d
}

fn ok(out: &Output, what: &str) {
    assert_eq!(out.status.code(), Some(0), "{what}: {}", text(&out.stderr));
}

const ELEVATOR_CM: &str = " elevator     ->  Cm pitchmom =   0.00000    ";
const ELEVATOR_SET: &str = " elevator     ->  elevator    =   0.00000    ";
const RUDDER_CN: &str = " rudder       ->  Cn yaw  mom =   0.00000    ";
const RUDDER_SET: &str = " rudder       ->  rudder      =   0.00000    ";
const AILERON_CL: &str = " aileron      ->  Cl roll mom =   0.00000    ";
const AILERON_SET: &str = " aileron      ->  aileron     =   0.00000    ";

#[test]
fn zero_moment_controls_equal_the_run_file_lines() {
    let dir = runs_dir();
    // b737 with the elevator set directly: --cm-zero gives the sample's
    // own case (elevator -> Cm), which differs from the copy's.
    let copy = edited_copy("b737", &[(ELEVATOR_CM, ELEVATOR_SET, 1)], "cm");
    let ours = volar(&copy, &["trim", "b737.avl", "--cm-zero", "elevator"]);
    ok(&ours, "b737 --cm-zero");
    let sample = volar(&dir, &["trim", "b737.avl"]);
    ok(&sample, "b737");
    assert!(ours.stdout == sample.stdout, "b737 --cm-zero elevator");
    assert!(
        volar(&copy, &["trim", "b737.avl"]).stdout != sample.stdout,
        "the copy sets the elevator"
    );
    std::fs::remove_dir_all(&copy).unwrap();
    // bd's 20 degree banked turn with the rudder set directly: --yaw-zero.
    let copy = edited_copy("bd", &[(RUDDER_CN, RUDDER_SET, 7)], "cn");
    let ours = volar(
        &copy,
        &["trim", "bd.avl", "--case", "3", "--yaw-zero", "rudder"],
    );
    ok(&ours, "bd --yaw-zero");
    let sample = volar(&dir, &["trim", "bd.avl", "--case", "3"]);
    assert!(ours.stdout == sample.stdout, "bd --yaw-zero rudder");
    assert!(
        volar(&copy, &["trim", "bd.avl", "--case", "3"]).stdout != sample.stdout,
        "bd copy"
    );
    std::fs::remove_dir_all(&copy).unwrap();
    // vanilla with all three set directly, all three options at once, in
    // every run case.
    let copy = edited_copy(
        "vanilla",
        &[
            (ELEVATOR_CM, ELEVATOR_SET, 5),
            (RUDDER_CN, RUDDER_SET, 5),
            (AILERON_CL, AILERON_SET, 5),
        ],
        "all",
    );
    for case in ["1", "2", "3", "4", "5"] {
        let ours = volar(
            &copy,
            &[
                "trim",
                "vanilla.avl",
                "--case",
                case,
                "--cm-zero",
                "elevator",
                "--roll-zero",
                "aileron",
                "--yaw-zero",
                "rudder",
                "--json",
            ],
        );
        ok(&ours, "vanilla all three");
        let sample = volar(&dir, &["trim", "vanilla.avl", "--case", case, "--json"]);
        assert!(ours.stdout == sample.stdout, "vanilla case {case}");
    }
    std::fs::remove_dir_all(&copy).unwrap();
}

/// A number from a `NAME = VALUE` line of `text`.
fn value(text: &str, name: &str) -> f64 {
    text.lines()
        .find_map(|l| {
            let (k, v) = l.split_once('=')?;
            (k.trim() == name).then(|| v.split_whitespace().next().unwrap().parse().unwrap())
        })
        .unwrap_or_else(|| panic!("{name}"))
}

#[test]
fn velocity_is_level_flight_at_that_speed() {
    let dir = runs_dir();
    let run = std::fs::read_to_string(dir.join("b737.run")).unwrap();
    let mass = std::fs::read_to_string(dir.join("b737.mass")).unwrap();
    let rmass = value(&run, "mass");
    let gee = value(&run, "grav.acc.");
    let rho = value(&run, "density");
    let unitl = value(&mass, "Lunit");
    let sref = 1260.0;
    for v in [230.0f64, 180.5] {
        // TRMSET's expression, as atrim.f writes it (bank 0: cos = 1).
        let cl = 2.0 * rmass * gee / (rho * (sref * (unitl * unitl)) * (v * v) * 1.0);
        let json = |args: &[&str]| -> Value {
            let mut a = vec!["trim", "b737.avl", "--json"];
            a.extend_from_slice(args);
            let out = volar(&dir, &a);
            ok(&out, &format!("{args:?}"));
            serde_json::from_slice(&out.stdout).unwrap()
        };
        let vs = format!("{v}");
        let by_v = json(&["--velocity", &vs]);
        let by_cl = json(&["--cl", &format!("{cl:?}")]);
        let c = &by_v["cases"][0];
        assert_eq!(c["state"], by_cl["cases"][0]["state"], "{v}");
        assert_eq!(c["totals"], by_cl["cases"][0]["totals"], "{v}");
        assert!(
            (c["totals"]["CL"].as_f64().unwrap() - cl).abs() <= 1e-10,
            "{v}: {cl}"
        );
    }
}

#[test]
fn errors() {
    let dir = runs_dir();
    for (args, msg) in [
        (
            &["trim", "b737.avl", "--cm-zero", "flaps"][..],
            "volar trim: --cm-zero flaps: b737.avl has no control named \"flaps\" (its controls: ",
        ),
        (
            &[
                "trim",
                "b737.avl",
                "--control",
                "elevator=1",
                "--cm-zero",
                "elevator",
            ],
            "volar trim: --cm-zero elevator: --control already sets \"elevator\"",
        ),
        (
            &[
                "trim",
                "b737.avl",
                "--cm-zero",
                "elevator",
                "--yaw-zero",
                "elevator",
            ],
            "volar trim: --yaw-zero elevator: \"elevator\" is already trimmed",
        ),
        (
            &["trim", "testdes.avl", "--velocity", "10"],
            "volar trim: --velocity changes a run case of a .run file, and testdes.avl has none (",
        ),
    ] {
        let out = volar(&dir, args);
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        assert!(
            text(&out.stderr).starts_with(msg),
            "{args:?}: {}",
            text(&out.stderr)
        );
        assert_eq!(text(&out.stdout), "", "{args:?}");
    }
    for args in [
        &["trim", "b737.avl", "--velocity", "200", "--alpha", "2"][..],
        &["trim", "b737.avl", "--velocity", "200", "--cl", "0.5"],
        &["trim", "b737.avl", "--velocity", "0"],
        &["trim", "b737.avl", "--velocity=-3"],
        &["solve", "b737.avl", "--cm-zero", "elevator"],
    ] {
        let out = volar(&dir, args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
    }
}
