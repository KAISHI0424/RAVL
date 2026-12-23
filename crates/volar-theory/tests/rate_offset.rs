//! T2122: a horizontal tail's rate offset against sweep and aspect ratio.
//!
//! T2121 found that `d = CL_q c/(2 CL_α) − l_t` (in tail chords) is one
//! length per planform, whatever the arm: Etkin's `CL_q` estimate holds
//! exactly with the rate arm `l_t + d c_t`. Here the T2113 tail (constant
//! chord 0.2, 8 chordwise vortices, 12 strips per half) is swept 0, 15,
//! 30 and 45° at aspect ratios 2, 4 and 8, its mean chord's quarter point
//! (at a quarter of the span) 4 tail chords behind the reference point.
//! The estimate: thin-airfoil theory puts the rate lift of a section at
//! its three-quarter chord (`d = 1/2`), and on a swept tail the pitch
//! rate also twists it (each section's three-quarter chord sits `(y −
//! b/4) tan Λ` behind the mean one's), so
//! `d ≈ 1/2 + (ȳ − b/4) tan Λ / c_t` with `ȳ` the centroid of the weight
//! a section's twist has on the total lift. By the reverse-flow theorem
//! (Munk; Heaslet and Spreiter) that weight is the α load of the wing in
//! reversed flow, here the same tail swept forward; the tail's own α
//! load is the naive choice. Both centroids come from AVL's strip loads.
//!
//! Findings (printed by this test; centroids in `b/2`):
//!
//! | AR | Λ | `d` | own centroid | estimate | reversed centroid | estimate |
//! |---|---|---|---|---|---|---|
//! | 2 | 0° | 0.5398 | 0.4282 | 0.5000 | 0.4282 | 0.5000 |
//! | 2 | 45° | 0.4326 | 0.4415 | 0.4415 | 0.4159 | 0.4159 |
//! | 4 | 0° | 0.5177 | 0.4359 | 0.5000 | 0.4359 | 0.5000 |
//! | 4 | 30° | 0.4215 | 0.4512 | 0.4436 | 0.4228 | 0.4109 |
//! | 4 | 45° | 0.3333 | 0.4635 | 0.4269 | 0.4151 | 0.3303 |
//! | 8 | 0° | 0.5079 | 0.4485 | 0.5000 | 0.4485 | 0.5000 |
//! | 8 | 30° | 0.3470 | 0.4691 | 0.4286 | 0.4325 | 0.3441 |
//! | 8 | 45° | 0.2043 | 0.4817 | 0.4267 | 0.4273 | 0.2092 |
//!
//! With the reversed-flow centroid the estimate is within 0.040 tail
//! chords of AVL's `d` in all twelve cases (the row's 0.05 holds); most
//! of what is left is the unswept excess over 1/2 (0.040, 0.018 and
//! 0.008 at AR 2, 4 and 8, falling as 1/AR). With the tail's own load
//! the estimate is 0.22 tail chords off at AR 8 and 45°: aft sweep moves
//! the load outboard but the twist's weight inboard, so the rate lift of
//! a swept tail sits well ahead of its mean three-quarter chord.

use std::path::Path;

use volar_aero::{OperatingPoint, force_derivatives, references, solve, stability_rates, vinfab};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const C_W: f64 = 0.25;
const C_T: f64 = 0.2;
const NC: usize = 8;
const ARM: f64 = 4.0;

/// `(d, ȳ/(b/2))` of the tail at aspect ratio `ar`, swept `sweep_deg`.
fn offset(ar: f64, sweep_deg: f64) -> (f64, f64) {
    let b = ar * C_T;
    let tan = sweep_deg.to_radians().tan();
    let x_t = 0.25 * C_W + ARM * C_T - C_T / 4.0 - b / 4.0 * tan;
    let x_tip = x_t + b / 2.0 * tan;
    let text = format!(
        "T\n0.0\n0 0 0.0\n{} {C_W} 2.0\n{} 0.0 0.0\n\
         SURFACE\nTail\n{NC} 0.0 12 -2.0\nYDUPLICATE\n0.0\nSECTION\n{x_t} 0.0 0.0 {C_T} 0.0\nSECTION\n{x_tip} {} 0.0 {C_T} 0.0\n",
        2.0 * C_W,
        0.25 * C_W,
        b / 2.0
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.05,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    // Spanwise centroid of the right half's α load (strip middles).
    let (mut num, mut den) = (0.0, 0.0);
    for (st, sf) in mesh.strips.iter().zip(&s.strips) {
        let y = 0.5 * (st.le_left.y + st.le_right.y);
        if y > 0.0 {
            num += sf.cnc * st.width * y;
            den += sf.cnc * st.width;
        }
    }
    let y_bar = num / den;
    // Derivatives at α = 0 (linear solve: CL_q does not depend on α's
    // value, but the stability axes do, so take them at zero).
    let op0 = OperatingPoint { alpha: 0.0, ..op };
    let s0 = solve(&f, &mesh, &op0, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, 0.0, -1.0);
    let fd = force_derivatives(&s0.totals, &vinfab(0.0, 0.0), &rates, references(&f.header));
    let d = (fd.cl.q * C_W / (2.0 * fd.cl.alpha) - ARM * C_T) / C_T;
    (d, y_bar / (b / 2.0))
}

#[test]
fn rate_offset() {
    // (AR, sweep, d) measured with AVL's numbers.
    let want = [
        (2.0, 0.0, 0.5398),
        (2.0, 15.0, 0.5169),
        (2.0, 30.0, 0.4842),
        (2.0, 45.0, 0.4326),
        (4.0, 0.0, 0.5177),
        (4.0, 15.0, 0.4780),
        (4.0, 30.0, 0.4215),
        (4.0, 45.0, 0.3333),
        (8.0, 0.0, 0.5079),
        (8.0, 15.0, 0.4426),
        (8.0, 30.0, 0.3470),
        (8.0, 45.0, 0.2043),
    ];
    let mut worst_own: f64 = 0.0;
    for (ar, sweep, want_d) in want {
        let (d, eta) = offset(ar, sweep);
        let (_, eta_r) = offset(ar, -sweep);
        let b = ar * C_T;
        let tan = f64::to_radians(sweep).tan();
        let est = 0.5 + (eta * b / 2.0 - b / 4.0) * tan / C_T;
        let est_r = 0.5 + (eta_r * b / 2.0 - b / 4.0) * tan / C_T;
        println!(
            "AR {ar} sweep {sweep}: d {d:.4}, centroid {eta:.4} / reversed {eta_r:.4}, est {est:.4} ({:+.4}), reversed est {est_r:.4} ({:+.4})",
            est - d,
            est_r - d
        );
        assert!((d - want_d).abs() < 1e-4, "d {d} at AR {ar} sweep {sweep}");
        // The row's band, with the reverse-flow weight.
        assert!((est_r - d).abs() < 0.05, "reversed estimate {est_r} vs {d}");
        if sweep == 0.0 {
            assert!((eta - eta_r).abs() < 1e-15);
            // Unswept, d is just over the three-quarter chord's 1/2.
            assert!(d > 0.5 && d < 0.55);
        } else {
            // Aft sweep moves the load outboard, the twist's weight inboard.
            assert!(eta > eta_r);
        }
        worst_own = worst_own.max((est - d).abs());
    }
    // The tail's own load is the wrong weight: 0.2 tail chords off.
    assert!(worst_own > 0.2, "own-load estimate worst gap {worst_own}");
}
