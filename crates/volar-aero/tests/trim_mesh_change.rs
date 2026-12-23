//! T785: a kept setup must not serve another geometry of the same size.
//! A `Session` keeps its `Prepared` (influence matrices, unit solutions,
//! velocity matrices) while the Mach number, the reference points and the
//! setup options stay; the mesh is checked by its counts and by a
//! fingerprint of every number in it. Vanilla with its horizontal tail
//! moved 0.01 aft has the same counts, so only the fingerprint tells the
//! two apart: the session builds a new setup, and its trim equals one on a
//! setup built for the moved tail, bit for bit. The old setup would give
//! another trim, so the check matters.

mod common;

use std::sync::Arc;

use common::load_case;
use volar_aero::{
    AxisOptions, Prepared, RunConstraints, Session, TRIM_ITERATIONS, Trimmed, case_constraints,
    exec_with_setup,
};
use volar_geom::mesh::Mesh;
use volar_io::case::Case;
use volar_testdata::runs_dir;

/// Vanilla's mesh with the surface `name` moved `dx` aft (its
/// `TRANSLATE`), built as `load_case` builds the file's own.
fn moved(case: &Case, name: &str, dx: f64) -> (Case, Mesh) {
    let mut case = case.clone();
    let s = case
        .avl
        .surfaces
        .iter_mut()
        .find(|s| s.name.trim() == name)
        .unwrap_or_else(|| panic!("no surface {name}"));
    s.translate[0] += dx;
    let mesh = Mesh::from_avl(&case.avl, &runs_dir(), false).unwrap();
    (case, mesh)
}

fn run_case(case: &Case, mesh: &Mesh) -> RunConstraints {
    case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap()
}

fn exec(session: &mut Session, case: &Case, mesh: &Mesh, run: &RunConstraints) -> Trimmed {
    session
        .exec(
            &case.avl,
            mesh,
            run,
            &vec![0.0; mesh.n_designs],
            TRIM_ITERATIONS,
            AxisOptions::default(),
        )
        .unwrap()
}

/// A trim from `start` on a setup built for `setup_mesh`, the state
/// worked out on `mesh`.
fn trim_on(
    setup_mesh: &Mesh,
    case: &Case,
    mesh: &Mesh,
    run: &RunConstraints,
    start: &volar_aero::OperatingPoint,
) -> Trimmed {
    let prepared =
        Prepared::new(&case.avl, setup_mesh, run.mach, run.xyz_ref, run.xyz_ref).unwrap();
    exec_with_setup(
        &prepared,
        &case.avl,
        mesh,
        &run.icon,
        &run.conval,
        start,
        &vec![0.0; mesh.n_designs],
        TRIM_ITERATIONS,
        AxisOptions::default(),
    )
    .unwrap()
}

#[test]
fn a_moved_tail_builds_a_new_setup() {
    let (case, mesh) = load_case("vanilla");
    assert!(mesh.bodies.is_empty(), "vanilla has no body setup point");
    let (moved_case, moved_mesh) = moved(&case, "H-stab", 0.01);
    // Same counts, other numbers.
    assert_eq!(moved_mesh.vortices.len(), mesh.vortices.len());
    assert_eq!(moved_mesh.strips.len(), mesh.strips.len());
    assert_eq!(moved_mesh.surfaces.len(), mesh.surfaces.len());
    assert_ne!(moved_mesh, mesh);
    let run = run_case(&case, &mesh);
    assert_eq!(run, run_case(&moved_case, &moved_mesh));

    let mut session = Session::new();
    exec(&mut session, &case, &mesh, &run);
    let first = session.kept_setup().unwrap();
    let start = session.start(&run, mesh.n_controls);
    let second = exec(&mut session, &moved_case, &moved_mesh, &run);
    let kept = session.kept_setup().unwrap();
    assert!(!Arc::ptr_eq(&first, &kept), "the old setup was kept");

    // The trim equals one on a setup built for the moved tail ...
    let fresh = trim_on(&moved_mesh, &moved_case, &moved_mesh, &run, &start);
    assert!(
        second == fresh,
        "the session's trim differs from a fresh setup's"
    );
    // ... and the old setup would have given another one.
    let stale = trim_on(&mesh, &moved_case, &moved_mesh, &run, &start);
    assert!(stale != fresh, "the stale setup gives the same trim");
    let de = (stale.point.delcon[2] - fresh.point.delcon[2]).abs();
    assert!(de > 1e-6, "elevator moved only {de:e}");
}

#[test]
fn the_same_mesh_keeps_the_setup() {
    let (case, mesh) = load_case("vanilla");
    let run = run_case(&case, &mesh);
    let mut session = Session::new();
    exec(&mut session, &case, &mesh, &run);
    let first = session.kept_setup().unwrap();
    // The same mesh rebuilt from the file is the same mesh.
    let (same_case, same_mesh) = moved(&case, "H-stab", 0.0);
    assert_eq!(same_mesh, mesh);
    exec(&mut session, &same_case, &same_mesh, &run);
    assert!(Arc::ptr_eq(&first, &session.kept_setup().unwrap()));
    exec(&mut session, &case, &mesh, &run);
    assert!(Arc::ptr_eq(&first, &session.kept_setup().unwrap()));
}

#[test]
fn a_sign_of_zero_is_another_mesh() {
    // -0.0 and 0.0 compare equal but are other bits: the fingerprint
    // tells them apart, so a setup is only kept for the very same numbers.
    let (case, mesh) = load_case("vanilla");
    let run = run_case(&case, &mesh);
    let mut signed = mesh.clone();
    let v = signed
        .vortices
        .iter_mut()
        .find(|v| v.left.y == 0.0 || v.control_point.z == 0.0)
        .expect("vanilla has a vortex with a zero coordinate");
    if v.left.y == 0.0 {
        v.left.y = -v.left.y;
    } else {
        v.control_point.z = -v.control_point.z;
    }
    assert_eq!(signed, mesh);
    let mut session = Session::new();
    exec(&mut session, &case, &mesh, &run);
    let first = session.kept_setup().unwrap();
    exec(&mut session, &case, &signed, &run);
    assert!(!Arc::ptr_eq(&first, &session.kept_setup().unwrap()));
}
