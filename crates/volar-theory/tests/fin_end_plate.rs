//! T434: a horizontal tail as an end plate on a fin. Side-force slope
//! `CY_β` of a rectangular fin (height 1, chord 1) with a tail of the same
//! chord and semispan `s` at its tip (T-tail), at mid height, or at its
//! root, against the image limit (an infinite plate at the tip: the fin
//! and its mirror image) and the end-plate factor of Hoerner
//! ([`end_plate_factor`] with Helmbold's lift slope).
//!
//! AVL's documentation asks for a T-tail's surfaces to share one
//! `COMPONENT`: otherwise each surface's vortices act on the other's
//! control points through a finite core (a multiple of the strip width),
//! which softens the junction.
//!
//! Findings (8 chordwise vortices, 16 cosine strips over the fin height;
//! 32 strips move every ratio by under 0.3%):
//! - Free fin (no image plane), one component: a tail at mid height
//!   changes nothing (bit for bit: the fin's flow is mirror symmetric
//!   about that plane, so the tail carries no load), a root tail acts as
//!   the T-tail does (to 3e-12) with the centre of pressure mirrored. The
//!   T-tail raises `CY_β` by 33%, 49%, 60%, 63% for s = 0.25, 0.5, 1, 2
//!   fin heights, below the image limit (+69.5%; Helmbold gives +75.5%).
//!   The centre of pressure moves from mid height to 0.556-0.571 of the
//!   height, toward the tail.
//! - Fin on an image plane at its root (a fuselage-like reflection, a
//!   wing of span 2 with end plates of height 2s at both tips): the
//!   T-tail's gain is 11% to 26% larger than Hoerner's end-plate factor
//!   predicts for plate heights of 5% to 50% of the span (the factor is a
//!   small-plate fit). A mid-height tail adds 0.1% to 6%.
//! - Separate components (AVL's default when COMPONENT is not given)
//!   weaken the T-tail's gain to +11% at 16 strips and +20% at 32
//!   strips, against +60% with one component: the core shrinks with the
//!   strips, so the result depends on the mesh, as AVL's documentation
//!   warns.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_testdata::exact_match_tol;
use volar_theory::analytic::{end_plate_factor, helmbold_lift_slope};

const ONE: &str = "COMPONENT\n1\n";

/// Fin of height 1 and chord 1 in the plane y = 0, root at z = 0; with
/// `s > 0` a tail of semispan `s` and the same chord at height `zt`.
/// `image` puts an image plane at the fin root (IZsym 1, Zsym 0).
fn file(s: f64, zt: f64, ns: u32, comp: &str, image: bool) -> String {
    let iz = if image { 1 } else { 0 };
    let mut t = format!(
        "T\n0.0\n0 {iz} 0.0\n1.0 1.0 1.0\n0.0 0.0 0.0\nSURFACE\nFin\n8 1.0 {ns} 1.0\n{comp}\
         SECTION\n0.0 0.0 0.0 1.0 0.0\nSECTION\n0.0 0.0 1.0 1.0 0.0\n"
    );
    if s > 0.0 {
        let n = (f64::from(ns) * s).ceil().max(4.0);
        t += &format!(
            "SURFACE\nTail\n8 1.0 {n} 1.0\n{comp}YDUPLICATE\n0.0\n\
             SECTION\n0.0 0.0 {zt} 1.0 0.0\nSECTION\n0.0 {s} {zt} 1.0 0.0\n"
        );
    }
    t
}

/// The fin's own `(CY_β, z_cp)`: side-force slope per radian, and the
/// height of its centre of pressure (from its rolling moment about the
/// origin), by central differences at β = ±0.01.
fn fin(text: &str) -> (f64, f64) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let at = |beta: f64| {
        let op = OperatingPoint {
            alpha: 0.0,
            beta,
            wrot: Vec3::ZERO,
            delcon: vec![],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        let s = solve(&f, &mesh, &op, &[]).unwrap();
        (s.surfaces[0].cy, s.surfaces[0].cm.x)
    };
    let ((yp, lp), (ym, lm)) = (at(0.01), at(-0.01));
    let cy = (yp - ym) / 0.02;
    (cy, -(lp - lm) / 0.02 / cy)
}

