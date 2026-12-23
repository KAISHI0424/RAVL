//! T433: downwash at a horizontal tail behind a rectangular wing (AR 6,
//! span 2) against Prandtl's lifting line ([`lifting_line_downwash`]:
//! the wing's lifting-line load cut into horseshoe vortices, trailing legs
//! straight aft in the wing plane as AVL's wake), and the classical
//! neutral-point sum of wing and tail.
//!
//! The lattice's `dε/dα` is `1 − a_t,wing/a_t,alone`, the tail's lift
//! slope with the wing ahead over its lift slope alone. The lifting-line
//! estimate weights the downwash across the tail span by the tail's own
//! lifting-line response ([`lifting_line_load`] with `twist = ε(η)`).
//!
//! Findings (tail AR 5.3, chord 0.45 of the wing's, 0.3 and 0.6 wing
//! chords above the wake plane, 3 to 12 wing chords behind the wing):
//! - The lattice is within 2% of the lifting-line estimate everywhere
//!   (ratio 0.981 to 1.008), once the wing has enough strips: with 16
//!   cosine strips per half wing a tail 0.3 chords above the wake sees
//!   the discrete trailing legs and `dε/dα` is 11% high (0.435 against
//!   0.392 converged at 64 strips).
//! - `dε/dα` falls with distance towards its far-wake value. The
//!   textbook `2 CL_α/(π AR)` (0.481 here) is the far value on the centre
//!   line of an ELLIPTIC wing; the rectangular wing's lifting line gives
//!   0.350 there (tip-heavy trailing vorticity), and the tail sees 0.31 to
//!   0.35. The elliptic far value is checked to 1e-5.
//! - The neutral point from the parts, `(a_w x_w + a_t (1 − ε_α) x_t) /
//!   (a_w + a_t (1 − ε_α))` with each surface's lift slope and
//!   aerodynamic centre alone, is within 0.0015 wing chords of the
//!   lattice's. The rest is the tail's upwash on the wing (+0.7% wing lift
//!   slope at 3 chords).

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{lifting_line_downwash, lifting_line_lift_slope, lifting_line_load};

const AR: f64 = 6.0;
/// Wing chord (span 2).
const C: f64 = 2.0 / AR;
const TAIL_CHORD: f64 = 0.15;
const TAIL_SEMISPAN: f64 = 0.4;
/// Lifting-line terms and horseshoes (odd: no trailing leg on the centre
/// line).
const TERMS: usize = 100;
const SHOES: usize = 401;

/// Wing (leading edge on x = 0) and/or tail (leading edge at `xt`,
/// height `h`), reference point at the wing's leading edge.
fn file(xt: f64, h: f64, wing: bool, tail: bool) -> String {
    let mut s = format!("T\n0.0\n0 0 0.0\n{} {C} 2.0\n0.0 0.0 0.0\n", 2.0 * C);
    if wing {
        s += &format!(
            "SURFACE\nWing\n4 1.0 64 1.0\nYDUPLICATE\n0.0\n\
             SECTION\n0.0 0.0 0.0 {C} 0.0\nSECTION\n0.0 1.0 0.0 {C} 0.0\n"
        );
    }
    if tail {
        s += &format!(
            "SURFACE\nTail\n6 1.0 10 1.0\nYDUPLICATE\n0.0\n\
             SECTION\n{xt} 0.0 {h} {TAIL_CHORD} 0.0\nSECTION\n{xt} {TAIL_SEMISPAN} {h} {TAIL_CHORD} 0.0\n"
        );
    }
    s
}

