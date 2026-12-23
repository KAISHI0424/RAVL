//! Vortex-kernel checks (theory plan K1): VOLAR's horseshoe kernel `vorvelc`
//! (ported from AVL's `aic.f` VORVELC) against the closed-form Biot-Savart
//! velocity of a horseshoe vortex, at Mach 0 with no core.
//!
//! AVL writes 1/(4 pi) as the constant `PI4INV = 0.079577472`, which is
//! 5.7e-9 too large in relative terms. VOLAR keeps it to match AVL. The checks
//! below therefore (1) remove that constant and compare the rest with theory
//! to 1e-12, and (2) check separately that the only difference from theory
//! is that constant.

use std::f64::consts::PI;

use volar_aero::vortex::{PI4INV, vorvelc};
use volar_geom::Vec3;
use volar_theory::analytic::{horseshoe_velocity, segment_velocity, semi_infinite_velocity};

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
    let mut rng = Lcg(0x0052_4156_4c2d_4b31); // "VOLAR-K1"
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
                    "case {i}, bound {bound}, component {k}: VOLAR {:e}, theory {:e}, \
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

    // Raw VOLAR output (with AVL's constant) is off theory by exactly that ratio.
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
    use volar_theory::analytic::point_vortex_speed;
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

/// A closed vortex ring built from `vorvelc` pieces: corners a, b, c, d in
/// the plane z = 0, with d = a + (s, 0, 0) and c = b + (s, 0, 0), as the
/// horseshoe a-b minus the horseshoe d-c. The trailing legs beyond d and c
/// cancel, leaving the loop a -> b -> c -> d -> a.
fn ring(p: [f64; 3], a: [f64; 3], b: [f64; 3], s: f64) -> [f64; 3] {
    let d = [a[0] + s, a[1], a[2]];
    let c = [b[0] + s, b[1], b[2]];
    let v =
        vorvelc(v3(p), true, v3(a), v3(b), 1.0, 0.0) - vorvelc(v3(p), true, v3(d), v3(c), 1.0, 0.0);
    let v = v / avl_constant_ratio();
    [v.x, v.y, v.z]
}

/// Check K3, part 1: far from a square ring of side s the velocity is that
/// of a doublet of moment Γ s² along the ring's normal, with an error that
/// falls as (s/r)².
#[test]
fn square_ring_far_field_is_a_doublet() {
    use volar_theory::analytic::doublet_velocity;
    let s = 1.0;
    // Centred on the origin: a = (-s/2, -s/2), b = (-s/2, s/2). The loop
    // a -> b -> c -> d goes +y then +x then -y then -x: clockwise seen from
    // +z, so the right-hand-rule normal is -z.
    let a = [-0.5 * s, -0.5 * s, 0.0];
    let b = [-0.5 * s, 0.5 * s, 0.0];
    let m = [0.0, 0.0, -s * s];
    let dirs: [[f64; 3]; 5] = [
        [0.0, 0.0, 1.0],
        [-1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.6, -0.48, 0.64],
        [-0.36, 0.48, -0.8],
    ];
    // Not downstream in the ring's own plane: there the point sits between
    // the two cancelling pairs of trailing legs, which are each 1e8 times
    // stronger than the ring, so round-off swamps the comparison.
    for dir in dirs {
        let mut coeff_10 = 0.0;
        for &dist in &[10.0, 100.0, 1000.0] {
            let p = [dir[0] * dist, dir[1] * dist, dir[2] * dist];
            let got = ring(p, a, b, s);
            let want = doublet_velocity(p, m);
            let err = norm([got[0] - want[0], got[1] - want[1], got[2] - want[2]]) / norm(want);
            // Measured: 0.5 (s/r)² on the axis, 0.375 (s/r)² in the plane.
            let coeff = err * (dist / s).powi(2);
            assert!(coeff <= 0.501, "dir {dir:?}, r {dist}: error {err:e}");
            if dist == 10.0 {
                coeff_10 = coeff;
            }
            if dist == 1000.0 {
                assert!(err <= 1e-6, "dir {dir:?}, r {dist}: error {err:e}");
            }
            if dist == 100.0 {
                // The error really is the (s/r)² term: the same coefficient
                // at r = 10 and 100 (at 1000 round-off starts to show
                // upstream, from the 1 - cos t cancellation in each
                // trailing leg, but stays below 1e-6).
                assert!(
                    (coeff - coeff_10).abs() <= 1e-2 * coeff_10,
                    "dir {dir:?}: coefficient {coeff} at 100, {coeff_10} at 10"
                );
            }
        }
    }
}

