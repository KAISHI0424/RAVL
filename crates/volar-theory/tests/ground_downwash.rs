//! T458: ground effect on the tail's downwash and the neutral point.
//! T433's wing (AR 6, span 2) and tail (AR 5.3, 6 wing chords behind,
//! 0.6 c above the wing) at h/b 0.1 to 2 (wing height) above AVL's
//! `IZsym = 1` ground plane. The lattice's `dε/dα` is
//! `1 − a_t,with wing/a_t,alone`, both in ground effect.
//!
//! Image estimate: the wing's ground image (opposite circulation, `2h`
//! below) cancels part of its downwash at the tail, and the ground raises
//! the wing's lift slope by the image lifting line's factor `g`
//! ([`ground_lifting_line`]): `ε_α ≈ g (E(z_t) − E(z_t + 2h))`, with `E`
//! T433's span-weighted lifting-line downwash ([`lifting_line_downwash`]).
//!
//! Findings (free air `dε/dα` 0.328, estimate 0.329):
//! - The ground cuts the downwash: ×0.50, ×0.75, ×0.90, ×0.97, ×0.995
//!   at h/b 0.1, 0.25, 0.5, 1, 2.
//! - The image estimate is within 1.4% from h/b 0.5 up and 6.5% at 0.25
//!   (the row's 15% holds), but 30% low at 0.1: close to the ground the
//!   real wing's load moves and its wake feels the ground along the
//!   chord, which the flat image of the free-air lifting line leaves out.
//! - The neutral point moves aft (more stable): +0.027, +0.034, +0.015,
//!   +0.004, +0.001 wing chords at h/b 0.1 to 2, largest near h/b 0.25
//!   where the downwash cut is large and the tail still sits well above
//!   the ground. Mesh-converged (32 against 64 strips, 0.5%).

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{ground_lifting_line, lifting_line_downwash, lifting_line_load};

const AR: f64 = 6.0;
/// Wing chord (span 2).
const C: f64 = 2.0 / AR;
const TAIL_CHORD: f64 = 0.15;
const TAIL_SEMISPAN: f64 = 0.4;
/// Tail leading edge and height above the wing.
const XT: f64 = 2.0;
const HT: f64 = 0.2;

/// Wing and/or tail, the wing `hb` spans above the ground (`None`: free
/// air); reference point at the wing's leading edge.
fn file(wing: bool, tail: bool, hb: Option<f64>) -> String {
    let (iz, zsym) = hb.map_or((0, 0.0), |g| (1, -2.0 * g));
    let mut s = format!("T\n0.0\n0 {iz} {zsym}\n{} {C} 2.0\n0.0 0.0 0.0\n", 2.0 * C);
    if wing {
        s += &format!(
            "SURFACE\nWing\n4 1.0 32 1.0\nYDUPLICATE\n0.0\n\
             SECTION\n0.0 0.0 0.0 {C} 0.0\nSECTION\n0.0 1.0 0.0 {C} 0.0\n"
        );
    }
    if tail {
        s += &format!(
            "SURFACE\nTail\n6 1.0 10 1.0\nYDUPLICATE\n0.0\n\
             SECTION\n{XT} 0.0 {HT} {TAIL_CHORD} 0.0\nSECTION\n{XT} {TAIL_SEMISPAN} {HT} {TAIL_CHORD} 0.0\n"
        );
    }
    s
}

/// Each surface's `dCL/dα` (with its y duplicate) and the totals'
/// `(dCL/dα, dCm/dα)`, by central differences at α = ±0.01.
fn slopes(text: &str) -> (Vec<f64>, f64, f64) {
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
    let parts = p
        .surfaces
        .chunks(2)
        .zip(m.surfaces.chunks(2))
        .map(|(a, b)| (a[0].cl + a[1].cl - b[0].cl - b[1].cl) / (2.0 * st))
        .collect();
    let (tp, tm) = (&p.totals.loads, &m.totals.loads);
    (
        parts,
        (tp.cl - tm.cl) / (2.0 * st),
        (tp.cm.y - tm.cm.y) / (2.0 * st),
    )
}

/// Lattice `(dε/dα, Xnp/c)`.
fn lattice(hb: Option<f64>) -> (f64, f64) {
    let (tail, _, _) = slopes(&file(false, true, hb));
    let (both, cla, cma) = slopes(&file(true, true, hb));
    (1.0 - both[1] / tail[0], -cma / cla)
}

/// T433's span-weighted lifting-line downwash at height `z` (wing span 2).
fn weighted_downwash(z: f64) -> f64 {
    let tail_ar = 2.0 * TAIL_SEMISPAN / TAIL_CHORD;
    let eps = |eta: f64| {
        let p = [
            (XT + TAIL_CHORD / 4.0 - C / 4.0) / 2.0,
            eta * TAIL_SEMISPAN / 2.0,
            z / 2.0,
        ];
        lifting_line_downwash(|_| 1.0, AR, p, 100, 401)
    };
    let (with, _) = lifting_line_load(|_| 1.0, tail_ar, eps, 40);
    let (alone, _) = lifting_line_load(|_| 1.0, tail_ar, |_| 1.0, 40);
    with / alone
}

#[test]
fn ground_effect_on_downwash_and_neutral_point() {
    let (e0, x0) = lattice(None);
    let free = weighted_downwash(HT);
    assert!(
        (e0 - 0.3275).abs() < 2e-3 && (free / e0 - 1.0).abs() < 0.01,
        "{e0} {free}"
    );
    let g0 = ground_lifting_line(|_| 1.0, AR, 1e4, |_| 1.0, 400).0;
    // (h/b, lattice ratio, lattice/estimate, Xnp shift in chords), measured.
    let rows = [
        (0.1, 0.4998, 1.2971, 0.0273),
        (0.25, 0.7487, 1.0647, 0.0337),
        (0.5, 0.9023, 1.0138, 0.0147),
        (1.0, 0.9743, 1.0024, 0.0035),
        (2.0, 0.9945, 1.0005, 0.0006),
    ];
    let mut last = 0.0;
    for (hb, want_r, want_g, want_x) in rows {
        let (e, x) = lattice(Some(hb));
        let g = ground_lifting_line(|_| 1.0, AR, hb, |_| 1.0, 400).0 / g0;
        let estimate = g * (weighted_downwash(HT) - weighted_downwash(HT + 4.0 * hb)) / free;
        let r = e / e0;
        assert!((r - want_r).abs() < 2e-3, "h/b {hb}: {r}");
        assert!(
            (r / estimate - want_g).abs() < 3e-3,
            "h/b {hb}: {}",
            r / estimate
        );
        assert!(r > last && r < 1.0, "h/b {hb}: towards free air");
        last = r;
        assert!(
            (x - x0 - want_x).abs() < 1e-3 && x > x0,
            "h/b {hb}: Xnp shift {}",
            x - x0
        );
        if hb >= 0.25 {
            assert!((r / estimate - 1.0).abs() < 0.15, "h/b {hb}: row's 15%");
        }
    }
}