/// Each surface's `(dCL/dα, dCm/dα)` (with its y duplicate, per radian,
/// moment about the wing's leading edge over the wing chord), and the
/// totals, by central differences at α = ±0.01.
fn slopes(text: &str) -> (Vec<(f64, f64)>, (f64, f64)) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let at = |alpha: f64| {
        let op = OperatingPoint {
            alpha,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        solve(&f, &mesh, &op, &[]).unwrap()
    };
    let st = 0.01;
    let (p, m) = (at(st), at(-st));
    let d = |a: f64, b: f64| (a - b) / (2.0 * st);
    let parts = p
        .surfaces
        .chunks(2)
        .zip(m.surfaces.chunks(2))
        .map(|(sp, sm)| {
            (
                d(sp[0].cl + sp[1].cl, sm[0].cl + sm[1].cl),
                d(sp[0].cm.y + sp[1].cm.y, sm[0].cm.y + sm[1].cm.y),
            )
        })
        .collect();
    let (tp, tm) = (&p.totals.loads, &m.totals.loads);
    (parts, (d(tp.cl, tm.cl), d(tp.cm.y, tm.cm.y)))
}

/// Lifting-line `dε/dα` seen by the tail: the downwash at the tail's
/// quarter chord, weighted across its span by its lifting-line response.
fn lifting_line_estimate(xt: f64, h: f64) -> f64 {
    let tail_ar = 2.0 * TAIL_SEMISPAN / TAIL_CHORD;
    // Lifting-line units: span 1, origin at the wing's root quarter chord.
    let eps = |eta: f64| {
        let p = [
            (xt + TAIL_CHORD / 4.0 - C / 4.0) / 2.0,
            eta * TAIL_SEMISPAN / 2.0,
            h / 2.0,
        ];
        lifting_line_downwash(|_| 1.0, AR, p, TERMS, SHOES)
    };
    let (with, _) = lifting_line_load(|_| 1.0, tail_ar, eps, 40);
    let (alone, _) = lifting_line_load(|_| 1.0, tail_ar, |_| 1.0, 40);
    with / alone
}

#[test]
fn tail_downwash_against_lifting_line() {
    let (wing, _) = slopes(&file(0.0, 0.0, true, false));
    let (aw, xw) = (wing[0].0, -wing[0].1 / wing[0].0);
    let mut last = f64::INFINITY;
    // Near the wake plane only at the closest station (debug-build time).
    for (xt, h) in [(1.0, 0.1), (1.0, 0.2), (2.0, 0.2), (4.0, 0.2)] {
        let (tail, _) = slopes(&file(xt, h, false, true));
        let (both, total) = slopes(&file(xt, h, true, true));
        let de = 1.0 - both[1].0 / tail[0].0;
        let ll = lifting_line_estimate(xt, h);
        assert!(
            (de / ll - 1.0).abs() < 0.02,
            "xt {xt} h {h}: {de} against {ll}"
        );
        if h > 0.15 {
            assert!(de < last, "xt {xt}: downwash falls with distance");
            last = de;
        }
        // Neutral point from the parts.
        let (at, xtail) = (tail[0].0 * (1.0 - de), -tail[0].1 / tail[0].0);
        let parts = (aw * xw + at * xtail) / (aw + at);
        let lattice = -total.1 / total.0;
        assert!(
            (lattice - parts).abs() < 2e-3,
            "xt {xt} h {h}: Xnp/c {lattice} against {parts}"
        );
        // The tail's upwash raises the wing's lift slope a little.
        let up = both[0].0 / aw - 1.0;
        assert!(up > 0.0 && up < 0.01, "xt {xt} h {h}: {up}");
    }
}

#[test]
fn far_wake_downwash() {
    // Elliptic wing: 2 CL_α/(π AR) far behind, on the centre line.
    let ell = |e: f64| (1.0 - e * e).max(0.0).sqrt();
    let far = lifting_line_downwash(ell, AR, [1e3, 0.0, 0.0], 50, 2001);
    let textbook = 2.0 * lifting_line_lift_slope(ell, AR, 50) / (PI * AR);
    assert!((far / textbook - 1.0).abs() < 1e-5, "{far} {textbook}");
    // Rectangular wing: well below the elliptic formula with its own CL_α.
    let rect = lifting_line_downwash(|_| 1.0, AR, [1e3, 0.0, 0.0], TERMS, 2001);
    let formula = 2.0 * lifting_line_lift_slope(|_| 1.0, AR, TERMS) / (PI * AR);
    assert!((0.70..0.75).contains(&(rect / formula)), "{rect} {formula}");
}
