//! T1125: `--polars` finds the strips' Reynolds numbers in the run case's
//! own units (`volar_aero::polar::unit_scales` of the `.mass` file,
//! `strip_conditions_in_units`), not in SI.
//!
//! - plane (ft/s and slug/ft^3 by plane.mass) with a side file giving
//!   the wing's first section a polar: `volar solve --polars` trims and
//!   prints the FT listing of the library's `trim_case_with_polars` (which
//!   uses those units) byte for byte, where it used to refuse the density
//!   0.0005846 as outside the ISA.
//! - The library's Reynolds numbers in those units are not the SI
//!   reading's (the SI reading has no ISA density at all).

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_aero::polar::{UnitScales, strip_conditions_in_units, unit_scales};
use volar_aero::{AxisOptions, Listing, Prepared, SolvedState};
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

/// plane's files with `plane.polars` (the wing's first section on
/// tests/data/polars/root.csv) beside them.
fn scratch() -> PathBuf {
    let d = std::env::temp_dir().join(format!("volar-polars-units-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in ["plane.avl", "plane.mass", "plane.run"] {
        std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
    }
    std::fs::copy(
        workspace_root().join("tests/data/polars/root.csv"),
        d.join("root.csv"),
    )
    .unwrap();
    std::fs::write(d.join("plane.polars"), "WING, 1, root.csv\n").unwrap();
    d
}

#[test]
fn plane_solves_in_its_own_units() {
    use volar_aero::{TRIM_ITERATIONS, TrimOptions, case_constraints};
    let d = scratch();
    let case = volar_io::case::load(&d.join("plane.avl")).unwrap();
    let mesh = Mesh::from_avl(&case.avl, &d, false).unwrap();
    let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let prep = Prepared::new(&case.avl, &mesh, run.mach, run.xyz_ref, run.xyz_ref).unwrap();
    let axes = AxisOptions::default();
    let t = volar_aero::polar::trim_case_with_polars(
        &prep,
        &case,
        &mesh,
        0,
        axes,
        TrimOptions::default(),
        &vec![0.0; mesh.n_designs],
        TRIM_ITERATIONS,
    )
    .unwrap();
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &t.point,
        solution: &t.solution,
        run_case: 0,
        axes,
    };
    let want = state.text(Listing::Ft);
    let out = volar(&d, &["solve", "plane.avl", "--polars", "plane.polars"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), want);
    // The polars change the drag: not the CDCL solve.
    let plain = volar(&d, &["solve", "plane.avl"]);
    assert_ne!(text(&plain.stdout), want);

    // The units: feet and slugs, not SI.
    let volar_io::case::RunFile::Read { tables, .. } = &case.run else {
        panic!("plane.run")
    };
    let scales = unit_scales(case.mass.as_ref()).unwrap();
    assert_ne!(scales, UnitScales::SI);
    let own = strip_conditions_in_units(&mesh, &tables.parval[0], scales).unwrap();
    // A model aircraft at about 20 m/s: chords of 0.1 to 0.4 m.
    assert!(
        own.reynolds.iter().all(|r| (1e4..1e6).contains(r)),
        "{:?}",
        own.reynolds
    );
    assert!(strip_conditions_in_units(&mesh, &tables.parval[0], UnitScales::SI).is_err());
}
