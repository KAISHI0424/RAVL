//! T1077: section pitching moments from the polars. Zero cm leaves the
//! solution bit for bit; a constant cm on a flat rectangular wing at
//! alpha 0 adds Cm equal to the strips' area-and-chord-weighted cm (by
//! hand, 1e-12; both halves of a YDUPLICATE wing count with the same
//! sign); with a cm that depends on cl, the totals' alpha derivative of
//! Cm equals central differences of the solve (1e-6).

use volar_aero::exec::{OperatingPoint, Prepared};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_testdata::runs_dir;

const XREF: [f64; 3] = [0.25, 0.0, 0.0];

fn wing() -> (AvlFile, Mesh) {
    let avl = parse_avl(
        "Wing\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
         SURFACE\nWing\n6 1.0 12 1.0\nYDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n0 4 0 1 0\n",
    )
    .unwrap();
    let mesh = Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
    (avl, mesh)
}

fn at(alpha: f64) -> OperatingPoint {
    OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: Vec::new(),
        mach: 0.0,
        xyz_ref: XREF,
        cdref: 0.0,
    }
}

#[test]
fn zero_cm_is_bit_for_bit() {
    let (avl, mesh) = wing();
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let none = |_: usize, _: f64| None;
    let zero = |_: usize, _: f64| Some((0.0, 0.0));
    for alpha in [0.0, 0.07] {
        let want = p.solve(&avl, &mesh, &at(alpha), &[]).unwrap();
        let got = p
            .solve_with_polar_moments(&avl, &mesh, &at(alpha), &[], &none, &zero)
            .unwrap();
        assert_eq!(got, want);
    }
}

#[test]
fn constant_cm_adds_the_weighted_cm() {
    let (avl, mesh) = wing();
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let c0 = -0.05;
    let none = |_: usize, _: f64| None;
    let constant = |_: usize, _: f64| Some((c0, 0.0));
    let base = p.solve(&avl, &mesh, &at(0.0), &[]).unwrap();
    let got = p
        .solve_with_polar_moments(&avl, &mesh, &at(0.0), &[], &none, &constant)
        .unwrap();
    // Cm by hand: sum of c^2 w over both halves, over Sref Cref (8 x 1).
    let sum: f64 = mesh
        .strips
        .iter()
        .map(|s| s.chord * s.chord * s.width)
        .sum();
    let want = c0 * sum / 8.0;
    assert!(
        (want - c0).abs() <= 1e-12,
        "the wing's c^2 w adds to 8: {want}"
    );
    let added = got.totals.loads.cm.y - base.totals.loads.cm.y;
    assert!((added - want).abs() <= 1e-12, "{added} vs {want}");
    // No force, roll or yaw from a pitching couple.
    assert_eq!(got.totals.loads.cf, base.totals.loads.cf);
    assert!((got.totals.loads.cm.x - base.totals.loads.cm.x).abs() <= 1e-15);
    assert!((got.totals.loads.cm.z - base.totals.loads.cm.z).abs() <= 1e-15);
}

#[test]
fn alpha_derivative_equals_central_differences() {
    let (avl, mesh) = wing();
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let none = |_: usize, _: f64| None;
    // cm = -0.02 - 0.03 cl: the slope enters through dcl/dalpha.
    let linear = |_: usize, cl: f64| Some((-0.02 - 0.03 * cl, -0.03));
    let cm = |a: f64| {
        p.solve_with_polar_moments(&avl, &mesh, &at(a), &[], &none, &linear)
            .unwrap()
    };
    for alpha in [0.0, 0.05, 0.12] {
        let s = cm(alpha);
        // dCm/dalpha from the unit sensitivities (VINF and WROT).
        let dv = [-alpha.sin(), 0.0, alpha.cos()];
        let got: f64 = (0..3).map(|n| s.totals.derivs.u[n].cm.y * dv[n]).sum();
        let h = 1e-5;
        let fd = (cm(alpha + h).totals.loads.cm.y - cm(alpha - h).totals.loads.cm.y) / (2.0 * h);
        assert!(
            (got - fd).abs() <= 1e-6 * fd.abs(),
            "alpha {alpha}: {got} vs {fd}"
        );
        // And it differs from the solve without section moments.
        let bare = p.solve(&avl, &mesh, &at(alpha), &[]).unwrap();
        let bare_d: f64 = (0..3).map(|n| bare.totals.derivs.u[n].cm.y * dv[n]).sum();
        assert!((got - bare_d).abs() > 1e-4, "alpha {alpha}");
    }
}