/// Fourth-order central difference of component `k` of `f` along axis `j`.
fn d4(f: &dyn Fn([f64; 3]) -> [f64; 3], p: [f64; 3], j: usize, k: usize, h: f64) -> f64 {
    let at = |t: f64| {
        let mut q = p;
        q[j] += t;
        f(q)[k]
    };
    (-at(2.0 * h) + 8.0 * at(h) - 8.0 * at(-h) + at(-2.0 * h)) / (12.0 * h)
}

/// Check K3, part 2: the induced velocity has zero divergence and zero curl
/// away from the vortex lines (it is a potential flow). Checked for a single
/// horseshoe and for the closed ring at 200 points.
#[test]
fn induced_velocity_is_divergence_and_curl_free() {
    let mut rng = Lcg(0x4b33);
    let mut worst = 0.0f64;
    for _ in 0..200 {
        let (p, a, b) = case(&mut rng, 0.2);
        let sx = rng.range(0.2, 1.0);
        let horseshoe = |q: [f64; 3]| {
            let v = vorvelc(v3(q), true, v3(a), v3(b), 1.0, 0.0);
            [v.x, v.y, v.z]
        };
        let closed = |q: [f64; 3]| ring(q, a, b, sx);
        let fields: [&dyn Fn([f64; 3]) -> [f64; 3]; 2] = [&horseshoe, &closed];
        for f in fields {
            // Gradient scale: the legs' summed speed over the distance to
            // the nearest line (the ring's extra legs are of the same size).
            let dist = dist_segment(p, a, b)
                .min(dist_ray(p, a))
                .min(dist_ray(p, b));
            let scale = scale(p, a, b) / dist;
            let h = 1.5e-3 * dist;
            let g = |j, k| d4(f, p, j, k, h);
            let div = g(0, 0) + g(1, 1) + g(2, 2);
            let curl = [g(1, 2) - g(2, 1), g(2, 0) - g(0, 2), g(0, 1) - g(1, 0)];
            let e = div.abs().max(norm(curl)) / scale;
            worst = worst.max(e);
            assert!(
                e <= 1e-10,
                "p {p:?}: div {div:e}, curl {curl:?}, scale {scale:e}"
            );
        }
    }
    eprintln!("K3 worst divergence or curl / scale: {worst:e}");
}

/// Check K4: exact symmetries of the horseshoe kernel, as property tests on
/// random geometry, Mach number (Prandtl-Glauert β) and core size.
mod symmetry {
    use super::*;
    use proptest::prelude::*;

    /// Round-off scale for `vorvelc` at β: the incompressible legs' summed
    /// speed in Prandtl-Glauert coordinates (x / β), times 1/β for the x
    /// velocity.
    fn pg_scale(p: [f64; 3], a: [f64; 3], b: [f64; 3], beta: f64) -> f64 {
        let t = |q: [f64; 3]| [q[0] / beta, q[1], q[2]];
        scale(t(p), t(a), t(b)) / beta
    }

