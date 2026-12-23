//! T739: `volar trim --json` prints each trimmed case as `volar solve
//! --json` does (schema `docs/schema/solve.schema.json`, checked in
//! json_schema.rs): the converged state, EXEC's Newton steps (`trim`),
//! the totals and the forces.
//!
//! - plane's case 1, bd's banked case 2 and test's direct case 1: the
//!   state (alpha, beta, rates), every deflection, the totals and every
//!   Newton step read back bit for bit to `exec` in this process (3, 4
//!   and 1 steps).
//! - A case that can't trim is listed under `skipped` with AVL's message
//!   (exit code 1).

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
use volar_aero::{
    AxisOptions, Session, TRIM_ITERATIONS, case_constraints, exec, references, total_force_values,
};
use volar_geom::mesh::Mesh;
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

fn same(what: &str, got: &Value, want: f64) -> usize {
    let g = got.as_f64().unwrap_or_else(|| panic!("{what}: {got}"));
    assert_eq!(g.to_bits(), want.to_bits(), "{what}: {g:e} vs {want:e}");
    1
}

#[test]
fn states_and_steps_bit_for_bit() {
    let dir = runs_dir();
    let mut steps = Vec::new();
    let mut numbers = 0;
    for (name, k) in [("plane", 1), ("bd", 2), ("test", 1)] {
        let path = dir.join(format!("{name}.avl"));
        let case = volar_io::case::load(&path).unwrap();
        let file = &case.avl;
        let bytes = std::fs::read(&path).unwrap();
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let mesh = Mesh::from_avl(file, &dir, latin1).unwrap();
        let axes = AxisOptions::default();
        let n = file.control_names().len();
        let rc = case_constraints(&case.run, &file.header, n, k - 1).unwrap();
        let t = exec(
            file,
            &mesh,
            &rc.icon,
            &rc.conval,
            &Session::new().start(&rc, n),
            &vec![0.0; mesh.n_designs],
            TRIM_ITERATIONS,
            axes,
            rc.xyz_ref,
        )
        .unwrap();
        let out = volar(
            &dir,
            &[
                "trim",
                "--json",
                &format!("{name}.avl"),
                "--case",
                &k.to_string(),
            ],
        );
        assert_eq!(out.status.code(), Some(0), "{name}: {}", text(&out.stderr));
        assert_eq!(text(&out.stderr), "", "{name}");
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(v["skipped"], Value::Array(vec![]));
        let c = &v["cases"][0];
        assert_eq!(c["case"], k);
        let what = |s: &str| format!("{name} {s}");
        let p = &t.point;
        let tv = total_force_values(p, &t.solution, references(&file.header), axes);
        // The state as the FT listing prints it (AVL's degrees).
        numbers += same(&what("alpha"), &c["state"]["alpha"], tv.alpha);
        numbers += same(&what("beta"), &c["state"]["beta"], tv.beta);
        let controls = c["controls"].as_array().unwrap();
        assert_eq!(controls.len(), p.delcon.len());
        for (j, (g, d)) in controls.iter().zip(&p.delcon).enumerate() {
            numbers += same(&what(&format!("control {j}")), &g["deflection"], *d);
        }
        numbers += same(&what("CL"), &c["totals"]["CL"], tv.cl);
        numbers += same(&what("CD"), &c["totals"]["CD"], tv.cd);
        let trim = c["trim"].as_array().unwrap();
        assert_eq!(trim.len(), t.steps.len(), "{name}");
        for (i, (j, s)) in trim.iter().zip(&t.steps).enumerate() {
            numbers += same(&what(&format!("step {i} alpha")), &j["alpha"], s.alpha);
            numbers += same(&what(&format!("step {i} beta")), &j["beta"], s.beta);
            numbers += same(
                &what(&format!("step {i} largest")),
                &j["largest_residual"],
                s.largest_residual,
            );
            for (key, want) in [("step", &s.step), ("residuals", &s.residuals)] {
                let got = j[key].as_array().unwrap();
                assert_eq!(got.len(), want.len(), "{name} {key}");
                for (x, (g, w)) in got.iter().zip(want).enumerate() {
                    numbers += same(&what(&format!("step {i} {key} {x}")), g, *w);
                }
            }
        }
        steps.push(trim.len());
    }
    assert_eq!(steps, [3, 4, 1]);
    assert_eq!(numbers, 167);
}

#[test]
fn a_failed_trim_is_skipped() {
    let dir = std::env::temp_dir().join(format!("volar-trim-json-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(runs_dir().join("circle.avl"), dir.join("circle.avl")).unwrap();
    let run = std::fs::read_to_string(runs_dir().join("circle.run"))
        .unwrap()
        .replace("\r\n", "\n");
    let line = " alpha        ->  alpha       =   5.72958    \n";
    assert!(run.contains(line));
    std::fs::write(
        dir.join("circle.run"),
        run.replace(line, " alpha        ->  CL          =   9.00000    \n"),
    )
    .unwrap();
    let out = volar(&dir, &["trim", "--json", "circle.avl"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stderr), "");
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["cases"], Value::Array(vec![]));
    let skipped = v["skipped"].as_array().unwrap();
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0]["case"], 1);
    let why = skipped[0]["message"].as_str().unwrap();
    assert!(
        why.starts_with("run case 1 of circle.run: Cannot trim.  Alpha too large.  a =   "),
        "{why}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
