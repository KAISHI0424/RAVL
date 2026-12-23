//! T736: `volar hinge --json FILE.avl` prints the HM table of each run
//! case asked for as one JSON object (schema `docs/schema/hinge.schema.json`,
//! checked in json_schema.rs).
//!
//! - vanilla (`--case all`, every case trimmed by VOLAR), b737's case 1 and
//!   testdes (AVL's default case, no controls): each case's numbers, put
//!   back through volar-aero's `hinge_table`, give `volar hinge --case N`'s
//!   text byte for byte; the `moment` is `hinge_moment_dimensional` of the
//!   `chinge` bit for bit, and `density`, `velocity`, `Sref` and `Cref`
//!   are the run case's and the `.avl` file's.
//! - vanilla's case 1 at AVL's state (the T381 overrides from AVL's
//!   `ft-1.txt`): the names and deflections of AVL's table, and the
//!   hinge moments to AVL's printed digits.
//! - A run case that doesn't exist: the text's message, no JSON, exit 1.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
use volar_aero::{HingeRow, References, hinge_moment_dimensional, hinge_table};
use volar_testdata::{outputs_dir, reference_case, runs_dir};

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

fn json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", text(&out.stdout)))
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
}

/// Every case of `v` against `volar hinge --case N`'s text; the number of
/// control lines checked.
fn agrees_with_text(dir: &Path, file: &str, v: &Value, run: Option<&str>) -> usize {
    assert_eq!(v["file"], file);
    assert_eq!(v["run"], run.map_or(Value::Null, Value::from));
    assert_eq!(v["skipped"], Value::Array(vec![]));
    let mut lines = 0;
    for c in v["cases"].as_array().unwrap() {
        let k = c["case"].as_u64().unwrap().to_string();
        let out = volar(dir, &["hinge", file, "--case", &k]);
        assert_eq!(out.status.code(), Some(0), "{file} {k}");
        let refs = References {
            sref: f(&c["Sref"]),
            cref: f(&c["Cref"]),
            bref: 0.0,
        };
        let (density, velocity) = (f(&c["density"]), f(&c["velocity"]));
        let hinges = c["hinges"].as_array().unwrap();
        let rows: Vec<HingeRow> = hinges
            .iter()
            .map(|h| HingeRow {
                name: h["name"].as_str().unwrap(),
                chinge: f(&h["chinge"]),
                deflection: f(&h["deflection"]),
            })
            .collect();
        for (h, r) in hinges.iter().zip(&rows) {
            match hinge_moment_dimensional(r.chinge, refs, density, velocity) {
                Some(m) => assert_eq!(f(&h["moment"]).to_bits(), m.to_bits(), "{file} {k}"),
                None => assert_eq!(h["moment"], Value::Null, "{file} {k}"),
            }
        }
        assert_eq!(
            hinge_table(refs, &rows, density, velocity),
            text(&out.stdout),
            "{file} case {k}"
        );
        lines += rows.len();
    }
    lines
}

#[test]
fn cases_agree_with_the_text() {
    let dir = runs_dir();
    let out = volar(&dir, &["hinge", "--json", "--case", "all", "vanilla.avl"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(text(&out.stderr), "");
    let v = json(&out);
    assert_eq!(v["cases"].as_array().unwrap().len(), 5);
    let mut lines = agrees_with_text(&dir, "vanilla.avl", &v, Some("vanilla.run"));
    for c in v["cases"].as_array().unwrap() {
        // vanilla.run's density and velocity, the .avl file's Sref, Cref.
        assert_eq!((f(&c["Sref"]), f(&c["Cref"])), (9.0, 0.9), "{}", c["case"]);
        assert_eq!(f(&c["density"]), 0.2);
    }
    let out = volar(&dir, &["hinge", "--json", "b737.avl"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let v = json(&out);
    assert_eq!(
        (f(&v["cases"][0]["density"]), f(&v["cases"][0]["velocity"])),
        (0.38, 250.0)
    );
    lines += agrees_with_text(&dir, "b737.avl", &v, Some("b737.run"));
    let out = volar(&dir, &["hinge", "--json", "testdes.avl"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let v = json(&out);
    // RUNINI's density 1 and velocity 0 without a run file.
    assert_eq!(
        (f(&v["cases"][0]["density"]), f(&v["cases"][0]["velocity"])),
        (1.0, 0.0)
    );
    assert_eq!(agrees_with_text(&dir, "testdes.avl", &v, None), 0);
    // vanilla's four controls in five cases, b737's five.
    assert_eq!(lines, 25);
}

#[test]
fn vanilla_at_avls_state() {
    let dir = runs_dir();
    let ft = &reference_case("vanilla").unwrap().forces[0];
    let mut args = vec![
        "hinge".to_string(),
        "--json".into(),
        "vanilla.avl".into(),
        format!("--alpha={:e}", ft.scalar("Alpha").unwrap()),
        format!("--beta={:e}", ft.scalar("Beta").unwrap()),
    ];
    for (c, d) in &ft.controls {
        args.push(format!("--control={c}={d:e}"));
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = volar(&dir, &args);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let v = json(&out);
    let hinges = v["cases"][0]["hinges"].as_array().unwrap().clone();
    assert_eq!(hinges.len(), ft.controls.len());
    let avl = std::fs::read_to_string(outputs_dir().join("vanilla/text/hm-1.txt")).unwrap();
    let avl: Vec<&str> = avl.lines().skip(6).take(hinges.len()).collect();
    let peak = hinges
        .iter()
        .fold(0.0f64, |m, h| m.max(f(&h["chinge"]).abs()));
    for ((h, (c, d)), line) in hinges.iter().zip(&ft.controls).zip(&avl) {
        assert_eq!(h["name"], c.as_str());
        assert_eq!(line[..17].trim(), c);
        assert_eq!(f(&h["deflection"]).to_bits(), d.to_bits(), "{c}");
        let printed: Vec<f64> = line[17..]
            .split_whitespace()
            .map(|t| t.parse().unwrap())
            .collect();
        let chinge = f(&h["chinge"]);
        // G12.4 keeps 4 significant digits; AVL's noise lines (below
        // 1e-10 of the largest) only have to be noise here too.
        if printed[0].abs() < 1e-10 * peak {
            assert!(chinge.abs() < 1e-10 * peak, "{c}: {chinge}");
        } else {
            // Half a unit of G12.4's fourth significant digit.
            let half = 0.5 * 10f64.powf(printed[0].abs().log10().floor() - 3.0);
            assert!(
                (chinge - printed[0]).abs() <= half * (1.0 + 1e-12),
                "{c}: {chinge} vs {}",
                printed[0]
            );
        }
    }
}

#[test]
fn missing_case_prints_no_json() {
    let dir = runs_dir();
    let out = volar(&dir, &["hinge", "--json", "testdes.avl", "--case", "2"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    let plain = volar(&dir, &["hinge", "testdes.avl", "--case", "2"]);
    assert_eq!(text(&out.stderr), text(&plain.stderr));
    assert!(text(&out.stderr).starts_with("volar hinge: "));
}
