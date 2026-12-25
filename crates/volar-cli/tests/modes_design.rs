//! T2986: `volar modes --design NAME=VAL` builds each case's system with
//! the design variables' changes, as MODE does after OPER's `DE` command
//! (`DELDES` stays set).
//!
//! - supra with `--design twist=1.5`, every run case: the trimmed state,
//!   SYSMAT's A and B and, with `--approximate`, APPMAT's equal real AVL's
//!   (`tests/data/modedesign`) to 1e-12 of their peak, and the eigenvalues
//!   those of AVL's A to 1e-8 of the fastest; each differs from the run without the option.
//! - `--design twist=0` prints the plain eigenvalues byte for byte, and the
//!   JSON names every design variable with its value (testdes' five).
//! - With `--polars` the trim is `volar trim --polars --design`'s, bit for
//!   bit.
//! - An unknown name is one error line, exit code 1; `--animate` refuses the
//!   option.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
use volar_dyn::eigenvalues;
use volar_testdata::{StateSystem, parse_sys, runs_dir, workspace_root};

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn json(dir: &Path, args: &[&str]) -> Value {
    let out = volar(dir, args);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{args:?}: {err}");
    serde_json::from_slice(&out.stdout).unwrap()
}

fn folder(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-modes-design-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The rows of `m`, a matrix of the JSON.
fn rows(m: &Value) -> Vec<Vec<f64>> {
    let row = |r: &Value| {
        let r = r.as_array().unwrap();
        r.iter().map(|x| x.as_f64().unwrap()).collect()
    };
    m.as_array().unwrap().iter().map(row).collect()
}

/// The largest difference of two matrices over the peak of `want`.
fn difference(got: &[Vec<f64>], want: &[Vec<f64>]) -> f64 {
    assert_eq!(got.len(), want.len());
    let peak = want.iter().flatten().fold(0.0f64, |m, x| m.max(x.abs()));
    let mut worst = 0.0f64;
    for (g, w) in got.iter().zip(want) {
        assert_eq!(g.len(), w.len());
        for (g, w) in g.iter().zip(w) {
            worst = worst.max((g - w).abs());
        }
    }
    worst / peak
}

#[test]
fn the_systems_are_avls_after_de() {
    let text =
        std::fs::read_to_string(workspace_root().join("tests/data/modedesign/supra.txt")).unwrap();
    let avl = parse_sys(&text).unwrap();
    assert_eq!(avl.len(), 5);
    let d = folder("avl");
    for approximate in [false, true] {
        let sys = d.join(format!("{approximate}.sys"));
        let sys = sys.to_str().unwrap();
        let mut args = vec!["modes", "supra.avl", "--json", "-q", "--force"];
        args.extend(["--system", sys]);
        if approximate {
            args.push("--approximate");
        }
        let plain = json(&runs_dir(), &args);
        args.extend(["--design", "twist=1.5"]);
        let twisted = json(&runs_dir(), &args);
        let cases = twisted["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 5);
        for ((case, plain), want) in cases
            .iter()
            .zip(plain["cases"].as_array().unwrap())
            .zip(&avl)
        {
            let what = format!("case {} approximate {approximate}", want.run);
            assert_eq!(case["case"], want.run, "{what}");
            assert_eq!(case["designs"], serde_json::json!({"twist": 1.5}));
            assert!(plain.get("designs").is_none());
            let (state, system): (_, &StateSystem) = if approximate {
                (&want.app_state, &want.appmat)
            } else {
                (&want.state, &want.sysmat)
            };
            let alpha = case["state"]["alpha"].as_f64().unwrap().to_radians();
            assert!((alpha - state.alfa).abs() <= 1e-12, "{what}: {alpha}");
            let (a, b) = (rows(&case["matrices"]["a"]), rows(&case["matrices"]["b"]));
            let (da, db) = (difference(&a, &system.a), difference(&b, &system.b));
            assert!(da <= 1e-12 && db <= 1e-12, "{what}: A {da:e}, B {db:e}");
            let without = difference(&rows(&plain["matrices"]["a"]), &system.a);
            assert!(without > 1e-5, "{what}: {without:e} without the twist");
            // The eigenvalues are those of AVL's A.
            let (vee, unitl, bref) = (state.parval[11], state.refs[0], state.refs[3]);
            let speed = case["state"]["velocity"].as_f64().unwrap();
            assert_eq!(speed, vee, "{what}");
            let m = std::array::from_fn(|i| std::array::from_fn(|j| system.a[i][j]));
            let values = eigenvalues(&m, vee, bref, unitl).unwrap();
            let got = case["eigenvalues"].as_array().unwrap();
            assert_eq!(got.len(), values.len(), "{what}");
            // Over the fastest mode's size: the slow spiral's digits hang on
            // A's last ones (the four roots at zero are close to it).
            let size = values
                .iter()
                .fold(0.0f64, |m, v| m.max(v.re.abs() + v.im.abs()));
            for v in &values {
                let near = got
                    .iter()
                    .map(|g| {
                        let part = |k: &str| g[k].as_f64().unwrap();
                        (part("re") - v.re).abs() + (part("im") - v.im).abs()
                    })
                    .fold(f64::INFINITY, f64::min);
                assert!(near <= 1e-8 * size, "{what}: {v:?} off by {near:e}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn zero_is_the_plain_model_and_the_json_names_them_all() {
    let plain = volar(&runs_dir(), &["modes", "supra.avl", "--case", "1"]);
    let zero = volar(
        &runs_dir(),
        &["modes", "supra.avl", "--case", "1", "--design", "twist=0"],
    );
    assert!(plain.status.success() && zero.status.success());
    assert_eq!(plain.stdout, zero.stdout);
    let twisted = volar(
        &runs_dir(),
        &["modes", "supra.avl", "--case", "1", "--design", "twist=1"],
    );
    assert_ne!(plain.stdout, twisted.stdout);
    // The last value of a name given twice holds, as when DE sets it again.
    let twice = ["--design", "twist=9", "--design", "twist=1"];
    let twice = volar(
        &runs_dir(),
        &[&["modes", "supra.avl", "--case", "1"][..], &twice].concat(),
    );
    assert_eq!(twisted.stdout, twice.stdout);
}

/// The section polars' trim of a wing whose tip a design variable twists.
#[test]
fn with_polars_it_is_volar_trims_state() {
    let d = folder("polars");
    let avl = std::fs::read_to_string(runs_dir().join("test.avl"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut lines: Vec<&str> = avl.split('\n').collect();
    let at = lines
        .iter()
        .position(|l| l.split_whitespace().next() == Some("AFILE"));
    lines.splice(at.unwrap()..at.unwrap(), ["DESIGN", "Root 1.0"]);
    std::fs::write(d.join("test.avl"), lines.join("\n")).unwrap();
    let data = workspace_root().join("tests/data/polars");
    for f in ["test.run", "test.polars", "root.csv", "tip.csv"] {
        std::fs::copy(data.join(f), d.join(f)).unwrap();
    }
    for f in std::fs::read_dir(runs_dir()).unwrap() {
        let f = f.unwrap().path();
        if f.extension().is_some_and(|e| e == "dat") {
            std::fs::copy(&f, d.join(f.file_name().unwrap())).unwrap();
        }
    }
    let common = [
        "test.avl",
        "--case",
        "1",
        "--json",
        "-q",
        "--polars",
        "test.polars",
        "--cl=0.5",
    ];
    let run = |command: &str, more: &[&str]| json(&d, &[&[command][..], &common, more].concat());
    let design = ["--design", "Root=2"];
    let (trim, modes) = (run("trim", &design), run("modes", &design));
    let alpha = |v: &Value| v["cases"][0]["state"]["alpha"].as_f64().unwrap();
    assert_eq!(alpha(&trim), alpha(&modes));
    assert_ne!(alpha(&modes), alpha(&run("modes", &[])));
    assert_eq!(
        modes["cases"][0]["designs"],
        serde_json::json!({"Root": 2.0})
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn refusals() {
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    for (args, message) in [
        (
            ["supra.avl", "--design", "twst=1"],
            "volar modes: --design twst=1: supra.avl has no design variable named \"twst\" \
             (its design variables: twist); did you mean `twist`?\n",
        ),
        (
            ["plane.avl", "--design", "twist=1"],
            "volar modes: --design twist=1: plane.avl has no design variable named \"twist\" \
             (it has none)\n",
        ),
    ] {
        let out = volar(&runs_dir(), &[&["modes", "-q"][..], &args].concat());
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(text(&out.stdout), "");
        assert_eq!(text(&out.stderr), message);
    }
    let out = volar(
        &runs_dir(),
        &[
            "modes",
            "supra.avl",
            "--case",
            "1",
            "--animate",
            "frames",
            "--design",
            "twist=1",
        ],
    );
    assert_eq!(out.status.code(), Some(2));
    let err = text(&out.stderr);
    assert!(err.contains("cannot be used with"), "{err}");
    assert!(!runs_dir().join("frames").exists());
}
