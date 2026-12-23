//! T909: `volar runcases` marks each run case that needs trim (a variable
//! driven by a constraint other than its own value) and names the
//! constraints.
//!
//! - All 16 sample `.run` files: the cases marked (JSON `trim` not empty)
//!   are exactly those volar-aero's `operating_point` refuses as needing
//!   trim, which `volar solve` then trims: 46 of the 50 cases; the variables listed
//!   are those whose constraint is not their own.
//! - `--needs-trim` notes them on stderr after the file's warnings, one
//!   line per case (exact text for vanilla and b737); stdout is unchanged.
//! - `--needs-trim` can't go with `--json` (exit code 2).

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
use volar_aero::{AxisOptions, DirectError, operating_point};
use volar_io::case::{RunFile, load};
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

fn run_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|n| n.strip_suffix(".run").map(str::to_string))
        .filter(|n| dir.join(format!("{n}.avl")).is_file())
        .collect();
    names.sort();
    names
}

#[test]
fn marked_cases_are_the_trimmed_ones() {
    let dir = runs_dir();
    let names = run_names(&dir);
    assert_eq!(names.len(), 16);
    let (mut marked, mut all) = (0, 0);
    for name in &names {
        let out = volar(&dir, &["runcases", "--json", &format!("{name}.run")]);
        assert_eq!(out.status.code(), Some(0), "{name}");
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        let case = load(&dir.join(format!("{name}.avl"))).unwrap();
        let RunFile::Read { tables, .. } = &case.run else {
            panic!("{name}")
        };
        let n = case.avl.control_names().len();
        for (ir, c) in v["cases"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} case {}", ir + 1);
            let listed: Vec<&str> = c["trim"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t.as_str().unwrap())
                .collect();
            let needs = matches!(
                operating_point(&case.run, &case.avl.header, n, ir, AxisOptions::default()),
                Err(DirectError::Trimmed { .. })
            );
            assert_eq!(!listed.is_empty(), needs, "{at}: {listed:?}");
            // Each listed variable's constraint differs from its name; the
            // others' equals it (or is unset).
            for (k, var) in c["variables"].as_array().unwrap().iter().enumerate() {
                let name_ = var["variable"].as_str().unwrap();
                let own = match var["constraint"].as_str() {
                    None => true,
                    Some(con) => {
                        tables.icon[ir][k] == 0
                            || con == name_
                            || (k == 0 && con == "alpha")
                            || (k == 1 && con == "beta")
                    }
                };
                assert_eq!(listed.contains(&name_), !own, "{at}: {name_}");
            }
            marked += usize::from(needs);
            all += 1;
        }
    }
    assert_eq!((marked, all), (46, 50));
}

#[test]
fn notes_on_stderr() {
    let dir = runs_dir();
    let plain = volar(&dir, &["runcases", "vanilla.run"]);
    let out = volar(&dir, &["runcases", "vanilla.run", "--needs-trim"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(out.stdout, plain.stdout);
    let line = |k: usize| {
        format!(
            "vanilla.run: note: run case {k} needs trim: alpha -> CL, aileron -> Cl roll mom, \
             elevator -> Cm pitchmom, rudder -> Cn yaw  mom\n"
        )
    };
    assert_eq!(text(&out.stderr), (1..=5).map(line).collect::<String>());
    let out = volar(&dir, &["runcases", "b737.run", "--needs-trim"]);
    assert_eq!(
        text(&out.stderr),
        "b737.run: note: run case 1 needs trim: alpha -> CL, elevator -> Cm pitchmom\n"
    );
    // A direct case: no note.
    let out = volar(&dir, &["runcases", "test.run", "--needs-trim"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(text(&out.stderr), "");
    let out = volar(&dir, &["runcases", "test.run", "--needs-trim", "--json"]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(text(&out.stdout), "");
}
