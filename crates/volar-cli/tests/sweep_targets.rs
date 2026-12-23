//! T1560: `volar sweep` over a trim target (`path = "CL"`) gives each
//! point as `volar trim --cl X` trims it, bit for bit; the dry run names
//! the column as the CSV does; a target without a use is refused.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::Value;
use volar_testdata::runs_dir;

fn volar(dir: &Path, args: &[&str]) -> std::process::Output {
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

fn folder(tag: &str, sweep: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-cli-sweep-targets-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("s.toml"), sweep).unwrap();
    d
}

fn sweep_of(model: &str, params: &str) -> String {
    format!(
        "[sweep]\nmodel = {:?}\n{params}\n[output]\ncolumns = [\"CL\", \"CD\", \"Cm\"]\n",
        runs_dir()
            .join(format!("{model}.avl"))
            .display()
            .to_string()
    )
}

#[test]
fn each_point_is_volar_trim_cl() {
    let values = ["0.3", "0.5", "-0.1"];
    let sweep = sweep_of(
        "plane",
        &format!(
            "[[parameter]]\npath = \"CL\"\nvalues = [{}]\n",
            values.join(", ")
        ),
    );
    let d = folder("cl", &sweep);
    let out = volar(&d, &["sweep", "s.toml"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let csv = text(&out.stdout);
    let mut lines = csv.lines();
    assert_eq!(
        lines.next(),
        Some(
            "target(CL),CL,CD,Cm,iterations,trim(alpha),trim(aileron),trim(elevator),trim(rudder),error"
        )
    );
    let rows: Vec<Vec<f64>> = lines
        .map(|l| {
            let l = l.strip_suffix(',').expect("no error");
            l.split(',').map(|x| x.parse().unwrap()).collect()
        })
        .collect();
    assert_eq!(rows.len(), values.len());
    for (row, x) in rows.iter().zip(values) {
        let out = volar(
            &runs_dir(),
            &["trim", "plane.avl", "--json", &format!("--cl={x}")],
        );
        assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        let case = &v["cases"][0];
        let num = |v: &Value| v.as_f64().unwrap();
        let deflection = |k: usize| num(&case["controls"][k]["deflection"]);
        assert_eq!(row[0], x.parse::<f64>().unwrap());
        for (got, want) in [
            (row[1], num(&case["totals"]["CL"])),
            (row[2], num(&case["totals"]["CD"])),
            (row[3], num(&case["totals"]["Cm"])),
            (row[5], num(&case["state"]["alpha"])),
            (row[6], deflection(0)),
            (row[7], deflection(1)),
            (row[8], deflection(2)),
        ] {
            assert_eq!(got.to_bits(), want.to_bits(), "CL {x}: {got} {want}");
        }
        assert_eq!(row[4] as usize, case["trim"].as_array().unwrap().len());
    }
    let out = volar(&d, &["sweep", "s.toml", "--dry-run"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(text(&out.stdout), "target(CL)\n0.3\n0.5\n-0.1\n");
    let _ = std::fs::remove_dir_all(&d);
}

/// The refusal, with its line, is the editor's diagnostic on it.
#[test]
fn an_unused_target_is_refused_as_the_editor_marks_it() {
    let p = |n: &str| format!("[[parameter]]\npath = \"{n}\"\nvalues = [0.1]\n");
    for (tag, model, params, line, message) in [
        (
            "cy",
            "plane",
            p("CY"),
            3,
            "`CY` is a trim target, but the base run case trims no variable to it",
        ),
        (
            "direct",
            "square",
            p("CL"),
            3,
            "`CL` is a trim target, but the base run case trims no variable to it",
        ),
        (
            "both",
            "plane",
            p("elevator") + &p("Cm"),
            6,
            "`Cm` is the trim target of `elevator`, which the sweep sets directly: sweep one of them",
        ),
        ("used", "plane", p("Cm") + &p("CL"), 0, ""),
    ] {
        let sweep = sweep_of(model, &params);
        let d = folder(tag, &sweep);
        let out = volar(&d, &["sweep", "s.toml"]);
        let marked: Vec<(u32, String)> =
            volar_lsp::sweep::sweep_diagnostics_at(&sweep, Some(&d.join("s.toml")))
                .into_iter()
                .filter(|m| m.severity == Some(lsp_types::DiagnosticSeverity::ERROR))
                .map(|m| (m.range.start.line + 1, m.message))
                .collect();
        if line == 0 {
            assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
            assert_eq!(marked, []);
        } else {
            assert_eq!(out.status.code(), Some(1));
            assert!(out.stdout.is_empty());
            let note = if tag == "both" {
                "volar sweep: note: Run case 1 trims elevator; at each point the sweep sets elevator directly instead, so that trim is dropped.\n"
            } else {
                ""
            };
            assert_eq!(
                text(&out.stderr),
                format!("{note}volar sweep: line {line}: {message}\n")
            );
            assert_eq!(marked, [(line, message.to_string())]);
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
