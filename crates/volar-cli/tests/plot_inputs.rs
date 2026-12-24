//! T2842: the numbers the VS Code extension's plots are drawn from, for the
//! samples whose plots AVL itself drew (`tests/data/plots/*/*.ps`,
//! `tools/run_avl_plots.sh`): `tests/data/plots/vanilla/case-1.json` holds the
//! `volar/geometry` and (T2847) `volar/geometryItems` answers and run case 1 of `volar solve --json
//! --elements`, rounded to 9 decimals, for the extension's unit tests
//! (editors/vscode/src/unit-test), which compare the plots with AVL's. This
//! test keeps those files what VOLAR gives.
//!
//! `VOLAR_UPDATE_SNAPSHOTS=1` writes them again.

use std::process::Command;

use serde_json::{Value, json};
use volar_testdata::runs_dir;

/// The largest difference allowed: half a unit of the ninth decimal each
/// way (the numbers are lengths up to 120 and coefficients).
const TOL: f64 = 2e-9;

fn rounded(v: Value) -> Value {
    match v {
        Value::Number(n) if n.is_f64() => {
            // `+ 0.0`: no "-0.0" for a rounded-off negative.
            json!((n.as_f64().unwrap() * 1e9).round() / 1e9 + 0.0)
        }
        Value::Array(a) => a.into_iter().map(rounded).collect(),
        Value::Object(o) => o.into_iter().map(|(k, v)| (k, rounded(v))).collect(),
        v => v,
    }
}

fn same(at: &str, got: &Value, want: &Value) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            assert!((a - b).abs() <= TOL, "{at}: {a} now, {b} in the file");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{at}");
            for (k, (a, b)) in a.iter().zip(b).enumerate() {
                same(&format!("{at}[{k}]"), a, b);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert!(a.keys().eq(b.keys()), "{at}: {:?}", a.keys());
            for (k, a) in a {
                same(&format!("{at}.{k}"), a, &b[k]);
            }
        }
        _ => assert_eq!(got, want, "{at}"),
    }
}

#[test]
fn the_plots_inputs_are_what_volar_gives() {
    for name in ["vanilla", "plane", "bd"] {
        let avl = runs_dir().join(format!("{name}.avl"));
        let bytes = std::fs::read(&avl).unwrap();
        let text = volar_io::text::decode(&bytes).text.into_owned();
        let geometry = volar_lsp::geometry::avl_geometry(&text, Some(&avl));
        let out = Command::new(env!("CARGO_BIN_EXE_volar"))
            .current_dir(runs_dir())
            .args(["solve", &format!("{name}.avl"), "--json", "--elements"])
            .arg("--quiet")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let mut solve: Value = serde_json::from_slice(&out.stdout).unwrap();
        let items = volar_lsp::geometry::avl_geometry_items(&text, Some(&avl));
        let got = rounded(
            json!({"geometry": geometry, "items": items, "case": solve["cases"][0].take()}),
        );
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../tests/data/plots/{name}/case-1.json"));
        if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
            std::fs::write(&file, format!("{got}\n")).unwrap();
        }
        let want: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        same(name, &got, &want);
        assert_eq!(got["geometry"]["status"], "loaded");
        assert_eq!(got["case"]["case"], 1);
    }
}

/// T2855: the off-body flow's arrows: `volar/survey`'s result for the points
/// of the survey AVL plotted for bd (`geometry-flow.ps`, `whole-flow.ps`).
#[test]
fn the_flow_plots_inputs_are_what_volar_gives() {
    let avl = runs_dir().join("bd.avl");
    let bytes = std::fs::read(&avl).unwrap();
    let text = volar_io::text::decode(&bytes).text.into_owned();
    let cli = std::path::Path::new(env!("CARGO_BIN_EXE_volar"));
    let points = "60,-20,-5:60,20,-5:60,20,10:60,-20,10:5:4";
    let answer = volar_lsp::run::survey(
        Some(cli),
        &avl,
        (1, points, &Value::Null),
        &text,
        None,
        None,
    );
    assert_eq!(answer["ok"], true, "{answer}");
    let mut result = answer["result"].clone();
    result["file"] = json!("bd.avl");
    result["run"] = json!("bd.run");
    let got = rounded(result);
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data/plots/bd/survey.json");
    if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&file, format!("{got}\n")).unwrap();
    }
    let want: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    same("survey", &got, &want);
    assert_eq!(got["points"].as_array().unwrap().len(), 20);
}

/// T2845: the root locus plot's numbers: `volar/roots`' result for the
/// samples whose MODE plot AVL drew, without the eigenvectors.
#[test]
fn the_root_plots_inputs_are_what_volar_gives() {
    for (name, cases) in [("plane", 1), ("bd", 7)] {
        let avl = runs_dir().join(format!("{name}.avl"));
        let bytes = std::fs::read(&avl).unwrap();
        let text = volar_io::text::decode(&bytes).text.into_owned();
        let cli = std::path::Path::new(env!("CARGO_BIN_EXE_volar"));
        let answer = volar_lsp::run::roots(Some(cli), &avl, &text, None, None);
        assert_eq!(answer["ok"], true, "{answer}");
        let mut result = answer["result"].clone();
        result["file"] = json!(format!("{name}.avl"));
        result["run"] = json!(format!("{name}.run"));
        for c in result["cases"].as_array_mut().unwrap() {
            for m in c["modes"].as_array_mut().unwrap() {
                m.as_object_mut().unwrap().remove("vector");
            }
        }
        let got = rounded(result);
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../tests/data/plots/{name}/roots.json"));
        if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
            std::fs::write(&file, format!("{got}\n")).unwrap();
        }
        let want: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        same(name, &got, &want);
        assert_eq!(got["cases"].as_array().unwrap().len(), cases);
    }
}
