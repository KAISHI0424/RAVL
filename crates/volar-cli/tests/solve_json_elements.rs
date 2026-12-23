//! T2655: `--elements=gamma,force` adds each vortex's circulation and
//! force to the strips of `volar solve --json` and `volar trim --json`.
//!
//! - plane, bd, b737 and testdes, every run case: the values equal
//!   `Prepared::circulations` and `Prepared::vortex_forces` at the solved
//!   state bit for bit after the JSON, strip by strip, front to back.
//! - `volar loads --json`'s surface loads (q 1) are the same forces.
//! - With the two keys taken out the JSON is `--elements`' own, either
//!   name alone gives its key only, and `--elements=dcp` is `--elements`.
//! - Other names, and the two without `--json`, are refused.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
use volar_aero::{
    AxisOptions, OperatingPoint, Prepared, Session, TRIM_ITERATIONS, case_constraints, exec,
    operating_point,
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

fn json(dir: &Path, args: &[&str]) -> Value {
    let out = volar(dir, args);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{args:?}: {err}");
    serde_json::from_slice(&out.stdout).unwrap()
}

/// Each vortex's circulation and force at every run case of `name`, solved
/// directly or trimmed by EXEC from a fresh session, in this process.
fn in_process(dir: &Path, name: &str) -> Vec<(Vec<f64>, Vec<[f64; 3]>)> {
    let path = dir.join(format!("{name}.avl"));
    let c = volar_io::case::load(&path).unwrap();
    let file = &c.avl;
    let latin1 = volar_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    let mesh = Mesh::from_avl(file, dir, latin1).unwrap();
    let deldes = vec![0.0; mesh.n_designs];
    let axes = AxisOptions::default();
    let n = file.control_names().len();
    let cases = match &c.run {
        volar_io::case::RunFile::Read { tables, .. } => tables.nrun,
        _ => 1,
    };
    (0..cases)
        .map(|case| {
            let point: OperatingPoint = match operating_point(&c.run, &file.header, n, case, axes) {
                Ok(point) => point,
                Err(volar_aero::DirectError::Trimmed { .. }) => {
                    let rc = case_constraints(&c.run, &file.header, n, case).unwrap();
                    let start = Session::new().start(&rc, n);
                    let (icon, conval) = (&rc.icon, &rc.conval);
                    let steps = TRIM_ITERATIONS;
                    exec(
                        file, &mesh, icon, conval, &start, &deldes, steps, axes, rc.xyz_ref,
                    )
                    .unwrap()
                    .point
                }
                Err(e) => panic!("{name}: {e}"),
            };
            let prep = Prepared::new(file, &mesh, point.mach, point.xyz_ref, point.xyz_ref);
            let prep = prep.unwrap();
            let forces = prep.vortex_forces(&mesh, &point, &deldes).unwrap();
            let gamma = prep.circulations(&mesh, &point, &deldes).unwrap();
            let forces = forces.iter().map(|f| [f.force.x, f.force.y, f.force.z]);
            (gamma, forces.collect())
        })
        .collect()
}

/// Every strip of a case, in surface order.
fn strips(case: &Value) -> impl Iterator<Item = &Value> {
    let surfaces = case["surfaces"].as_array().unwrap();
    surfaces
        .iter()
        .flat_map(|s| s["strips"].as_array().unwrap())
}

fn bits(v: &Value) -> Vec<u64> {
    let list = v.as_array().unwrap();
    list.iter().map(|x| x.as_f64().unwrap().to_bits()).collect()
}

/// `v` without the strips' `keys`.
fn without(mut v: Value, keys: &[&str]) -> Value {
    for c in v["cases"].as_array_mut().unwrap() {
        for s in c["surfaces"].as_array_mut().unwrap() {
            for t in s["strips"].as_array_mut().unwrap() {
                for k in keys {
                    assert!(t.as_object_mut().unwrap().remove(*k).is_some(), "{k}");
                }
            }
        }
    }
    v
}

#[test]
fn the_values_are_the_librarys() {
    let dir = runs_dir();
    let (mut cases, mut vortices) = (0, 0);
    for name in ["plane", "bd", "b737", "testdes"] {
        let file = format!("{name}.avl");
        let want = in_process(&dir, name);
        for command in ["solve", "trim"] {
            let run = |elements: &str| {
                json(
                    &dir,
                    &[command, &file, "--json", "-q", "--case=all", elements],
                )
            };
            let v = run("--elements=gamma,force");
            let got = v["cases"].as_array().unwrap();
            assert_eq!(got.len(), want.len(), "{command} {name}");
            for (c, (gamma, force)) in got.iter().zip(&want) {
                let mut at = 0;
                for t in strips(c) {
                    let (g, f) = (bits(&t["gamma"]), t["force"].as_array().unwrap());
                    let n = t["dcp"].as_array().unwrap().len();
                    assert_eq!((g.len(), f.len()), (n, n));
                    for (k, f) in f.iter().enumerate() {
                        let what = format!("{command} {name} {} vortex {}", c["case"], at + k + 1);
                        assert_eq!(g[k], gamma[at + k].to_bits(), "{what}");
                        assert_eq!(bits(f), force[at + k].map(f64::to_bits), "{what}");
                    }
                    at += n;
                }
                assert_eq!(at, gamma.len());
                vortices += at;
                cases += 1;
            }
            let plain = run("--elements");
            assert_eq!(without(v, &["gamma", "force"]), plain, "{command} {name}");
            assert_eq!(run("--elements=dcp"), plain);
            assert_eq!(without(run("--elements=gamma"), &["gamma"]), plain);
            assert_eq!(without(run("--elements=force,dcp"), &["force"]), plain);
        }
    }
    // plane 1, bd 7, b737 1 and testdes 1, through both commands.
    assert_eq!((cases, vortices), (20, 10154));
}

#[test]
fn volar_loads_lists_the_same_forces() {
    let dir = runs_dir();
    for name in ["plane", "b737"] {
        let file = format!("{name}.avl");
        let v = json(&dir, &["solve", &file, "--json", "-q", "--elements=force"]);
        let got: Vec<Vec<u64>> = strips(&v["cases"][0])
            .flat_map(|t| t["force"].as_array().unwrap())
            .map(bits)
            .collect();
        let loads = json(&dir, &["loads", &file, "--json", "-q"]);
        let loads = loads["loads"].as_array().unwrap();
        let want: Vec<Vec<u64>> = loads
            .iter()
            .filter(|l| l["kind"] == "surface")
            .map(|l| bits(&l["force"]))
            .collect();
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn refusals() {
    let dir = runs_dir();
    for command in ["solve", "trim"] {
        for (args, code, want) in [
            (
                &["--json", "--elements=gamma,lift"][..],
                2,
                "`lift` is not one of dcp, gamma, force",
            ),
            (&["--json", "--elements="], 2, "is not one of dcp"),
            (
                &["--elements=force"],
                1,
                "--elements=gamma,force adds to the JSON: give --json too\n",
            ),
        ] {
            let out = volar(&dir, &[&[command, "plane.avl"], args].concat());
            assert_eq!(out.status.code(), Some(code), "{command} {args:?}");
            assert!(out.stdout.is_empty());
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(err.contains(want), "{command} {args:?}: {err}");
        }
        // The value needs its `=`: a file after `--elements` stays the file.
        let out = volar(&dir, &[command, "--elements", "plane.avl", "-q"]);
        assert_eq!(out.status.code(), Some(0));
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(text.contains("Vortex Strengths (by surface, by strip)"));
    }
}