#[test]
fn tail_as_end_plate_on_a_free_fin() {
    let (alone, z_alone) = fin(&file(0.0, 0.0, 16, ONE, false));
    assert!(
        alone < 0.0 && (z_alone - 0.5).abs() < 1e-11,
        "{alone} {z_alone}"
    );
    // Mid-height tail: the plane of the fin's mirror symmetry.
    // Bit for bit with glibc's math; off glibc, 1e-12 of the value
    // (Kaishi's 2026-12-07 rule for exact-match tests).
    let (mid, _) = fin(&file(0.5, 0.5, 16, ONE, false));
    match exact_match_tol() {
        None => assert_eq!(mid, alone),
        Some(tol) => assert!((mid - alone).abs() <= tol * alone.abs(), "{mid} {alone}"),
    }
    // Root tail = T-tail, centre of pressure mirrored.
    let (top, z_top) = fin(&file(0.5, 1.0, 16, ONE, false));
    let (root, z_root) = fin(&file(0.5, 0.0, 16, ONE, false));
    assert!((top / root - 1.0).abs() < 1e-11, "{top} {root}");
    assert!((z_top + z_root - 1.0).abs() < 1e-11, "{z_top} {z_root}");
    // Image limit: an infinite plate at the tip.
    let mirrored = file(0.0, 0.0, 16, ONE, false).replacen("0 0 0.0", "0 1 1.0", 1);
    let limit = fin(&mirrored).0 / alone;
    let helmbold = helmbold_lift_slope(2.0, 1.0) / helmbold_lift_slope(1.0, 1.0);
    assert!(
        limit < helmbold && limit > 0.95 * helmbold,
        "{limit} {helmbold}"
    );
    let mut last = 1.0;
    let mut last_z = 0.5;
    for s in [0.25, 0.5, 1.0, 2.0] {
        let (cy, z) = fin(&file(s, 1.0, 16, ONE, false));
        let ratio = cy / alone;
        assert!(
            ratio > last && ratio < limit,
            "s {s}: {ratio} (limit {limit})"
        );
        assert!(z > last_z && z < 0.6, "s {s}: centre of pressure {z}");
        last = ratio;
        last_z = z;
    }
    assert!(last > 0.95 * limit, "s 2: {last} against {limit}");
}

#[test]
fn t_tail_on_an_image_plane_against_end_plate_theory() {
    let (alone, _) = fin(&file(0.0, 0.0, 16, ONE, true));
    // Fin + image: a wing of span 2, chord 1, plates of height 2s.
    let ar = 2.0;
    for s in [0.05, 0.1, 0.25, 0.5] {
        let gain = fin(&file(s, 1.0, 16, ONE, true)).0 / alone - 1.0;
        let hoerner =
            helmbold_lift_slope(ar * end_plate_factor(s), 1.0) / helmbold_lift_slope(ar, 1.0) - 1.0;
        let r = gain / hoerner;
        assert!((1.0..1.3).contains(&r), "s {s}: {gain} against {hoerner}");
    }
    let mid = fin(&file(0.5, 0.5, 16, ONE, true)).0 / alone - 1.0;
    let top = fin(&file(0.5, 1.0, 16, ONE, true)).0 / alone - 1.0;
    assert!(mid > 0.0 && mid < 0.2 * top, "{mid} {top}");
}

#[test]
fn separate_components_soften_the_junction() {
    let (alone, _) = fin(&file(0.0, 0.0, 16, ONE, false));
    let one = fin(&file(1.0, 1.0, 16, ONE, false)).0 / alone;
    let sep16 = fin(&file(1.0, 1.0, 16, "", false)).0 / alone;
    let alone32 = fin(&file(0.0, 0.0, 32, "", false)).0;
    let sep32 = fin(&file(1.0, 1.0, 32, "", false)).0 / alone32;
    assert!(
        1.0 < sep16 && sep16 < sep32 && sep32 < one,
        "{sep16} {sep32} {one}"
    );
    assert!(sep32 - 1.0 < 0.5 * (one - 1.0), "{sep32} {one}");
}
