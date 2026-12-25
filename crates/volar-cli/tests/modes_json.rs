//! T912: `volar modes --json` prints each case's eigenvalues and state as
//! one JSON object.
//!
//! - The nine SYS_CASES samples (39 cases, 312 eigenvalues): every
//!   eigenvalue, printed as AVL's `eig.txt` prints it (G18.8), equals the
//!   text output's line, in the same order; the cases are the text's.
//! - Each case's state: alpha and beta equal AVL's `ft-N.txt` of the same
//!   case to 1e-9 (supra, whose five cases AVL lists).
//! - A zero-mass case: listed under `skipped` with AVL's message, exit
//!   code 1, nothing on stderr; `--case 2` lists case 2 alone.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
use volar_io::fortran_fmt::{fortran_g, fortran_i};
use volar_testdata::{SYS_CASES, reference_case, runs_dir};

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

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("{v}"))
}

#[test]
fn eigenvalues_equal_the_text() {
    let dir = runs_dir();
    let (mut cases, mut values) = (0, 0);
    for name in SYS_CASES {
        let file = format!("{name}.avl");
        let plain = volar(&dir, &["modes", &file]);
        let out = volar(&dir, &["modes", &file, "--json"]);
        assert_eq!(out.status.code(), Some(0), "{name}: {}", text(&out.stderr));
        assert_eq!(out.stderr, plain.stderr, "{name}");
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(v["file"], file.as_str());
        assert_eq!(v["run"], format!("{name}.run").as_str());
        assert_eq!(v["skipped"].as_array().unwrap().len(), 0, "{name}");
        let mut lines = String::new();
        for c in v["cases"].as_array().unwrap() {
            let k = c["case"].as_i64().unwrap();
            for e in c["eigenvalues"].as_array().unwrap() {
                lines += &format!(
                    " {}{}{}\n",
                    fortran_i(k, 7),
                    fortran_g(f(&e["re"]), 18, 8),
                    fortran_g(f(&e["im"]), 18, 8)
                );
                values += 1;
            }
            cases += 1;
        }
        let want: String = text(&plain.stdout)
            .lines()
            .skip(3)
            .map(|l| format!("{l}\n"))
            .collect();
        assert_eq!(lines, want, "{name}");
    }
    assert_eq!((cases, values), (39, 312));
}

#[test]
fn states_are_avls() {
    let dir = runs_dir();
    let out = volar(&dir, &["modes", "supra.avl", "--json"]);
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let reference = reference_case("supra").unwrap();
    let cases = v["cases"].as_array().unwrap();
    assert_eq!(cases.len(), reference.forces.len());
    for (c, ft) in cases.iter().zip(&reference.forces) {
        let s = &c["state"];
        for (key, avl) in [("alpha", "Alpha"), ("beta", "Beta")] {
            let (got, want) = (f(&s[key]), ft.scalar(avl).unwrap());
            assert!(
                (got - want).abs() <= 1e-9 * want.abs().max(1.0),
                "case {}: {key} {got} vs {want}",
                c["case"]
            );
        }
        assert!(f(&s["mass"]) > 0.0 && f(&s["velocity"]) > 0.0);
    }
    let one = volar(&dir, &["modes", "supra.avl", "--json", "--case", "2"]);
    let w: Value = serde_json::from_slice(&one.stdout).unwrap();
    assert_eq!(w["cases"].as_array().unwrap().len(), 1);
    assert_eq!(w["cases"][0], cases[1]);
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-modes-json-{}-{tag}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for ext in ["avl", "mass"] {
        std::fs::copy(
            runs_dir().join(format!("plane.{ext}")),
            d.join(format!("plane.{ext}")),
        )
        .unwrap();
    }
    d
}

