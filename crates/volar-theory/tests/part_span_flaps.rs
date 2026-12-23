//! T452: part-span trailing-edge flaps (hinge at 75% chord) on
//! rectangular wings of AR 8 and 20: `CL_δ` of the full-span, inboard
//! (0-50% semispan) and outboard (50-100%) flaps against Prandtl's lifting
//! line with the thin-airfoil flap effectiveness
//! ([`flap_effectiveness`]) as a step twist, and the span factor
//! `Kb = CL_δ(part)/CL_δ(full)`.
//!
//! Findings:
//! - Superposition is exact: inboard plus outboard equals the full flap
//!   to 1e-10 (the solution is linear in the deflections).
//! - The inboard `Kb` is 0.561 (AR 8) and 0.538 (AR 20), 1.1% and 0.8%
//!   above the lifting line's 0.555 and 0.533 (the outboard flap loses
//!   more to the tip). DATCOM's `Kb` chart could not be checked here (no
//!   tabulated values at hand); the lifting-line `Kb` stands in for it.
//! - `CL_δ` against lifting line: 0.932 (AR 8) and 0.949 (AR 20) with 16
//!   chordwise vortices, 0.951 and 0.969 with 32 (theory-slow). The gap is
//!   the lifting line's lift-slope excess (5.5% and 2.0%, as T446) plus
//!   the lattice's short 2D flap effectiveness (T431); the row's 5% holds
//!   at 32 chordwise vortices, not at 16.

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{flap_effectiveness, lifting_line_load};

const XH: f64 = 0.75;

/// Rectangular wing, chord 1, sections at the root, mid-semispan and tip
/// (`ns` cosine strips each interval), the flap on the inboard and/or
/// outboard interval.
fn wing(ar: f64, inner: bool, outer: bool, nc: u32, ns: u32) -> String {
    let control = format!("CONTROL\nflap 1.0 {XH} 0.0 0.0 0.0 1.0\n");
    let section = |y: f64, flap: bool| {
        format!(
            "SECTION\n0.0 {y} 0.0 1.0 0.0 {ns} 1.0\n{}",
            if flap { control.as_str() } else { "" }
        )
    };
    let h = ar / 2.0;
    format!(
        "T\n0.0\n0 0 0.0\n{ar} 1.0 {ar}\n0.25 0.0 0.0\nSURFACE\nWing\n{nc} 1.0\nYDUPLICATE\n0.0\n{}{}{}",
        section(0.0, inner),
        section(h / 2.0, inner || outer),
        section(h, outer)
    )
}

/// `CL_δ` per radian of flap (AVL's sensitivity is per degree).
fn cl_delta(text: &str) -> f64 {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    assert_eq!(mesh.n_controls, 1);
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    s.totals.derivs.d[0].cl * 180.0 / PI
}

/// Lifting-line `CL_δ` of a flap over `lo <= |η| <= hi`.
fn lifting_line(ar: f64, lo: f64, hi: f64) -> f64 {
    let tau = -flap_effectiveness(XH);
    let twist = |eta: f64| {
        if eta.abs() >= lo && eta.abs() <= hi {
            tau
        } else {
            0.0
        }
    };
    lifting_line_load(|_| 1.0, ar, twist, 80).0
}

/// `(full / lifting line, inboard Kb, lifting-line inboard Kb)`.
fn flaps(ar: f64, nc: u32, ns: u32) -> (f64, f64, f64) {
    let full = cl_delta(&wing(ar, true, true, nc, ns));
    let inner = cl_delta(&wing(ar, true, false, nc, ns));
    let outer = cl_delta(&wing(ar, false, true, nc, ns));
    assert!(
        (inner + outer - full).abs() < 1e-10 * full,
        "AR {ar}: superposition"
    );
    let ll_full = lifting_line(ar, 0.0, 1.0);
    let ll_inner = lifting_line(ar, 0.0, 0.5);
    let ll_outer = lifting_line(ar, 0.5, 1.0);
    assert!((ll_inner + ll_outer - ll_full).abs() < 1e-12 * ll_full);
    (full / ll_full, inner / full, ll_inner / ll_full)
}

#[test]
fn part_span_flaps_against_lifting_line() {
    // (AR, full / lifting line, inboard Kb, lifting-line Kb), measured.
    for (ar, want, kb, kb_ll) in [
        (8.0, 0.9318, 0.5613, 0.5551),
        (20.0, 0.9487, 0.5379, 0.5334),
    ] {
        let (r, k, k_ll) = flaps(ar, 16, 8);
        assert!((r - want).abs() < 2e-3, "AR {ar}: {r}");
        assert!(
            (k - kb).abs() < 5e-4 && (k_ll - kb_ll).abs() < 5e-4,
            "AR {ar}: {k} {k_ll}"
        );
        // The inboard flap does a little more than the lifting line says.
        assert!(k > k_ll && k / k_ll - 1.0 < 0.015, "AR {ar}: {k} {k_ll}");
    }
}

/// With 32 chordwise vortices the row's 5% holds.
#[cfg(feature = "theory-slow")]
#[test]
fn part_span_flaps_within_five_percent_at_32_chordwise() {
    for (ar, want) in [(8.0, 0.9509), (20.0, 0.9685)] {
        let (r, _, _) = flaps(ar, 32, 12);
        assert!((r - want).abs() < 2e-3 && r > 0.95, "AR {ar}: {r}");
    }
}
