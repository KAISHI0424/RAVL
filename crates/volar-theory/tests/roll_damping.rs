//! T415: roll damping `Clp` (ST, DERMATS) of untwisted flat wings against
//! Prandtl's lifting-line theory ([`elliptic_roll_damping`],
//! [`lifting_line_roll_damping`]), for aspect ratios 4 to 20.
//!
//! Lifting-line theory overestimates the damping of a vortex lattice (a
//! lifting surface) by a gap that falls roughly as 1/AR, as for the lift
//! slope but larger, since the rolling load is antisymmetric and each half
//! wing acts like a wing of half the aspect ratio. Measured (8 chordwise
//! vortices): elliptic wing 18.6% low at AR 4, 9.4% at AR 8, 2.8% at AR 20;
//! rectangular wing 21.2%, 12.6% and 5.5%; the test's 4 chordwise vortices
//! move these by under 0.5%. The test checks the gaps fall with AR, that AR times the
//! gap stays between 0.5 and 1.2 (the 1/AR law), the AR 20 values, and
//! that the lattice is converged (halving the strips moves `Clp` < 0.5%).

use std::path::Path;

use volar_aero::{OperatingPoint, moment_derivatives, references, solve, stability_rates, vinfab};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_theory::analytic::{elliptic_roll_damping, lifting_line_roll_damping};
use volar_theory::wings::EllipticWing;

const ARS: [f64; 5] = [4.0, 6.0, 8.0, 12.0, 20.0];

/// Full elliptic wing (no y symmetry: roll is antisymmetric).
fn elliptic(ar: f64, intervals: usize) -> AvlFile {
    let w = EllipticWing {
        aspect_ratio: ar,
        intervals,
        n_span: 2,
        n_chord: 4,
        ..Default::default()
    };
    let mut f = parse_avl(&w.avl_text().unwrap()).unwrap();
    f.header.iysym = 0;
    f.surfaces[0].y_duplicate = Some(0.0);
    f
}

/// Full rectangular wing of span 2, `n_span` minus-sine strips per side.
fn rectangle(ar: f64, n_span: u32) -> AvlFile {
    let c = 2.0 / ar;
    parse_avl(&format!(
        "Rectangle\n0.0\n0 0 0.0\n{} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n4 1.0 {n_span} -2.0\n\
         YDUPLICATE\n0.0\nSECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 1.0 0.0 {c} 0.0\n",
        2.0 * c
    ))
    .unwrap()
}

fn clp(f: &AvlFile) -> f64 {
    let mesh = Mesh::from_avl(f, Path::new("."), false).unwrap();
    let p = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: Vec::new(),
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(f, &mesh, &p, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, 0.0, -1.0);
    moment_derivatives(
        &s.totals,
        &vinfab(0.0, 0.0),
        &rates,
        0.0,
        -1.0,
        references(&f.header),
    )
    .cl
    .p
}

fn check(
    name: &str,
    lattice: &dyn Fn(f64, bool) -> AvlFile,
    theory: &dyn Fn(f64) -> f64,
    at_20: f64,
) {
    let mut last_gap = f64::INFINITY;
    for ar in ARS {
        let (coarse, fine) = (clp(&lattice(ar, false)), clp(&lattice(ar, true)));
        assert!(
            (fine / coarse - 1.0).abs() < 5e-3,
            "{name} AR {ar}: {coarse} then {fine}"
        );
        let ll = theory(ar);
        assert!(
            fine < 0.0 && ll < 0.0,
            "{name} AR {ar}: damping is negative"
        );
        let gap = 1.0 - fine / ll;
        assert!(gap > 0.0 && gap < last_gap, "{name} AR {ar}: gap {gap}");
        assert!(
            (0.5..1.2).contains(&(gap * ar)),
            "{name} AR {ar}: AR x gap = {}",
            gap * ar
        );
        last_gap = gap;
    }
    assert!(last_gap < at_20, "{name} AR 20: gap {last_gap}");
}

#[test]
fn roll_damping_approaches_lifting_line_theory_as_1_over_ar() {
    check(
        "elliptic",
        &|ar, fine| elliptic(ar, if fine { 48 } else { 24 }),
        &elliptic_roll_damping,
        0.03,
    );
    check(
        "rectangular",
        &|ar, fine| rectangle(ar, if fine { 20 } else { 10 }),
        &|ar| lifting_line_roll_damping(|_| 1.0, ar, 60),
        0.06,
    );
}
