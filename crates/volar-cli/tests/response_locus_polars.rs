//! T1117: `volar response --polars FILE` and `volar locus --polars FILE`
//! build their system as `volar modes --polars` does (T1116): the run case
//! trimmed with the section polars from a fresh session, then SYSMAT.
//!
//! - test.avl with tests/data/polars' test.run and test.polars: the
//!   elevator step response is `step_response` of that system, the CSV
//!   equal byte for byte; the locus's first row (the case's own speed)
//!   holds `volar modes --polars`' eigenvalues to the table's printed
//!   digits, and differs from the locus without `--polars`.
//! - `--polars` with `--approximate` or `--rate-terms` is a usage error;
//!   an unreadable side file is one error line, exit 1.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_aero::polar::{
    polar_drag, polar_moment, read_side_file, strip_conditions_in_units, strip_weights, unit_scales,
};
use volar_aero::{AxisOptions, Prepared, Session, TRIM_ITERATIONS, TrimOptions, case_constraints};
use volar_geom::mesh::Mesh;
use volar_testdata::{runs_dir, workspace_root};

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn json(dir: &Path, args: &[&str]) -> serde_json::Value {
    let out = volar(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-response-locus-polars-{tag}-{}",
        volar_testdata::test_id()
    ));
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

/// The polar-trimmed SYSMAT system of test.avl's run case 1 and its
/// velocity, built with the library as modes_polars.rs builds it.
fn polar_system(d: &Path) -> (volar_dyn::sysmat::StateSpace, f64) {
    let case = volar_io::case::load(&d.join("test.avl")).unwrap();
    let mesh = Mesh::from_avl(&case.avl, d, false).unwrap();
    let volar_io::case::RunFile::Read { tables, .. } = &case.run else {
        panic!("test.run reads")
    };
    let parval = tables.parval[0];
    let text = std::fs::read_to_string(d.join("test.polars")).unwrap();
    let span = read_side_file(&text, &case.avl, d).unwrap();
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
    let t = volar_aero::exec::exec_with_polars(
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
    let inputs = volar_aero::sys_inputs(&case.avl, &mesh, parval, None, &t.solution);
    let system = volar_dyn::sysmat(&inputs).unwrap();
    (system, parval[volar_dyn::sysmat::ip::VEE])
}

#[test]
fn response_is_the_polar_systems_step_response() {
    let d = scratch("response");
    let (system, _) = polar_system(&d);
    let out = volar(
        &d,
        &[
            "response",
            "test.avl",
            "--polars",
            "test.polars",
            "--control",
            "elevator",
            "--step",
            "1",
            "--time",
            "2",
            "--dt",
            "0.05",
            "-q",
        ],
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let n = 40;
    let t: Vec<f64> = (0..=n).map(|k| f64::from(k) * 0.05).collect();
    let mut u = vec![0.0; system.b[0].len()];
    u[2] = 1.0; // elevator, test.avl's third control
    let want = volar_dyn::response::response_csv(
        &t,
        &volar_dyn::response::step_response(&system.a, &system.b, &u, &t),
    );
    assert_eq!(String::from_utf8(out.stdout).unwrap(), want);
    // Without --polars the response is another one.
    let plain = volar(
        &d,
        &[
            "response",
            "test.avl",
            "--control",
            "elevator",
            "--step",
            "1",
            "--time",
            "2",
            "--dt",
            "0.05",
            "-q",
        ],
    );
    assert_eq!(plain.status.code(), Some(0));
    assert_ne!(String::from_utf8(plain.stdout).unwrap(), want);
}

/// The numbers of a locus table's first data row after the swept value.
fn first_row(text: &str) -> Vec<f64> {
    let row = text.lines().find(|l| !l.starts_with('#')).unwrap();
    row.split_whitespace()
        .skip(1)
        .map(|w| w.parse().unwrap())
        .collect()
}

#[test]
fn locus_starts_at_the_polar_modes() {
    let d = scratch("locus");
    let (_, velocity) = polar_system(&d);
    let sweep = format!("{velocity}:{}:2", 2.0 * velocity);
    let out = volar(
        &d,
        &[
            "locus",
            "test.avl",
            "--polars",
            "test.polars",
            "--speed",
            &sweep,
            "-q",
        ],
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    let row = first_row(&text);
    let mut got: Vec<(f64, f64)> = row.chunks(2).map(|c| (c[0], c[1])).collect();
    got.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let modes = eigen_json(&json(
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
    assert_eq!(got.len(), modes.len());
    for ((gr, gi), (wr, wi)) in got.iter().zip(&modes) {
        // The table prints 8 significant digits (`%.7e`).
        for (g, w) in [(gr, wr), (gi, wi)] {
            assert!((g - w).abs() <= 6e-8 * w.abs() + 1e-300, "{g} vs {w}");
        }
    }
    let plain = volar(&d, &["locus", "test.avl", "--speed", &sweep, "-q"]);
    assert_eq!(plain.status.code(), Some(0));
    assert_ne!(first_row(&String::from_utf8(plain.stdout).unwrap()), row);
}

#[test]
fn usage_errors_and_an_unreadable_side_file() {
    let d = scratch("errors");
    for args in [
        &[
            "response",
            "test.avl",
            "--polars",
            "test.polars",
            "--control",
            "elevator",
            "--step",
            "1",
            "--approximate",
        ][..],
        &[
            "response",
            "test.avl",
            "--polars",
            "test.polars",
            "--control",
            "elevator",
            "--step",
            "1",
            "--rate-terms",
        ][..],
        &[
            "locus",
            "test.avl",
            "--polars",
            "test.polars",
            "--speed",
            "10:20:2",
            "--approximate",
        ][..],
        &[
            "locus",
            "test.avl",
            "--polars",
            "test.polars",
            "--speed",
            "10:20:2",
            "--rate-terms",
        ][..],
    ] {
        let out = volar(&d, args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
    }
    for (cmd, rest) in [
        ("response", &["--control", "elevator", "--step", "1"][..]),
        ("bode", &["--control", "elevator"][..]),
        ("locus", &["--speed", "10:20:2"][..]),
    ] {
        let mut args = vec![cmd, "test.avl", "--polars", "missing.polars", "-q"];
        args.extend_from_slice(rest);
        let out = volar(&d, &args);
        assert_eq!(out.status.code(), Some(1), "{cmd}");
        assert!(out.stdout.is_empty(), "{cmd}");
        let err = String::from_utf8(out.stderr).unwrap();
        assert_eq!(err.lines().count(), 1, "{err}");
        assert!(err.starts_with(&format!("volar {cmd}: ")), "{err}");
        assert!(err.contains("missing.polars"), "{err}");
    }
}
