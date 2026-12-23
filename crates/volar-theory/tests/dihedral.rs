//! T418: the dihedral effect `Clb` (ST, DERMATS) of an untwisted flat
//! rectangular wing against Prandtl's lifting-line theory
//! ([`lifting_line_rolling_moment`]): sideslip β on dihedral Γ changes each
//! half wing's angle of attack by `±β Γ` (Etkin and Reid, chapter 5), so
//! `Clb = Γ · Cl(sign-step twist)`.
//!
//! Findings (4 chordwise vortices, 20 strips per half wing, α = 0.05):
//! - `Clb` is not exactly linear in Γ: AVL builds the dihedral into the
//!   geometry (the half span shrinks as cos Γ and the normals tilt), so
//!   `Clb/Γ` drifts by 0.45% from Γ = 0.25° to 8° and settles as Γ → 0
//!   (each halving of Γ shrinks the change of `Clb/Γ` by 2.7 to 3.7 times).
//! - Lifting-line theory overestimates `|Clb|` by a gap that falls roughly
//!   as 1/AR, as for roll damping (T415): 19.4% at AR 4, 10.7% at AR 8,
//!   7.1% at AR 12, 4.0% at AR 20 (AR times the gap 0.78 to 0.86).
//! - The strip-theory estimate `-CL_α Γ / 4` with the wing's own 3-D lift
//!   slope is a cruder bound: the lattice gives 0.63, 0.75 and 0.81 of it at
//!   AR 4, 8 and 12 (not tested; the row's 15% asked of it holds only
//!   against lifting-line theory).

use std::path::Path;

use volar_aero::{OperatingPoint, moment_derivatives, references, solve, stability_rates, vinfab};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::lifting_line_rolling_moment;

const ALPHA: f64 = 0.05;

/// Full rectangular wing of span 2 (y symmetry off: sideslip is
/// antisymmetric), chord 2/AR, dihedral `gamma` degrees, `strips` cosine
/// strips per half wing and 4 chordwise vortices.
fn rect(ar: f64, gamma: f64, strips: u32) -> String {
    let c = 2.0 / ar;
    let s = 2.0 * c;
    let (y, z) = (gamma.to_radians().cos(), gamma.to_radians().sin());
    format!(
        "Rect\n0.0\n0 0 0.0\n{s} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n4 1.0 {strips} -2.0\n\
         YDUPLICATE\n0.0\nSECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 {y} {z} {c} 0.0\n"
    )
}

/// `Clb` per radian of sideslip at α = 0.05.
fn clb(ar: f64, gamma: f64, strips: u32) -> f64 {
    let f = parse_avl(&rect(ar, gamma, strips)).unwrap();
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
    let md = moment_derivatives(
        &s.totals,
        &vinfab(ALPHA, 0.0),
        &rates,
        ALPHA,
        -1.0,
        references(&f.header),
    );
    md.cl.beta
}

/// Lifting-line `Clb` per radian of dihedral (negative: stable).
fn lifting_line(ar: f64) -> f64 {
    lifting_line_rolling_moment(|_| 1.0, ar, |e| if e > 0.0 { 1.0 } else { -1.0 }, 200)
}

#[test]
fn clb_per_dihedral_settles_as_gamma_goes_to_zero() {
    let gammas = [0.25, 0.5, 1.0, 2.0, 4.0, 8.0];
    let per: Vec<f64> = gammas
        .iter()
        .map(|&g| clb(8.0, g, 20) / g.to_radians())
        .collect();
    for p in &per {
        assert!(*p < 0.0, "dihedral must give a stable (negative) Clb: {p}");
        assert!((p / per[0] - 1.0).abs() < 6e-3, "Clb/Gamma drifts: {per:?}");
    }
    let steps: Vec<f64> = per.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    for w in steps.windows(2) {
        let shrink = w[1] / w[0];
        assert!(shrink > 2.5 && shrink < 4.2, "{steps:?}");
    }
}

#[test]
fn clb_against_lifting_line() {
    let gamma: f64 = 2.0;
    let mut last_gap = f64::INFINITY;
    for ar in [4.0, 8.0, 12.0, 20.0] {
        let ll = lifting_line(ar) * gamma.to_radians();
        let vlm = clb(ar, gamma, 20);
        let gap = 1.0 - vlm / ll;
        assert!(
            gap > 0.0 && gap < last_gap,
            "AR {ar}: gap {gap} (last {last_gap})"
        );
        assert!(
            (0.6..1.0).contains(&(ar * gap)),
            "AR {ar}: AR x gap {}",
            ar * gap
        );
        if ar == 8.0 {
            assert!(gap < 0.15, "row's 15% at AR 8: {gap}");
        }
        if ar == 20.0 {
            assert!(gap < 0.05, "AR 20: {gap}");
        }
        last_gap = gap;
    }
}

#[test]
fn clb_is_converged_in_strips() {
    for ar in [4.0, 20.0] {
        let (a, b) = (clb(ar, 2.0, 20), clb(ar, 2.0, 40));
        assert!((a / b - 1.0).abs() < 3e-3, "AR {ar}: {a} vs {b}");
    }
}

#[test]
fn lifting_line_series_is_converged() {
    for ar in [4.0, 20.0] {
        let a = lifting_line(ar);
        let b = lifting_line_rolling_moment(|_| 1.0, ar, |e| if e > 0.0 { 1.0 } else { -1.0 }, 100);
        assert!((a / b - 1.0).abs() < 2e-4, "AR {ar}: {a} vs {b}");
    }
}
