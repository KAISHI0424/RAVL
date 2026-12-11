//! T1081: trim with section polars. A wing-tail temp configuration trimmed
//! to CL 0.5 (alpha) and Cm 0 (elevator) with a constant section cm and a
//! cl-dependent cd: the CL and Cm residuals at the trimmed state are below
//! 1e-10, the Newton loop converges in as few iterations as without polars
//! (the Jacobian carries the polar terms), and the section cm moves the
//! elevator. Polars that give `None` everywhere trim as
//! `exec_with_options`, bit for bit (state, solution and steps).

use ravl_aero::exec::{
    AxisOptions, OperatingPoint, Prepared, TRIM_ITERATIONS, TrimOptions, constraint_residuals,
    exec_with_options, exec_with_polars, references,
};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::avl::{AvlFile, parse_avl};
use ravl_io::run::tables::Constraint;
use ravl_testdata::runs_dir;

const XREF: [f64; 3] = [0.3, 0.0, 0.0];

fn plane() -> (AvlFile, Mesh) {
    let avl = parse_avl(
        "Plane\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.3 0.0 0.0\n0.0\n\
         SURFACE\nWing\n6 1.0 12 1.0\nYDUPLICATE\n0.0\nANGLE\n2.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n0.1 4 0 0.8 0\n\
         SURFACE\nTail\n4 1.0 6 1.0\nYDUPLICATE\n0.0\n\
         SECTION\n3.5 0 0.2 0.6 0\nCONTROL\nelevator 1.0 0.0 0 0 0 1\n\
         SECTION\n3.6 1.2 0.2 0.5 0\nCONTROL\nelevator 1.0 0.0 0 0 0 1\n",
    )
    .unwrap();
    let mesh = Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
    (avl, mesh)
}

fn constraints() -> (Vec<usize>, Vec<f64>) {
    let icon = vec![
        Constraint::Cl.index(),
        Constraint::Beta.index(),
        Constraint::RollRate.index(),
        Constraint::PitchRate.index(),
        Constraint::YawRate.index(),
        Constraint::PitchMoment.index(),
    ];
    let mut conval = vec![0.0; 11];
    conval[Constraint::Cl.index() - 1] = 0.5;
    conval[Constraint::PitchMoment.index() - 1] = 0.0;
    (icon, conval)
}

fn start() -> OperatingPoint {
    OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0],
        mach: 0.0,
        xyz_ref: XREF,
        cdref: 0.0,
    }
}

#[test]
fn trims_with_the_section_moment() {
    let (avl, mesh) = plane();
    assert_eq!(mesh.n_controls, 1);
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let (icon, conval) = constraints();
    let axes = AxisOptions::default();
    let opts = TrimOptions::default();
    let drag = |_: usize, cl: f64| Some((0.008 + 0.01 * cl * cl, 0.02 * cl));
    let moment = |_: usize, _: f64| Some((-0.06, 0.0));
    let plain = exec_with_options(
        &p,
        &avl,
        &mesh,
        &icon,
        &conval,
        &start(),
        &[],
        TRIM_ITERATIONS,
        axes,
        opts,
    )
    .unwrap();
    let got = exec_with_polars(
        &p,
        &avl,
        &mesh,
        &icon,
        &conval,
        &start(),
        &[],
        TRIM_ITERATIONS,
        axes,
        opts,
        &drag,
        &moment,
    )
    .unwrap();
    let refs = references(&avl.header);
    let res = constraint_residuals(
        &icon,
        &conval,
        &got.point,
        &got.solution.totals.loads,
        &refs,
        axes,
    )
    .unwrap();
    for (k, r) in res.iter().enumerate() {
        assert!(r.abs() < 1e-10, "residual {k}: {r:e}");
    }
    assert!(
        got.steps.len() <= plain.steps.len(),
        "{} iterations with polars, {} without",
        got.steps.len(),
        plain.steps.len()
    );
    // A nose-down section cm needs more up elevator (negative deflection
    // with this hinge sense) than the plain trim.
    let (de, de0) = (got.point.delcon[0], plain.point.delcon[0]);
    assert!((de - de0).abs() > 0.1, "elevator {de} vs {de0} deg");
    assert!(got.solution.totals.cdv > 0.008);
    eprintln!(
        "iterations {} vs {}; elevator {de} vs {de0} deg; alpha {} vs {} rad",
        got.steps.len(),
        plain.steps.len(),
        got.point.alpha,
        plain.point.alpha
    );
}

#[test]
fn none_polars_trim_as_without() {
    let (avl, mesh) = plane();
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let (icon, conval) = constraints();
    let axes = AxisOptions::default();
    let none = |_: usize, _: f64| None;
    for opts in [
        TrimOptions::default(),
        TrimOptions {
            fast_solve: true,
            exact_jacobian: true,
        },
    ] {
        let want = exec_with_options(
            &p,
            &avl,
            &mesh,
            &icon,
            &conval,
            &start(),
            &[],
            TRIM_ITERATIONS,
            axes,
            opts,
        )
        .unwrap();
        let got = exec_with_polars(
            &p,
            &avl,
            &mesh,
            &icon,
            &conval,
            &start(),
            &[],
            TRIM_ITERATIONS,
            axes,
            opts,
            &none,
            &none,
        )
        .unwrap();
        assert_eq!(got, want, "{opts:?}");
    }
}
