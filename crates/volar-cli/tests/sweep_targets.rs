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
        volar_testdata::test_id()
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

/// T2590: the "trims" note and the refusals match a rate (`pb/2V` in the
/// run file, `pb2V` in a sweep file) and a control whose name AVL cuts to
/// 12 bytes, in the run, the dry run and the editor alike.
#[test]
fn rates_and_long_control_names_are_matched() {
    let long = "aileron_outerLR";
    let read = |ext: &str| {
        std::fs::read_to_string(runs_dir().join(format!("plane.{ext}")))
            .unwrap()
            .replace("\r\n", "\n")
    };
    let avl = read("avl").replace("aileron ", &format!("{long} "));
    assert!(avl.contains(long));
    // Case 1: the roll rate to Cl = 0, the (renamed) aileron to Cn, the
    // rudder direct.
    let mut run = String::new();
    for line in read("run").lines() {
        let line = match line.split_once("->") {
            Some((v, _)) if v.trim() == "pb/2V" => {
                " pb/2V        ->  Cl roll mom =   0.00000".to_string()
            }
            Some((v, _)) if v.trim() == "aileron" => {
                " aileron_oute ->  Cn yaw  mom =   0.00000".to_string()
            }
            Some((v, _)) if v.trim() == "rudder" => {
                " rudder       ->  rudder      =   0.00000".to_string()
            }
            _ => line.to_string(),
        };
        run.push_str(&line);
        run.push('\n');
    }
    let p = |n: &str| format!("[[parameter]]\npath = \"{n}\"\nvalues = [0.01]\n");
    let note = |n: &str| {
        format!(
            "Run case 1 trims {n}; at each point the sweep sets {n} directly instead, so that trim is dropped."
        )
    };
    let refusal = |t: &str, n: &str| {
        format!(
            "`{t}` is the trim target of `{n}`, which the sweep sets directly: sweep one of them"
        )
    };
    for (params, dropped, error) in [
        (p("pb2V"), vec!["pb2V"], None),
        (p(long), vec![long], None),
        (p("Cl") + &p("Cn"), vec![], None),
        (p("pb2V") + &p("Cn"), vec!["pb2V"], None),
        (
            p("pb2V") + &p("Cl"),
            vec!["pb2V"],
            Some(refusal("Cl", "pb2V")),
        ),
        (p(long) + &p("Cn"), vec![long], Some(refusal("Cn", long))),
    ] {
        let sweep = format!("[sweep]\nmodel = \"plane.avl\"\n{params}");
        let d = folder("rates", &sweep);
        std::fs::write(d.join("plane.avl"), &avl).unwrap();
        std::fs::write(d.join("plane.run"), &run).unwrap();
        let want: Vec<Value> = dropped
            .iter()
            .map(|n| serde_json::json!({"path": n, "message": note(n)}))
            .collect();
        let out = volar(&d, &["sweep", "s.toml", "--dry-run", "--json"]);
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(v["dropped_trims"], Value::from(want.clone()), "{params}");
        let here = d.join("s.toml");
        let form = volar_lsp::sweep::sweep_form_at(&sweep, Some(&here));
        assert_eq!(form["dropped_trims"], Value::from(want), "{params}");
        let errors: Vec<String> = volar_lsp::sweep::sweep_diagnostics_at(&sweep, Some(&here))
            .into_iter()
            .filter(|m| m.severity == Some(lsp_types::DiagnosticSeverity::ERROR))
            .map(|m| m.message)
            .collect();
        assert_eq!(
            errors,
            error.iter().cloned().collect::<Vec<_>>(),
            "{params}"
        );
        let out = volar(&d, &["sweep", "s.toml"]);
        let stderr = text(&out.stderr);
        for n in &dropped {
            assert!(
                stderr.contains(&format!("volar sweep: note: {}\n", note(n))),
                "{stderr}"
            );
        }
        assert_eq!(stderr.matches("note:").count(), dropped.len(), "{stderr}");
        match error {
            None => assert_eq!(out.status.code(), Some(0), "{stderr}"),
            Some(e) => {
                assert_eq!(out.status.code(), Some(1));
                assert!(stderr.ends_with(&format!("line 6: {e}\n")), "{stderr}");
            }
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
