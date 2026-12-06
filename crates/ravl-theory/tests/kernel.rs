//! Vortex-kernel checks (theory plan K1): RAVL's horseshoe kernel `vorvelc`
//! (ported from AVL's `aic.f` VORVELC) against the closed-form Biot-Savart
//! velocity of a horseshoe vortex, at Mach 0 with no core.
//!
//! AVL writes 1/(4 pi) as the constant `PI4INV = 0.079577472`, which is
//! 5.7e-9 too large in relative terms. RAVL keeps it to match AVL. The checks
//! below therefore (1) remove that constant and compare the rest with theory
//! to 1e-12, and (2) check separately that the only difference from theory
//! is that constant.

use std::f64::consts::PI;

use ravl_aero::vortex::{PI4INV, vorvelc};
use ravl_geom::Vec3;
use ravl_theory::analytic::{horseshoe_velocity, segment_velocity, semi_infinite_velocity};

/// AVL's constant divided by the exact 1/(4 pi).
fn avl_constant_ratio() -> f64 {
    PI4INV * 4.0 * PI
}

fn v3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// Small deterministic generator (64-bit LCG), so the cases are the same on
/// every run and every system.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        // 53 random bits in [0, 1).
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
}

/// Distance from `p` to the segment a-b.
fn dist_segment(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let l2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    let t = ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / l2).clamp(0.0, 1.0);
    norm([ap[0] - t * ab[0], ap[1] - t * ab[1], ap[2] - t * ab[2]])
}

/// Distance from `p` to the ray from `a` along +x.
fn dist_ray(p: [f64; 3], a: [f64; 3]) -> f64 {
    let t = (p[0] - a[0]).max(0.0);
    norm([p[0] - a[0] - t, p[1] - a[1], p[2] - a[2]])
}

/// One random horseshoe and a field point at least `clear` (relative to the
/// bound-leg length) away from all three legs.
fn case(rng: &mut Lcg, clear: f64) -> ([f64; 3], [f64; 3], [f64; 3]) {
    loop {
        let a = [
            rng.range(-1.0, 1.0),
            rng.range(-2.0, 0.0),
            rng.range(-0.5, 0.5),
        ];
        let b = [
            a[0] + rng.range(-0.5, 0.5),
            a[1] + rng.range(0.05, 2.0),
            a[2] + rng.range(-0.5, 0.5),
        ];
        let p = [
            rng.range(-3.0, 3.0),
            rng.range(-3.0, 3.0),
            rng.range(-2.0, 2.0),
        ];
        let len = norm([b[0] - a[0], b[1] - a[1], b[2] - a[2]]);
        let d = dist_segment(p, a, b)
            .min(dist_ray(p, a))
            .min(dist_ray(p, b));
        if d > clear * len {
            return (p, a, b);
        }
    }
}

/// Round-off scale of the closed form: the sum of the magnitudes of the three
/// legs, so cancellation between legs is not counted as an error.
fn scale(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let x = [1.0, 0.0, 0.0];
    norm(semi_infinite_velocity(p, a, x, 1.0))
        + norm(segment_velocity(p, a, b, 1.0))
        + norm(semi_infinite_velocity(p, b, x, 1.0))
}

#[test]
fn horseshoe_matches_biot_savart_on_1000_random_cases() {
    let mut rng = Lcg(0x0052_4156_4c2d_4b31); // "RAVL-K1"
    let mut worst = 0.0f64;
    for i in 0..1000 {
        let (p, a, b) = case(&mut rng, 0.02);
        for bound in [true, false] {
            let want = horseshoe_velocity(p, a, b, bound, 1.0);
            let got = vorvelc(v3(p), bound, v3(a), v3(b), 1.0, 0.0) / avl_constant_ratio();
            let s = scale(p, a, b);
            for k in 0..3 {
                let err = (got[k] - want[k]).abs() / s;
                worst = worst.max(err);
                assert!(
                    err <= 1e-12,
                    "case {i}, bound {bound}, component {k}: RAVL {:e}, theory {:e}, \
                     error {err:e} of scale {s:e}\np {p:?} a {a:?} b {b:?}",
                    got[k],
                    want[k]
                );
            }
        }
    }
    eprintln!("K1 worst error / scale: {worst:e}");
}

#[test]
fn the_only_difference_from_theory_is_avls_one_over_four_pi() {
    // The constant itself: AVL's value is 1/(4 pi) rounded to 9 digits.
    let r = avl_constant_ratio();
    assert!(
        (r - 1.0 - 5.705_79e-9).abs() < 1e-14,
        "ratio - 1 = {:e}",
        r - 1.0
    );
    assert_eq!(format!("{:.9}", 1.0 / (4.0 * PI)), "0.079577472");

    // Raw RAVL output (with AVL's constant) is off theory by exactly that ratio.
    let mut rng = Lcg(17);
    for _ in 0..200 {
        let (p, a, b) = case(&mut rng, 0.1);
        let want = horseshoe_velocity(p, a, b, true, 1.0);
        let got = vorvelc(v3(p), true, v3(a), v3(b), 1.0, 0.0);
        let s = scale(p, a, b);
        for k in 0..3 {
            assert!((got[k] - r * want[k]).abs() <= 1e-12 * s);
            if want[k].abs() > 1e-3 * s {
                // Relative error of the raw value is AVL's 5.7e-9, never more.
                let rel = (got[k] - want[k]).abs() / want[k].abs();
                assert!(rel < 5.71e-9, "relative error {rel:e}");
            }
        }
    }
}

