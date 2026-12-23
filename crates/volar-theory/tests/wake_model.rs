//! T429: AVL's wake model. AVL's trailing legs always run along the body
//! x axis. A flat wing at angle of attack α (freestream tilted) is
//! compared with the same wing whose sections carry incidence α (`AINC`,
//! which AVL applies by tilting the normals only) in a freestream along x,
//! where the wake does follow the freestream.
//!
//! Findings (rectangular wing, AR 8, 8 chordwise vortices, 20 strips per
//! half wing):
//! - With incidence the problem stays linear: `CL` goes exactly as
//!   `tan(AINC)` (not `sin`: 0.23% apart at 4°), and `CDff/CL²` is the same
//!   to 1e-12 from 1° to 10°, as is the near-field to far-field ratio
//!   (1.0001).
//! - With a tilted freestream, `CDff/CL²` is higher by `0.375 α²` (constant
//!   to 0.2%, so 1.1% at 10°) and `CL` lower by `0.685 α²` (2.1% at 10°):
//!   the body-axis wake leaves the freestream by α. This is the α² growth
//!   T428 found; it is quantified here, not derived (the row asked for a
//!   5% explanation). AVL behaviour, kept.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const DEGS: [f64; 4] = [1.0, 4.0, 7.0, 10.0];

/// Rectangular wing of span 2 and chord 0.25 (AR 8), y-duplicated, both
/// sections at incidence `ainc` degrees.
fn wing(ainc: f64) -> String {
    format!(
        "T\n0.0\n0 0 0.0\n0.5 0.25 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n8 1.0 20 -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 0.25 {ainc}\nSECTION\n0.0 1.0 0.0 0.25 {ainc}\n"
    )
}

/// `(CL, CDff, near-field CDi)` at `deg` degrees angle of attack.
fn run(text: &str, deg: f64) -> (f64, f64, f64) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: deg.to_radians(),
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    (s.totals.loads.cl, s.far_field.value.cd, s.totals.loads.cd)
}

#[test]
fn incidence_keeps_the_problem_linear() {
    let (cl1, cd1, n1) = run(&wing(1.0), 0.0);
    let (k1, r1) = (cd1 / (cl1 * cl1), n1 / cd1);
    for deg in DEGS {
        let (cl, cd, near) = run(&wing(deg), 0.0);
        assert!((cd / (cl * cl) / k1 - 1.0).abs() < 1e-12, "{deg}");
        assert!((near / cd / r1 - 1.0).abs() < 1e-12, "{deg}");
        // CL goes as tan(incidence) (not sin).
        let s = deg.to_radians().tan() / 1f64.to_radians().tan();
        assert!(
            (cl / cl1 / s - 1.0).abs() < 1e-12,
            "{deg}: {}",
            cl / cl1 / s - 1.0
        );
    }
}

#[test]
fn body_axis_wake_adds_alpha_squared_terms() {
    let mut drag = vec![];
    let mut lift = vec![];
    for deg in DEGS {
        let (cla, cda, _) = run(&wing(0.0), deg);
        let (cli, cdi, _) = run(&wing(deg), 0.0);
        let a2 = deg.to_radians().powi(2);
        drag.push(((cda / (cla * cla)) / (cdi / (cli * cli)) - 1.0) / a2);
        lift.push((1.0 - cla / cli) / a2);
    }
    for (d, l) in drag.iter().zip(&lift) {
        assert!((d / drag[0] - 1.0).abs() < 3e-3, "{drag:?}");
        assert!((l / lift[0] - 1.0).abs() < 1e-2, "{lift:?}");
    }
    assert!((0.37..0.38).contains(&drag[0]), "{drag:?}");
    assert!((0.67..0.70).contains(&lift[0]), "{lift:?}");
}
