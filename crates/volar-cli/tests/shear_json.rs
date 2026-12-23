//! T737: `volar shear --json FILE.avl` prints each run case's shear and
//! bending-moment curves (AVL's VM listing) as one JSON object (schema
//! `docs/schema/shear.schema.json`, checked in json_schema.rs).
//!
//! - vanilla's case 1 (trimmed by VOLAR from a fresh session) and test's
//!   case 1 (direct): every number reads back bit for bit to volar-aero's
//!   `shear_bending` of the same solve in this process.
//! - vanilla (`--case all`), bd, test and testdes: each case's numbers,
//!   put back into volar-aero's structs, give `volar shear --case N`'s text
//!   and its `--mrf` file byte for byte (`shear_bending_text`,
//!   `shear_bending_mrf`).
//! - A run case that doesn't exist: the text's message, no JSON, exit 1;
//!   `--json` can't go with `--mrf`.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
use volar_aero::mrf::shear_bending_mrf;
use volar_aero::{
    AxisOptions, References, Session, ShearHeader, ShearStation, SurfaceShear, TRIM_ITERATIONS,
    case_constraints, exec, operating_point, references, shear_bending, shear_bending_text, solve,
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

fn num(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap(),
        Value::String(s) if s == "NaN" => f64::NAN,
        Value::String(s) if s == "Infinity" => f64::INFINITY,
        Value::String(s) if s == "-Infinity" => f64::NEG_INFINITY,
        _ => panic!("not a number: {v}"),
    }
}

