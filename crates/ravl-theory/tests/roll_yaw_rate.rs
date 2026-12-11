//! T422: roll due to yaw rate `Clr` (ST, DERMATS; per `rb/2V`) of flat
//! rectangular wings, AR 4 to 20.
//!
//! A yaw rate `r` slows the right wing and speeds up the left: the local
//! speed is `V (1 − r̂ η)`, `r̂ = rb/2V`, `η = 2y/b`, so to first order each
//! section's lift changes as if its angle of attack changed by `−2 r̂ η α`.
//! - Strip theory (no induced flow) then gives `Clr = CL/3` for a
//!   rectangular wing (the integral of `η²` over the span).
//! - Lifting-line theory with that equivalent twist
//!   ([`lifting_line_rolling_moment`]) includes the induced flow.
//!
//! Findings (4 chordwise vortices, 20 strips per half wing):
//! - `Clr / CL` is constant at small α (to 2e-4 from α 0.02 to 0.05, 1e-3
//!   to 0.1): `Clr` is linear in lift.
//! - The lattice is 5.4% below lifting-line theory at AR 4, 4.0% at AR 6,
//!   3.2% at AR 8, 2.3% at AR 12 and 1.5% at AR 20.
//! - `Clr / CL` climbs towards the strip value 1/3 with AR: 0.224 at AR 4,
//!   0.250 at AR 8 (Etkin and Reid's rule of thumb `CL/4`), 0.283 at AR 20.

use std::path::Path;

use ravl_aero::{OperatingPoint, moment_derivatives, references, solve, stability_rates, vinfab};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::avl::parse_avl;
use ravl_theory::analytic::lifting_line_rolling_moment;

const ARS: [f64; 5] = [4.0, 6.0, 8.0, 12.0, 20.0];

/// Rectangular wing of span 2 and aspect ratio `ar`, reference point at the
/// quarter chord, y-duplicated.
fn rect(ar: f64) -> String {
    let c = 2.0 / ar;
    let s = 2.0 * c;
    format!(
        "R\n0.0\n0 0 0.0\n{s} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n4 1.0 20 -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 1.0 0.0 {c} 0.0\n",
        c / 4.0
    )
}

/// `(Clr, CL)` at angle of attack `alpha`.
fn clr(ar: f64, alpha: f64) -> (f64, f64) {
    let f = parse_avl(&rect(ar)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, alpha, -1.0);
    let md = moment_derivatives(
        &s.totals,
        &vinfab(alpha, 0.0),
        &rates,
        alpha,
        -1.0,
        references(&f.header),
    );
    (md.cl.r, s.totals.loads.cl)
}

#[test]
fn clr_is_linear_in_lift() {
    for ar in [4.0, 20.0] {
        let per: Vec<f64> = [0.02, 0.05, 0.1]
            .iter()
            .map(|&a| {
                let (c, l) = clr(ar, a);
                assert!(c > 0.0, "the slower right wing drops: {c}");
                c / l
            })
            .collect();
        assert!((per[1] / per[0] - 1.0).abs() < 5e-4, "AR {ar}: {per:?}");
        assert!((per[2] / per[0] - 1.0).abs() < 2e-3, "AR {ar}: {per:?}");
    }
}

#[test]
fn clr_against_lifting_line_and_strip_theory() {
    let alpha = 0.05;
    let mut last_gap = f64::INFINITY;
    let mut last_ratio = 0.0;
    for ar in ARS {
        let (c, l) = clr(ar, alpha);
        let ll = lifting_line_rolling_moment(|_| 1.0, ar, |e| -2.0 * e * alpha, 60);
        let gap = 1.0 - c / ll;
        assert!(
            gap > 0.0 && gap < last_gap,
            "AR {ar}: gap {gap} after {last_gap}"
        );
        assert!(gap < 0.06, "AR {ar}: {gap}");
        if ar == 6.0 {
            assert!(gap < 0.2, "row's 20% at AR 6");
        }
        last_gap = gap;
        // Climbs towards strip theory's 1/3.
        let ratio = c / l;
        assert!(
            ratio > last_ratio && ratio < 1.0 / 3.0,
            "AR {ar}: Clr/CL {ratio}"
        );
        last_ratio = ratio;
    }
    assert!(last_gap < 0.02, "AR 20: {last_gap}");
}
