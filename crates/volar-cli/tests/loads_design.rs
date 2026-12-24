//! T1217: `volar loads --design NAME=VAL` gives the loads with the design
//! variables' changes (AVL's DELDES), as `volar solve --design` solves.
//!
//! - A temp copy `twist.avl` of testcdcl-section (direct run case,
//!   tests/data/polars' section.run) with a `DESIGN twist 1.0` line on its
//!   tip section: the CSV with `--design twist=2` (and `twist=-1.5`) equals
//!   `write_csv` of `Prepared::loads` with that DELDES at the run case's
//!   state byte for byte and differs from the plain loads; `twist=0`
//!   equals them. With `--json` the loads are the same numbers.
//! - A temp copy of test.avl with the same line on its wing tip
//!   (tests/data/polars' test.run, trimmed): the CSV with `--design
//!   twist=3` equals the library's loads at `Session::exec`'s trim with
//!   that DELDES byte for byte, and differs from the loads with the change
//!   about the trim without it.
//! - An unknown name is one error line listing the design variables.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_aero::loads::{Load, read_csv, write_csv};
use volar_aero::{AxisOptions, Prepared, Session, TRIM_ITERATIONS};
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

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = volar(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        text(&out.stderr)
    );
    text(&out.stdout)
}

/// Writes `to` as the sample `from` with a DESIGN line after its line
/// `tip`.
fn with_design(dir: &Path, from: &str, tip: &str, to: &str) {
    // Windows checks text files out with CRLF line ends.
    let avl = std::fs::read_to_string(runs_dir().join(from))
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(avl.matches(tip).count(), 1);
    let twisted = avl.replace(tip, &format!("{tip}DESIGN\ntwist 1.0\n"));
    std::fs::write(dir.join(to), twisted).unwrap();
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-loads-design-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    with_design(
        &d,
        "testcdcl-section.avl",
        "1.000   2.75   0.000   0.708    0.     0         0.0\n",
        "twist.avl",
    );
    with_design(
        &d,
        "test.avl",
        "0.2     5.0    1.0     0.6     0.0   0          0\n",
        "twist-test.avl",
    );
    std::fs::copy(runs_dir().join("sd7037.dat"), d.join("sd7037.dat")).unwrap();
    let data = workspace_root().join("tests/data/polars");
    std::fs::copy(data.join("section.run"), d.join("twist.run")).unwrap();
    std::fs::copy(data.join("test.run"), d.join("twist-test.run")).unwrap();
    d
}

/// `write_csv` of `Prepared::loads` of `twist.avl` at run case 1's
/// (direct) state with `deldes`.
fn library(dir: &Path, deldes: &[f64]) -> String {
    let case = volar_io::case::load(&dir.join("twist.avl")).unwrap();
    let mesh = Mesh::from_avl(&case.avl, dir, false).unwrap();
    assert_eq!(mesh.n_designs, 1);
    let point = volar_aero::operating_point(
        &case.run,
        &case.avl.header,
        mesh.n_controls,
        0,
        AxisOptions::default(),
    )
    .unwrap();
    let prep = Prepared::new(&case.avl, &mesh, point.mach, point.xyz_ref, point.xyz_ref).unwrap();
    write_csv(&prep.loads(&mesh, &point, deldes).unwrap())
}

#[test]
fn direct_case_equals_the_library() {
    let d = scratch("direct");
    let plain = ok(&d, &["loads", "twist.avl"]);
    assert_eq!(plain, library(&d, &[0.0]));
    for (arg, value) in [("twist=2", 2.0), ("twist=-1.5", -1.5)] {
        let got = ok(&d, &["loads", "twist.avl", "--design", arg]);
        assert_eq!(got, library(&d, &[value]), "{arg}");
        assert_ne!(got, plain, "{arg}");
        // The JSON holds the same numbers (T1210 reads them back).
        let json: serde_json::Value =
            serde_json::from_str(&ok(&d, &["loads", "twist.avl", "--design", arg, "--json"]))
                .unwrap();
        let loads = json["loads"].as_array().unwrap();
        let rows = read_csv(&got).unwrap();
        assert_eq!(loads.len(), rows.len());
        for (j, l) in loads.iter().zip(&rows) {
            let force = match l {
                Load::Surface(e) => e.force,
                Load::Viscous(v) => v.force,
                Load::Body(_) => panic!("testcdcl-section has no bodies"),
                Load::Couple(_) => panic!("no couples without --couples"),
            };
            let f: Vec<f64> = j["force"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            assert_eq!(f, [force.x, force.y, force.z], "{arg}");
        }
    }
    assert_eq!(
        ok(&d, &["loads", "twist.avl", "--design", "twist=0"]),
        plain
    );
}

/// `write_csv` of `Prepared::loads` of `twist-test.avl` with `deldes`
/// at run case 1's trim with `trim_deldes` (a fresh session).
fn trimmed_library(dir: &Path, trim_deldes: &[f64], deldes: &[f64]) -> String {
    let case = volar_io::case::load(&dir.join("twist-test.avl")).unwrap();
    let mesh = Mesh::from_avl(&case.avl, dir, false).unwrap();
    assert_eq!(mesh.n_designs, 1);
    let axes = AxisOptions::default();
    let c = volar_aero::case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let point = Session::new()
        .exec(&case.avl, &mesh, &c, trim_deldes, TRIM_ITERATIONS, axes)
        .unwrap()
        .point;
    let prep = Prepared::new(&case.avl, &mesh, point.mach, point.xyz_ref, point.xyz_ref).unwrap();
    write_csv(&prep.loads(&mesh, &point, deldes).unwrap())
}

#[test]
fn trimmed_case_trims_with_the_change() {
    let d = scratch("trimmed");
    let plain = ok(&d, &["loads", "twist-test.avl"]);
    assert_eq!(plain, trimmed_library(&d, &[0.0], &[0.0]));
    let got = ok(&d, &["loads", "twist-test.avl", "--design", "twist=3"]);
    assert_eq!(got, trimmed_library(&d, &[3.0], &[3.0]));
    assert_ne!(got, plain);
    // The trim itself saw the change (the elevator moved).
    assert_ne!(got, trimmed_library(&d, &[0.0], &[3.0]));
}

#[test]
fn unknown_design_names_are_refused() {
    let d = scratch("unknown");
    let out = volar(&d, &["loads", "twist.avl", "--design", "camber=1"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(
        text(&out.stderr),
        "volar loads: --design camber=1: twist.avl has no design variable named \"camber\" \
         (its design variables: twist)\n"
    );
}
