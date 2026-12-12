//! T1116: `ravl modes --polars FILE` trims each run case with the section
//! polars from a fresh session (as `ravl trim --polars`) before building
//! its system.
//!
//! - test.avl with tests/data/polars' test.run and test.polars: the
//!   library's trim (`exec_with_polars` from a fresh session's start, EXEC's
//!   full iterations) gives `ravl trim --polars --json`'s elevator bit for
//!   bit, and the eigenvalues of SYSMAT at that state (`sys_inputs`,
//!   `sysmat`, `ravl_dyn::eigen::eigenvalues`) equal `ravl modes --polars
//!   --json`'s bit for bit (as a set; the command sorts them); they differ
//!   from the plain `ravl modes` ones.
//! - `--polars` with `--approximate` or `--rate-terms` is a usage error
//!   (exit 2, nothing on stdout); an unreadable side file is one error
//!   line, exit 1.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use ravl_aero::polar::{
    polar_drag, polar_moment, read_side_file, strip_conditions_in_units, strip_weights, unit_scales,
};
use ravl_aero::{AxisOptions, Prepared, Session, TRIM_ITERATIONS, TrimOptions, case_constraints};
use ravl_geom::mesh::Mesh;
use ravl_testdata::{runs_dir, workspace_root};

fn ravl(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("ravl")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn json(dir: &Path, args: &[&str]) -> serde_json::Value {
    let out = ravl(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn scratch() -> PathBuf {
    // One folder per call: the tests run in parallel in one process.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("ravl-modes-polars-{}-{k}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in ["test.avl", "sd7037.dat"] {
        std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
    }
    let data = workspace_root().join("tests/data/polars");
    for f in ["test.run", "test.polars", "root.csv", "tip.csv"] {
        std::fs::copy(data.join(f), d.join(f)).unwrap();
    }
    d
}

/// Eigenvalues as (re, im) sorted by bits, for comparing as sets.
fn sorted(mut v: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    v
}

fn eigen_json(v: &serde_json::Value) -> Vec<(f64, f64)> {
    sorted(
        v["cases"][0]["eigenvalues"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| (e["re"].as_f64().unwrap(), e["im"].as_f64().unwrap()))
            .collect(),
    )
}

#[test]
fn trimmed_with_polars_then_sysmat() {
    let d = scratch();
    let case = ravl_io::case::load(&d.join("test.avl")).unwrap();
    let mesh = Mesh::from_avl(&case.avl, &d, false).unwrap();
    let ravl_io::case::RunFile::Read { tables, .. } = &case.run else {
        panic!("test.run reads")
    };
    let parval = tables.parval[0];
    let text = std::fs::read_to_string(d.join("test.polars")).unwrap();
    let span = read_side_file(&text, &case.avl, &d).unwrap();
    let scales = unit_scales(None).unwrap();
    let reynolds = strip_conditions_in_units(&mesh, &parval, scales)
        .unwrap()
        .reynolds;
    let weights = strip_weights(&case.avl).unwrap();
    let n = mesh.n_controls;
    let c = case_constraints(&case.run, &case.avl.header, n, 0).unwrap();
    let start = Session::new().start(&c, n);
    let drag = polar_drag(&span, &weights, &reynolds, start.mach);
    let moment = polar_moment(&span, &weights, &reynolds, start.mach);
    let prep = Prepared::new(&case.avl, &mesh, start.mach, c.xyz_ref, c.xyz_ref).unwrap();
    let deldes = vec![0.0; mesh.n_designs];
    let t = ravl_aero::exec::exec_with_polars(
        &prep,
        &case.avl,
        &mesh,
        &c.icon,
        &c.conval,
        &start,
        &deldes,
        TRIM_ITERATIONS,
        AxisOptions::default(),
        TrimOptions::default(),
        &drag,
        &moment,
    )
    .unwrap();
    // The same trim as `ravl trim --polars`.
    let trim = json(
        &d,
        &[
            "trim",
            "test.avl",
            "--polars",
            "test.polars",
            "--json",
            "-q",
        ],
    );
    let controls = trim["cases"][0]["controls"].as_array().unwrap();
    let elevator = controls.iter().find(|c| c["name"] == "elevator").unwrap();
    assert_eq!(elevator["deflection"].as_f64(), Some(t.point.delcon[2]));
    // SYSMAT at that state.
    let inputs = ravl_aero::sys_inputs(&case.avl, &mesh, parval, 1.0, &t.solution);
    let system = ravl_dyn::sysmat(&inputs).unwrap();
    let refs = ravl_aero::references(&case.avl.header);
    let want =
        ravl_dyn::eigen::eigenvalues(&system.a, parval[ravl_dyn::sysmat::ip::VEE], refs.bref, 1.0)
            .unwrap();
    let want = sorted(want.iter().map(|e| (e.re, e.im)).collect());
    let got = eigen_json(&json(
        &d,
        &[
            "modes",
            "test.avl",
            "--polars",
            "test.polars",
            "--json",
            "-q",
        ],
    ));
    assert_eq!(got, want);
    let plain = eigen_json(&json(&d, &["modes", "test.avl", "--json", "-q"]));
    assert_eq!(plain.len(), got.len());
    assert_ne!(plain, got);
}

#[test]
fn refusals() {
    let d = scratch();
    for extra in ["--approximate", "--rate-terms"] {
        let out = ravl(&d, &["modes", "test.avl", "--polars", "test.polars", extra]);
        assert_eq!(out.status.code(), Some(2), "{extra}");
        assert!(out.stdout.is_empty(), "{extra}");
    }
    let out = ravl(
        &d,
        &["modes", "test.avl", "--polars", "missing.polars", "-q"],
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(
        err.starts_with("ravl modes: can't read missing.polars: ") && err.lines().count() == 1,
        "{err}"
    );
}