fn shear_json(dir: &Path, args: &[&str]) -> Value {
    let mut all = vec!["shear", "--json"];
    all.extend_from_slice(args);
    let out = volar(dir, &all);
    assert_eq!(out.status.code(), Some(0), "{all:?}: {}", text(&out.stderr));
    assert_eq!(text(&out.stderr), "", "{all:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}

fn station(v: &Value) -> ShearStation {
    assert_eq!(v.as_object().unwrap().len(), 3);
    ShearStation {
        y: num(&v["y"]),
        shear: num(&v["shear"]),
        moment: num(&v["moment"]),
    }
}

/// One case's surfaces as volar-aero's structs, with their names.
fn surfaces(c: &Value) -> Vec<(String, SurfaceShear)> {
    c["surfaces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            let st: Vec<ShearStation> = s["stations"]
                .as_array()
                .unwrap()
                .iter()
                .map(station)
                .collect();
            assert!(st.len() >= 3);
            (
                s["name"].as_str().unwrap().to_string(),
                SurfaceShear {
                    y_min: num(&s["y_min"]),
                    y_max: num(&s["y_max"]),
                    root: st[0],
                    strips: st[1..st.len() - 1].to_vec(),
                    tip: st[st.len() - 1],
                },
            )
        })
        .collect()
}

/// Every case of `v` through the writers against `volar shear --case N`
/// and its `--mrf` file; the number of cases.
fn agrees_with_text(dir: &Path, file: &str, v: &Value) -> usize {
    assert_eq!(v["file"], file);
    assert_eq!(v["skipped"], Value::Array(vec![]));
    let cases = v["cases"].as_array().unwrap();
    for c in cases {
        let k = c["case"].as_u64().unwrap().to_string();
        let out_file = std::env::temp_dir().join(format!(
            "volar-shear-json-{}-{file}-{k}.txt",
            volar_testdata::test_id()
        ));
        let mrf = format!("--mrf={}", out_file.display());
        let out = volar(dir, &["shear", file, "--case", &k, &mrf]);
        assert_eq!(out.status.code(), Some(0), "{file} {k}");
        let named = surfaces(c);
        let named: Vec<(&str, &SurfaceShear)> =
            named.iter().map(|(n, s)| (n.as_str(), s)).collect();
        let head = ShearHeader {
            title: c["title"].as_str().unwrap(),
            mach: num(&c["Mach"]),
            alpha: num(&c["alpha"]),
            beta: num(&c["beta"]),
            cl: num(&c["CL"]),
            refs: References {
                sref: num(&c["Sref"]),
                cref: 0.0,
                bref: num(&c["Bref"]),
            },
        };
        assert_eq!(
            shear_bending_text(&head, &named),
            text(&out.stdout),
            "{file} {k}"
        );
        let written = std::fs::read_to_string(&out_file).unwrap();
        std::fs::remove_file(&out_file).unwrap();
        assert_eq!(shear_bending_mrf(&head, &named), written, "{file} {k}");
    }
    cases.len()
}

#[test]
fn cases_through_the_writers() {
    let dir = runs_dir();
    let mut cases = 0;
    let v = shear_json(&dir, &["vanilla.avl", "--case", "all"]);
    assert_eq!(v["run"], "vanilla.run");
    cases += agrees_with_text(&dir, "vanilla.avl", &v);
    for file in ["bd.avl", "test.avl", "testdes.avl"] {
        let v = shear_json(&dir, &[file]);
        cases += agrees_with_text(&dir, file, &v);
    }
    assert_eq!(cases, 8);
}

#[test]
fn bit_for_bit() {
    let dir = runs_dir();
    let mut numbers = 0;
    for name in ["vanilla", "test"] {
        let path = dir.join(format!("{name}.avl"));
        let case = volar_io::case::load(&path).unwrap();
        let file = &case.avl;
        let bytes = std::fs::read(&path).unwrap();
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let mesh = Mesh::from_avl(file, &dir, latin1).unwrap();
        let axes = AxisOptions::default();
        let n = file.control_names().len();
        let deldes = vec![0.0; mesh.n_designs];
        let solution = match operating_point(&case.run, &file.header, n, 0, axes) {
            Ok(point) => solve(file, &mesh, &point, &deldes).unwrap(),
            Err(volar_aero::DirectError::Trimmed { .. }) => {
                let rc = case_constraints(&case.run, &file.header, n, 0).unwrap();
                let start = Session::new().start(&rc, n);
                exec(
                    file,
                    &mesh,
                    &rc.icon,
                    &rc.conval,
                    &start,
                    &deldes,
                    TRIM_ITERATIONS,
                    axes,
                    rc.xyz_ref,
                )
                .unwrap()
                .solution
            }
            Err(e) => panic!("{name}: {e}"),
        };
        let cnc: Vec<f64> = solution.strips.iter().map(|s| s.cnc).collect();
        let want = shear_bending(&mesh, &cnc, references(&file.header));
        let v = shear_json(&dir, &[&format!("{name}.avl")]);
        let got = surfaces(&v["cases"][0]);
        assert_eq!(got.len(), want.len(), "{name}");
        for (((n, g), w), s) in got.iter().zip(&want).zip(&mesh.surfaces) {
            assert_eq!(n, &s.name);
            let pairs = [(g.y_min, w.y_min), (g.y_max, w.y_max)];
            let mut all: Vec<(f64, f64)> = pairs.to_vec();
            assert_eq!(g.strips.len(), w.strips.len(), "{name} {n}");
            for (a, b) in std::iter::once((&g.root, &w.root))
                .chain(g.strips.iter().zip(&w.strips))
                .chain(std::iter::once((&g.tip, &w.tip)))
            {
                all.extend([(a.y, b.y), (a.shear, b.shear), (a.moment, b.moment)]);
            }
            for (a, b) in all {
                assert_eq!(a.to_bits(), b.to_bits(), "{name} {n}: {a:e} vs {b:e}");
                numbers += 1;
            }
        }
    }
    eprintln!("{numbers} numbers bit for bit");
    assert_eq!(numbers, 326);
}

#[test]
fn refused() {
    let dir = runs_dir();
    let out = volar(&dir, &["shear", "--json", "testdes.avl", "--case", "2"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    let plain = volar(&dir, &["shear", "testdes.avl", "--case", "2"]);
    assert_eq!(text(&out.stderr), text(&plain.stderr));
    assert!(text(&out.stderr).starts_with("volar shear: "));
    let out = volar(&dir, &["shear", "--json", "test.avl", "--mrf=x.txt"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        text(&out.stderr)
            .starts_with("error: the argument '--json' cannot be used with '--mrf <FILE>'"),
        "{}",
        text(&out.stderr)
    );
}