#[test]
fn zero_mass_is_skipped() {
    let dir = scratch("zero-mass");
    let run = std::fs::read_to_string(runs_dir().join("plane.run"))
        .unwrap()
        .replace("\r\n", "\n");
    let mass_line = run
        .lines()
        .find(|l| l.trim_start().starts_with("mass "))
        .unwrap()
        .to_string();
    let zero = format!(
        "{}   0.00000     kg",
        &mass_line[..mass_line.find('=').unwrap() + 1]
    );
    std::fs::write(dir.join("plane.run"), run.replace(&mass_line, &zero)).unwrap();
    let out = volar(&dir, &["modes", "plane.avl", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stderr), "");
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["cases"].as_array().unwrap().len(), 0);
    assert_eq!(
        v["skipped"],
        serde_json::json!([{
            "case": 1,
            "message": "run case 1 of plane.run: ** Zero Mass.  Specify with mass file or M menu"
        }])
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// T2845: the parameters AVL's root map lists above its plot. bd's run file,
/// which AVL wrote after its trims, has them for its banked turns, to six
/// digits; supra's CL is the FT listing's.
#[test]
fn parameters_are_avls() {
    let dir = runs_dir();
    let json = |file: &str| -> Value {
        let out = volar(&dir, &["modes", file, "--json"]);
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let run = std::fs::read_to_string(dir.join("bd.run")).unwrap();
    let blocks: Vec<&str> = run.split("Run case").skip(1).collect();
    let v = json("bd.avl");
    let cases = v["cases"].as_array().unwrap();
    assert_eq!((cases.len(), blocks.len()), (7, 7));
    let mut turning = 0;
    for (c, block) in cases.iter().zip(&blocks) {
        let named = |name: &str| -> f64 {
            block
                .lines()
                .find_map(|l| {
                    let (n, rest) = l.split_once('=')?;
                    (n.trim() == name).then(|| {
                        let value = rest.split_whitespace().next().unwrap();
                        value.parse().unwrap()
                    })
                })
                .unwrap_or_else(|| panic!("no {name}"))
        };
        for (key, name) in [
            ("CL", "CL"),
            ("CDo", "CDo"),
            ("bank", "bank"),
            ("density", "density"),
            ("turn_radius", "turn_rad."),
            ("xcg", "X_cg"),
            ("zcg", "Z_cg"),
        ] {
            let (got, want) = (f(&c["parameters"][key]), named(name));
            assert!(
                (got - want).abs() <= 5.001e-6 * want.abs().max(1e-6),
                "case {} {key}: {got} for {want}",
                c["case"]
            );
        }
        turning += i32::from(f(&c["parameters"]["turn_radius"]) > 0.0);
        assert_eq!(c["parameters"].as_object().unwrap().len(), 7);
    }
    assert!(turning >= 5, "{turning}");

    let reference = reference_case("supra").unwrap();
    let v = json("supra.avl");
    let cases = v["cases"].as_array().unwrap();
    assert_eq!(cases.len(), reference.forces.len());
    for (c, ft) in cases.iter().zip(&reference.forces) {
        let (got, want) = (f(&c["parameters"]["CL"]), ft.scalar("CLtot").unwrap());
        assert!((got - want).abs() <= 1e-9, "{got} for {want}");
    }
}

/// T1640: the steady motion the modes are about: the attitude, CG and
/// lengths of bd's files, and the trimmed rates of AVL's FT listing, whose
/// p and r are about axes that point ahead and down (`DIR`).
#[test]
fn motion_is_the_run_files_and_the_listings() {
    let dir = runs_dir();
    let run = std::fs::read_to_string(dir.join("bd.run")).unwrap();
    let blocks: Vec<&str> = run.split("Run case").skip(1).collect();
    let out = volar(&dir, &["modes", "bd.avl", "--json"]);
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let cases = v["cases"].as_array().unwrap();
    let reference = reference_case("bd").unwrap();
    assert_eq!((cases.len(), reference.forces.len()), (7, 7));
    let mut turning = 0;
    for ((c, block), ft) in cases.iter().zip(&blocks).zip(&reference.forces) {
        let named = |name: &str| -> f64 {
            let line = block
                .lines()
                .find(|l| l.split('=').next().unwrap().trim() == name);
            let value = line.unwrap().split_once('=').unwrap().1;
            value.split_whitespace().next().unwrap().parse().unwrap()
        };
        let motion = &c["motion"];
        assert_eq!(motion.as_object().unwrap().len(), 6);
        for (key, names) in [
            ("attitude", ["bank", "elevation", "heading"]),
            ("xyz_cg", ["X_cg", "Y_cg", "Z_cg"]),
        ] {
            for (k, name) in names.iter().enumerate() {
                let (got, want) = (f(&motion[key][k]), named(name));
                assert!(
                    (got - want).abs() <= 5.001e-6 * want.abs().max(1e-6),
                    "case {} {name}: {got} for {want}",
                    c["case"]
                );
            }
        }
        for (k, (name, sign)) in [("pb/2V", -1.0), ("qc/2V", 1.0), ("rb/2V", -1.0)]
            .iter()
            .enumerate()
        {
            let (got, want) = (f(&motion["rates"][k]), sign * ft.scalar(name).unwrap());
            assert!((got - want).abs() <= 5.001e-6, "{name}: {got} for {want}");
            turning += i32::from(want.abs() > 1e-3);
        }
        let lengths = ["Cref", "Bref", "Lunit"].map(|k| f(&motion[k]));
        assert_eq!(lengths, [10.0, 116.6, 0.0254]);
    }
    assert!(turning >= 10, "{turning}");
}
