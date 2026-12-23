//! T424: the aerodynamic centre (DERMATS's neutral point `Xnp`) of flat
//! rectangular wings, AR 1 to 40, against thin-airfoil theory's quarter
//! chord (the large-AR limit) and its low-AR trend.
//!
//! Findings (8 chordwise vortices, 20 strips per half wing):
//! - At α = 0 `Xnp` does not depend on the moment reference point (to
//!   1e-12 of the chord). At α = 0.05 it moves by a small fraction (of order
//!   α², 8e-4 at AR 2 and 2e-3 at AR 6) of a move of the reference point: DERMATS divides the pitching
//!   moment's alpha derivative by `CL_AL`, while moving the reference point
//!   adds the shift times the derivative of the normal force
//!   `CL cos α + CD sin α` (an AVL convention, kept).
//! - It sits ahead of the quarter chord and moves back towards it as AR
//!   grows: 0.167 c at AR 1, 0.209 at 2, 0.232 at 4, 0.238 at 6, 0.246 at
//!   20, 0.248 at 40. The shift is about 0.07 c / AR (AR times the shift
//!   0.068 to 0.088), the forward move of low-aspect-ratio loading towards
//!   the leading edge (slender-wing theory puts it at the leading edge).
//! - Converged: 16 chordwise vortices or 40 strips move it < 1e-4 c.

use std::path::Path;

use volar_aero::{OperatingPoint, references, solve, stability_rates, stability_summary, vinfab};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const ARS: [f64; 7] = [1.0, 2.0, 4.0, 6.0, 10.0, 20.0, 40.0];

/// Rectangular wing of span 2, leading edge on x = 0, reference point at
/// x = `xref` chords.
fn rect(ar: f64, nc: u32, ns: u32, xref: f64) -> String {
    let c = 2.0 / ar;
    let s = 2.0 * c;
    format!(
        "R\n0.0\n0 0 0.0\n{s} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n{nc} 1.0 {ns} -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 1.0 0.0 {c} 0.0\n",
        xref * c
    )
}

/// `Xnp` in chords from the leading edge.
fn xnp(ar: f64, nc: u32, ns: u32, xref: f64) -> f64 {
    xnp_at(ar, nc, ns, xref, 0.05)
}

/// `Xnp` in chords at angle of attack `alpha`.
fn xnp_at(ar: f64, nc: u32, ns: u32, xref: f64, alpha: f64) -> f64 {
    let f = parse_avl(&rect(ar, nc, ns, xref)).unwrap();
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
    let x = stability_summary(
        &s.totals,
        &vinfab(alpha, 0.0),
        &rates,
        alpha,
        f.header.xyz_ref[0],
        references(&f.header),
    )
    .neutral_point
    .unwrap();
    x / (2.0 / ar)
}

#[test]
fn neutral_point_and_the_reference_point() {
    for ar in [2.0, 6.0] {
        // At alpha 0 (no lift, no drag) the neutral point is a property of
        // the wing alone.
        let a = xnp_at(ar, 8, 20, 0.0, 0.0);
        for xref in [0.25, 0.6, -1.0] {
            let b = xnp_at(ar, 8, 20, xref, 0.0);
            assert!((a - b).abs() < 1e-12, "AR {ar} xref {xref}: {a} vs {b}");
        }
        // At alpha 0.05 it moves with the reference point by a small
        // fraction of the move: DERMATS's CM_AL about a shifted point picks
        // up the shift times d(CL cos a + CD sin a)/da, not times CL_AL.
        let a = xnp_at(ar, 8, 20, 0.0, 0.05);
        for xref in [0.25, 0.6, -1.0] {
            let b = xnp_at(ar, 8, 20, xref, 0.05);
            let frac = (b - a) / xref;
            assert!(
                frac.abs() > 1e-5 && frac.abs() < 2.0 * 0.05 * 0.05,
                "AR {ar} xref {xref}: {frac}"
            );
        }
    }
}

#[test]
fn aerodynamic_centre_approaches_the_quarter_chord() {
    let mut last = 0.0;
    for ar in ARS {
        let x = xnp(ar, 8, 20, 0.0);
        let shift = 0.25 - x;
        assert!(x > last && shift > 0.0, "AR {ar}: {x} after {last}");
        if ar >= 2.0 {
            assert!(
                (0.06..0.1).contains(&(ar * shift)),
                "AR {ar}: AR x shift {}",
                ar * shift
            );
        }
        if ar >= 20.0 {
            assert!(shift < 0.01, "AR {ar}: {shift}");
        }
        last = x;
    }
}

#[test]
fn aerodynamic_centre_is_mesh_converged() {
    for ar in [1.0, 6.0, 40.0] {
        let base = xnp(ar, 8, 20, 0.0);
        for (nc, ns) in [(16, 20), (8, 40)] {
            let x = xnp(ar, nc, ns, 0.0);
            assert!(
                (x - base).abs() < 2e-3,
                "AR {ar} nc {nc} ns {ns}: {x} vs {base}"
            );
        }
    }
}
