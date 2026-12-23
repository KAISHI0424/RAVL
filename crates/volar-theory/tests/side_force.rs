//! T423: side force due to sideslip `CYb` (ST, DERMATS) of the T419 wing
//! (flat, rectangular, AR 6) with a flat vertical fin, against the fin
//! estimate `CYb = −a_v S_v / S` (Etkin and Reid, chapter 5) with `a_v` from
//! Helmbold at the fin's aspect ratio, and the fin's centre of pressure
//! from `−Cnb b / CYb`.
//!
//! Findings (6 chordwise vortices, 16 wing and 10 fin strips, α = 0.05):
//! - The flat wing alone has `CYb` exactly 0.
//! - The fin's `CYb` is 5.4% above the estimate at fin AR 1, 2.9% at 1.5
//!   and 1.0% at 2 (the wing's sidewash adds to it, as for `Cnb` in T419),
//!   whatever the tail arm.
//! - The fin's centre of pressure sits 6% of its chord ahead of its quarter
//!   chord at AR 1, 2.3% at 1.5 and within 0.6% at 2. A low-aspect-ratio
//!   surface carries its load further forward, so the row's 3% holds only
//!   from AR 1.5.

use std::path::Path;

use volar_aero::{
    OperatingPoint, force_derivatives, moment_derivatives, references, solve, stability_rates,
    vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::helmbold_lift_slope;

const ALPHA: f64 = 0.05;
const CHORD: f64 = 1.0 / 3.0;
const SREF: f64 = 2.0 / 3.0;
const BREF: f64 = 2.0;
const XREF: f64 = CHORD / 4.0;
const FIN_CHORD: f64 = 0.2;
const ARMS: [f64; 2] = [2.0 * CHORD, 4.0 * CHORD];

/// As in T419: wing plus optional fin `(aspect ratio, chord, arm)`.
fn config(fin: Option<(f64, f64, f64)>) -> String {
    let mut t = format!(
        "W\n0.0\n0 0 0.0\n{SREF} {CHORD} {BREF}\n{XREF} 0.0 0.0\nSURFACE\nWing\n6 1.0 16 -2.0\n\
         YDUPLICATE\n0.0\nSECTION\n0.0 0.0 0.0 {CHORD} 0.0\nSECTION\n0.0 1.0 0.0 {CHORD} 0.0\n"
    );
    if let Some((ar_v, c_v, l_v)) = fin {
        let x = XREF + l_v - c_v / 4.0;
        let h = ar_v * c_v;
        t += &format!(
            "SURFACE\nFin\n6 1.0 10 -2.0\nSECTION\n{x} 0.0 0.0 {c_v} 0.0\nSECTION\n{x} 0.0 {h} {c_v} 0.0\n"
        );
    }
    t
}

/// `(CYb, Cnb)`.
fn derivs(text: &str) -> (f64, f64) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: ALPHA,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, ALPHA, -1.0);
    let refs = references(&f.header);
    let fd = force_derivatives(&s.totals, &vinfab(ALPHA, 0.0), &rates, refs);
    let md = moment_derivatives(&s.totals, &vinfab(ALPHA, 0.0), &rates, ALPHA, -1.0, refs);
    (fd.cy.beta, md.cn.beta)
}

#[test]
fn wing_alone_has_no_side_force() {
    let (cyb, _) = derivs(&config(None));
    assert_eq!(cyb, 0.0);
}

#[test]
fn fin_side_force_and_centre_of_pressure() {
    let mut last_excess = f64::INFINITY;
    let mut last_cp = f64::INFINITY;
    for ar_v in [1.0, 1.5, 2.0] {
        let est = -helmbold_lift_slope(ar_v, 1.0) * ar_v * FIN_CHORD * FIN_CHORD / SREF;
        let mut ratios = vec![];
        for l_v in ARMS {
            let (cyb, cnb) = derivs(&config(Some((ar_v, FIN_CHORD, l_v))));
            let ratio = cyb / est;
            assert!((1.0..1.06).contains(&ratio), "ARv {ar_v} lv {l_v}: {ratio}");
            ratios.push(ratio);
            // Centre of pressure ahead of the quarter chord, by a fraction of
            // the fin chord that shrinks with the fin's aspect ratio.
            let arm = -cnb * BREF / cyb;
            let cp = (l_v - arm) / FIN_CHORD;
            assert!(cp.abs() < 0.07, "ARv {ar_v} lv {l_v}: {cp}");
            if ar_v >= 1.5 {
                assert!(cp.abs() < 0.03, "row's 3%: ARv {ar_v} lv {l_v}: {cp}");
            }
            if l_v == ARMS[0] {
                assert!(cp < last_cp, "ARv {ar_v}: {cp} after {last_cp}");
                last_cp = cp;
            }
        }
        // The same at either tail arm.
        assert!((ratios[1] / ratios[0] - 1.0).abs() < 3e-3, "{ratios:?}");
        let excess = ratios[0] - 1.0;
        assert!(
            excess < last_excess,
            "ARv {ar_v}: {excess} after {last_excess}"
        );
        last_excess = excess;
    }
}
