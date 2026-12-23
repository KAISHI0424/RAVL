//! T430: cambered sections (AVL's `NACA` 4-digit keyword) on high-AR flat
//! rectangular wings against thin-airfoil theory ([`thin_airfoil`] with
//! [`naca4_camber_slope`]): zero-lift angle `α_L0 = −CL(0)/CL_α` and the
//! quarter-chord moment `Cm` at α = 0, which tend to the section values as
//! AR grows.
//!
//! Findings (16 chordwise vortices, 20 strips per half wing):
//! - At AR 50 `α_L0` is 0.4% to 0.6% beyond thin-airfoil theory and `Cm`
//!   1% to 1.3% short; at AR 200, 0.1% to 0.2% and 0.2% to 0.6%.
//!   Chordwise converged: 32 vortices move them < 0.3%.
//! - Nearly but not exactly linear in the camber: 4412 over 2412 gives
//!   `α_L0` ratio 2.0004 (the row's 1e-10 does not hold): MAKESURF tilts
//!   each normal by `ATAN(slope)` (`amake.f` lines 1070 and 1115), not by
//!   the slope itself.

use std::path::Path;

use volar_aero::{OperatingPoint, force_derivatives, references, solve, stability_rates, vinfab};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{naca4_camber_slope, thin_airfoil};

const SECTIONS: [&str; 5] = ["2412", "4412", "6412", "2312", "4612"];

/// Rectangular wing of span 2, aspect ratio `ar`, NACA `naca` sections,
/// `nc` chordwise vortices, reference point at the quarter chord.
fn wing(ar: f64, naca: &str, nc: u32) -> String {
    let c = 2.0 / ar;
    let s = 4.0 / ar;
    format!(
        "T\n0.0\n0 0 0.0\n{s} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n{nc} 1.0 20 -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nNACA\n{naca}\nSECTION\n0.0 1.0 0.0 {c} 0.0\nNACA\n{naca}\n",
        c / 4.0
    )
}

/// `(α_L0, Cm at α = 0)` of the lattice.
fn lattice(ar: f64, naca: &str, nc: u32) -> (f64, f64) {
    let f = parse_avl(&wing(ar, naca, nc)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, 0.0, -1.0);
    let fd = force_derivatives(&s.totals, &vinfab(0.0, 0.0), &rates, references(&f.header));
    (-s.totals.loads.cl / fd.cl.alpha, s.totals.loads.cm.y)
}

/// Thin-airfoil `(α_L0, cm_c/4)` of a NACA 4-digit section.
fn theory(naca: &str) -> (f64, f64) {
    let m = f64::from(naca.as_bytes()[0] - b'0') / 100.0;
    let p = f64::from(naca.as_bytes()[1] - b'0') / 10.0;
    thin_airfoil(|x| naca4_camber_slope(m, p, x), 20000)
}

#[test]
fn camber_against_thin_airfoil_theory() {
    for naca in SECTIONS {
        let (al0, cm) = theory(naca);
        let (a50, m50) = lattice(50.0, naca, 16);
        let (a200, m200) = lattice(200.0, naca, 16);
        let (ra50, rm50, ra200, rm200) = (a50 / al0, m50 / cm, a200 / al0, m200 / cm);
        assert!((1.0..1.007).contains(&ra50), "{naca}: alpha_L0 {ra50}");
        assert!((0.985..1.0).contains(&rm50), "{naca}: cm {rm50}");
        assert!((1.0..1.003).contains(&ra200), "{naca}: alpha_L0 {ra200}");
        assert!((0.993..1.0).contains(&rm200), "{naca}: cm {rm200}");
        assert!(
            (ra200 - 1.0) < (ra50 - 1.0) && (1.0 - rm200) < (1.0 - rm50),
            "{naca}"
        );
    }
}

#[test]
fn camber_is_chordwise_converged_and_nearly_linear() {
    for naca in ["2412", "2312"] {
        let (a16, m16) = lattice(50.0, naca, 16);
        let (a32, m32) = lattice(50.0, naca, 32);
        assert!(
            (a32 / a16 - 1.0).abs() < 3e-3 && (m32 / m16 - 1.0).abs() < 3e-3,
            "{naca}"
        );
    }
    let (a2, m2) = lattice(50.0, "2412", 16);
    let (a4, m4) = lattice(50.0, "4412", 16);
    let (a6, m6) = lattice(50.0, "6412", 16);
    for (r, want) in [
        (a4 / a2, 2.0),
        (a6 / a2, 3.0),
        (m4 / m2, 2.0),
        (m6 / m2, 3.0),
    ] {
        assert!((r / want - 1.0).abs() < 1e-3, "{r} vs {want}");
    }
}