/// Hand-checkable cases on the axes, where every leg's value is known.
#[test]
fn unit_horseshoe_hand_values() {
    let a = [0.0, -0.5, 0.0];
    let b = [0.0, 0.5, 0.0];
    let r = avl_constant_ratio();

    // Point on the centreline at the bound leg, 1 above it. Bound leg:
    // |V| = 1/(4 pi h) * 2 sin(t) with h = 1, sin t = 0.5/sqrt(1.25), flow aft
    // (+x) above a leg running along +y. Each trailing leg starts level with
    // the point, so cos t1 = 0 and |V| = 1/(4 pi h') with h' = sqrt(1.25),
    // and the two legs' y components cancel and z components add (downwash).
    let p = [0.0, 0.0, 1.0];
    let got = vorvelc(v3(p), true, v3(a), v3(b), 1.0, 0.0) / r;
    let h = 1.25f64.sqrt();
    let bound = 1.0 / (4.0 * PI) * 2.0 * (0.5 / h);
    let trail_z = -2.0 * (1.0 / (4.0 * PI * h)) * (0.5 / h);
    assert!((got.x - bound).abs() <= 1e-15, "{got:?}");
    assert!(got.y.abs() <= 1e-16, "{got:?}");
    assert!((got.z - trail_z).abs() <= 1e-15, "{got:?}");

    // Far downstream on the centreline, in the plane of the horseshoe: the
    // two trailing legs act like two infinite line vortices, the bound leg
    // fades. Downwash -> -2 * 1/(2 pi * 0.5) = -2/pi.
    let p = [1e9, 0.0, 0.0];
    let got = vorvelc(v3(p), true, v3(a), v3(b), 1.0, 0.0) / r;
    assert!((got.z + 2.0 / PI).abs() <= 1e-12, "{got:?}");
    assert!(got.x.abs() <= 1e-12 && got.y.abs() <= 1e-12, "{got:?}");

    // Far upstream the whole horseshoe fades as 1/distance^2.
    let near = vorvelc(v3([-100.0, 0.0, 0.0]), true, v3(a), v3(b), 1.0, 0.0);
    let far = vorvelc(v3([-200.0, 0.0, 0.0]), true, v3(a), v3(b), 1.0, 0.0);
    assert!((near.z / far.z - 4.0).abs() < 1e-3, "{near:?} {far:?}");
}

/// Check K2: the bound leg of a wide horseshoe tends to the 2-D point vortex
/// Γ/(2πh) at a point level with it, with the error -h²/(2L²) + O(h⁴/L⁴)
/// that the finite-segment formula predicts (L = half-span, h = distance).
/// The trailing legs give no x velocity there, so the x component isolates
/// the bound leg.
#[test]
fn wide_horseshoe_tends_to_the_2d_vortex() {
    use ravl_theory::analytic::point_vortex_speed;
    let r = avl_constant_ratio();
    for &h in &[0.01, 0.3, 1.0] {
        let mut last_err = f64::INFINITY;
        for &half in &[10.0, 30.0, 100.0, 1e3, 1e4, 1e5] {
            let l = half * h;
            let p = Vec3::new(0.0, 0.0, -h);
            let v = vorvelc(
                p,
                true,
                Vec3::new(0.0, -l, 0.0),
                Vec3::new(0.0, l, 0.0),
                1.0,
                0.0,
            ) / r;
            // Below a leg along +y the flow goes forward (-x).
            let two_d = -point_vortex_speed(1.0, h);
            let err = v.x / two_d - 1.0;
            // Exact finite-segment value: 2-D times L / sqrt(L² + h²).
            let exact = l / (l * l + h * h).sqrt() - 1.0;
            assert!(
                (err - exact).abs() <= 1e-13,
                "h {h}, L {l}: error {err:e}, segment formula {exact:e}"
            );
            // Leading term -h²/(2L²), with the next term 3/8 (h/L)⁴.
            let lead = -0.5 * (h / l).powi(2);
            assert!(
                (err - lead).abs() <= 0.4 * (h / l).powi(4) + 2e-15,
                "h {h}, L {l}: error {err:e}, leading term {lead:e}"
            );
            // It shrinks with every widening.
            assert!(err.abs() < last_err, "h {h}, L {l}");
            last_err = err.abs();
            // No sideways velocity on the centreline.
            assert_eq!(v.y, 0.0);
        }
    }
}