    fn arb_case() -> impl Strategy<Value = ([f64; 3], [f64; 3], [f64; 3], f64, f64)> {
        (
            prop::array::uniform3(-3.0f64..3.0),
            prop::array::uniform3(-2.0f64..2.0),
            prop::array::uniform3(-2.0f64..2.0),
            0.3f64..=1.0,
            prop_oneof![Just(0.0), 1e-3f64..0.3],
        )
            .prop_filter(
                "point clear of the legs, legs not degenerate",
                |(p, a, b, _, _)| {
                    let len = norm([b[0] - a[0], b[1] - a[1], b[2] - a[2]]);
                    len > 0.05
                        && dist_segment(*p, *a, *b)
                            .min(dist_ray(*p, *a))
                            .min(dist_ray(*p, *b))
                            > 0.02 * len.max(1.0)
                },
            )
    }

    fn assert_close(got: Vec3, want: Vec3, s: f64) -> Result<(), TestCaseError> {
        for k in 0..3 {
            prop_assert!(
                (got[k] - want[k]).abs() <= 1e-12 * s,
                "component {k}: {:e} vs {:e} (scale {s:e})",
                got[k],
                want[k]
            );
        }
        Ok(())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(500))]

        /// Swapping the ends reverses every leg: ∞→b→a→∞ is the original
        /// horseshoe with the circulation reversed.
        #[test]
        fn swapping_the_ends_reverses_the_velocity((p, a, b, beta, rc) in arb_case(), bound: bool) {
            let v = vorvelc(v3(p), bound, v3(a), v3(b), beta, rc);
            let w = vorvelc(v3(p), bound, v3(b), v3(a), beta, rc);
            assert_close(w, -v, pg_scale(p, a, b, beta))?;
        }

        /// Mirror in y (and, separately, in z): the mirrored horseshoe,
        /// traversed b' → a' as AVL's image vortices are, induces the
        /// mirrored velocity at the mirrored point.
        #[test]
        fn mirror_images_give_mirrored_velocity((p, a, b, beta, rc) in arb_case(), bound: bool, axis in 1usize..=2) {
            let m = |q: [f64; 3]| { let mut r = q; r[axis] = -r[axis]; r };
            let v = vorvelc(v3(p), bound, v3(a), v3(b), beta, rc);
            let w = vorvelc(v3(m(p)), bound, v3(m(b)), v3(m(a)), beta, rc);
            let mut mv = v;
            mv[axis] = -mv[axis];
            assert_close(w, mv, pg_scale(p, a, b, beta))?;
        }

        /// Scaling every length (and the core) by k scales the velocity by
        /// 1/k; moving everything by the same offset changes nothing.
        #[test]
        fn scale_and_translation((p, a, b, beta, rc) in arb_case(), bound: bool,
                                 k in 1e-3f64..1e3, off in prop::array::uniform3(-10.0f64..10.0)) {
            let v = vorvelc(v3(p), bound, v3(a), v3(b), beta, rc);
            let s = pg_scale(p, a, b, beta);
            let sc = |q: [f64; 3]| v3([k * q[0], k * q[1], k * q[2]]);
            let w = vorvelc(sc(p), bound, sc(a), sc(b), beta, k * rc) * k;
            assert_close(w, v, s)?;
            let tr = |q: [f64; 3]| v3([q[0] + off[0], q[1] + off[1], q[2] + off[2]]);
            let w = vorvelc(tr(p), bound, tr(a), tr(b), beta, rc);
            // Translation rounds the coordinates, relative to |off|.
            let grow = 1.0 + norm(off);
            assert_close(w, v, s * grow * 10.0)?;
        }

        /// Prandtl-Glauert: at β the kernel is the incompressible kernel in
        /// coordinates with x divided by β, with the x velocity also divided
        /// by β (AVL's model of compressibility).
        #[test]
        fn prandtl_glauert_is_the_stretched_incompressible_field((p, a, b, beta, rc) in arb_case(), bound: bool) {
            let t = |q: [f64; 3]| v3([q[0] / beta, q[1], q[2]]);
            let v = vorvelc(v3(p), bound, v3(a), v3(b), beta, rc);
            let w = vorvelc(t(p), bound, t(a), t(b), 1.0, rc);
            assert_close(v, Vec3::new(w.x / beta, w.y, w.z), pg_scale(p, a, b, beta))?;
        }
    }
}
