//! Velocity induced by a horseshoe vortex (AVL's vortex-lattice kernel).

use volar_geom::Vec3;

/// AVL's 1/(4 pi), exactly as `aic.f` writes it (`DATA PI4INV / 0.079577472 /`).
/// It differs from 1/(4 pi) in the ninth digit; VOLAR keeps it so its numbers
/// match AVL's.
pub const PI4INV: f64 = 0.079577472;

/// Velocity at `p` induced by a horseshoe vortex of unit circulation: a bound
/// leg from `a` to `b` (included only if `bound`) and two trailing legs from
/// `a` and `b` to x = +infinity.
///
/// `beta` = sqrt(1 - Mach^2) is the Prandtl-Glauert factor: x distances are
/// divided by it, and so is the x velocity. `rcore` is the core radius of
/// Leishman's variant of the Scully core model, v = r / sqrt(r^4 + rcore^4) / 2 pi.
///
/// As in AVL, a leg is skipped where its formula would divide by zero: the
/// bound leg when `p` is at an endpoint or on the leg's line, and a trailing
/// leg when `p` is at its start. With `rcore = 0`, a point on a trailing leg's
/// line gives NaN, as in AVL.
// Ported from AVL 3.52 aic.f: VORVELC
pub fn vorvelc(p: Vec3, bound: bool, a: Vec3, b: Vec3, beta: f64, rcore: f64) -> Vec3 {
    // Prandtl-Glauert coordinates.
    let a = Vec3::new((a.x - p.x) / beta, a.y - p.y, a.z - p.z);
    let b = Vec3::new((b.x - p.x) / beta, b.y - p.y, b.z - p.z);

    let asq = a.x * a.x + a.y * a.y + a.z * a.z;
    let bsq = b.x * b.x + b.y * b.y + b.z * b.z;
    let amag = asq.sqrt();
    let bmag = bsq.sqrt();

    let rcore2 = rcore * rcore;
    let rcore4 = rcore2 * rcore2;

    let (mut u, mut v, mut w) = (0.0, 0.0, 0.0);

    // The bound leg.
    if bound && amag * bmag != 0.0 {
        let axb = [
            a.y * b.z - a.z * b.y,
            a.z * b.x - a.x * b.z,
            a.x * b.y - a.y * b.x,
        ];
        let axbsq = axb[0] * axb[0] + axb[1] * axb[1] + axb[2] * axb[2];
        if axbsq != 0.0 {
            let adb = a.x * b.x + a.y * b.y + a.z * b.z;
            let alsq = asq + bsq - 2.0 * adb;
            // Leishman core model.
            let t = ((bsq - adb) / (bsq * bsq + rcore4).sqrt().sqrt()
                + (asq - adb) / (asq * asq + rcore4).sqrt().sqrt())
                / (axbsq * axbsq + alsq * alsq * rcore4).sqrt();
            u = axb[0] * t;
            v = axb[1] * t;
            w = axb[2] * t;
        }
    }

    // The trailing leg from `a`.
    if amag != 0.0 {
        let rsq = a.z * a.z + a.y * a.y;
        let t = -(1.0 - a.x / amag) / (rsq * rsq + rcore4).sqrt();
        v += a.z * t;
        w -= a.y * t;
    }

    // The trailing leg from `b`.
    if bmag != 0.0 {
        let rsq = b.z * b.z + b.y * b.y;
        let t = (1.0 - b.x / bmag) / (rsq * rsq + rcore4).sqrt();
        v += b.z * t;
        w -= b.y * t;
    }

    Vec3::new(u * PI4INV / beta, v * PI4INV, w * PI4INV)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use volar_testdata::probe_rows;

    fn v3(r: &[f64]) -> Vec3 {
        Vec3::new(r[0], r[1], r[2])
    }

    /// Same bits, or both NaN.
    fn same(x: f64, y: f64) -> bool {
        x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan())
    }

    /// Equal (so +0 and -0 count as the same), or both NaN.
    fn equal(x: f64, y: f64) -> bool {
        x == y || (x.is_nan() && y.is_nan())
    }

    #[test]
    fn bit_identical_to_avl_for_every_probe_row() {
        let rows = probe_rows("vorvelc").unwrap();
        assert_eq!(rows.len(), 111);
        for (i, r) in rows.iter().enumerate() {
            let got = vorvelc(
                v3(&r[0..3]),
                r[3] == 1.0,
                v3(&r[4..7]),
                v3(&r[7..10]),
                r[10],
                r[11],
            );
            for k in 0..3 {
                assert!(
                    same(got[k], r[12 + k]),
                    "row {}, component {k}: {:e} vs AVL {:e}",
                    i + 1,
                    got[k],
                    r[12 + k]
                );
            }
        }
    }

    #[test]
    fn infinite_line_limit() {
        // A very long bound leg with the trailing legs far away acts like an
        // infinite line vortex: |v| = 1 / (2 pi d), here d = 0.5 below it. The
        // leg runs along +y, so below it the flow goes forward (-x).
        let big = 1e7;
        let v = vorvelc(
            Vec3::new(0.0, 0.0, -0.5),
            true,
            Vec3::new(0.0, -big, 0.0),
            Vec3::new(0.0, big, 0.0),
            1.0,
            0.0,
        );
        let expect = -2.0 * PI4INV / 0.5;
        assert!((v.x - expect).abs() <= 1e-12 * expect.abs(), "{v:?}");
        // The trailing legs, 1e7 away, add only about 2 / (4 pi 1e7) downwash.
        assert_eq!(v.y, 0.0);
        assert!(
            v.z < 0.0 && v.z.abs() <= 2.0 * PI4INV / big * 1.000_001,
            "{v:?}"
        );
    }

    #[test]
    fn semi_infinite_leg_limit() {
        // Abreast of a trailing leg's start, the leg induces 1 / (4 pi h). The
        // leg from `a` carries the circulation toward `a` (along -x), so at
        // +y it induces downwash.
        let v = vorvelc(
            Vec3::new(0.0, 2.0, 0.0),
            false,
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1e9, 0.0, 0.0),
            1.0,
            0.0,
        );
        assert!((v.z + PI4INV / 2.0).abs() <= 1e-15, "{v:?}");
        assert_eq!((v.x, v.y), (0.0, 0.0));
    }

    #[test]
    fn core_removes_the_singularity() {
        let a = Vec3::new(0.0, -1.0, 0.0);
        let b = Vec3::new(0.0, 1.0, 0.0);
        // The bound leg's own share, just off it: without a core it grows as
        // 1/d; with a core it falls to zero as the point nears the leg.
        let at =
            |d: f64, rc: f64, bound: bool| vorvelc(Vec3::new(d, 0.0, 0.0), bound, a, b, 1.0, rc);
        let near = |d: f64, rc: f64| (at(d, rc, true) - at(d, rc, false)).z;
        assert!(near(1e-9, 0.0).abs() > 1e7);
        assert!(near(1e-9, 0.05).abs() < 1e-4);
        assert!(near(1e-9, 0.05).abs() < near(1e-3, 0.05).abs());
        // Far outside the core the core changes almost nothing.
        let far = |rc: f64| vorvelc(Vec3::new(0.0, 0.0, 30.0), true, a, b, 1.0, rc);
        assert!((far(0.01) - far(0.0)).abs().max_element() <= 1e-15);
    }

    fn coord() -> impl Strategy<Value = f64> {
        -3.0f64..3.0
    }

    fn point() -> impl Strategy<Value = Vec3> {
        (coord(), coord(), coord()).prop_map(|(x, y, z)| Vec3::new(x, y, z))
    }

    /// Distance from `p` to the segment from `a` to `b`.
    fn segment_distance(p: Vec3, a: Vec3, b: Vec3) -> f64 {
        let ab = b - a;
        let t = if ab.length_squared() > 0.0 {
            ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (p - (a + t * ab)).length()
    }

    /// Distance from `p` to the nearest leg: the bound leg (when present) and
    /// both trailing legs (rays from `a` and `b` towards +x).
    fn leg_distance(p: Vec3, a: Vec3, b: Vec3, bound: bool) -> f64 {
        let ray = |q: Vec3| {
            let t = (p.x - q.x).max(0.0);
            (p - (q + Vec3::new(t, 0.0, 0.0))).length()
        };
        let legs = ray(a).min(ray(b));
        if bound {
            legs.min(segment_distance(p, a, b))
        } else {
            legs
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        /// Mirroring the whole picture in y (and swapping the endpoints to keep
        /// the circulation sense) mirrors the velocity. The two trailing legs
        /// are then added in the other order, so allow for rounding.
        #[test]
        fn mirror_symmetry(p in point(), a in point(), b in point(), bound in any::<bool>(),
                           beta in 0.2f64..=1.0, rc in 0.0f64..0.3) {
            let m = |q: Vec3| Vec3::new(q.x, -q.y, q.z);
            let v = vorvelc(p, bound, a, b, beta, rc);
            let w = vorvelc(m(p), bound, m(b), m(a), beta, rc);
            let tol = 1e-13 * (1.0 + v.abs().max_element());
            let close = |x: f64, y: f64| equal(x, y) || (x - y).abs() <= tol;
            prop_assert!(close(w.x, v.x) && close(w.y, -v.y) && close(w.z, v.z), "{:?} {:?}", v, w);
        }

        /// Swapping the endpoints reverses the circulation: the velocity flips.
        #[test]
        fn reversal_flips_the_velocity(p in point(), a in point(), b in point(),
                                       bound in any::<bool>(), beta in 0.2f64..=1.0,
                                       rc in 0.0f64..0.3) {
            let v = vorvelc(p, bound, a, b, beta, rc);
            let w = vorvelc(p, bound, b, a, beta, rc);
            prop_assert!(((v + w).abs().max_element()) <= 1e-12 * (1.0 + v.abs().max_element()));
        }

        /// Moving the point and the vortex together changes nothing, except
        /// for rounding in the differences.
        #[test]
        fn translation_invariance(p in point(), a in point(), b in point(), shift in point(),
                                  beta in 0.2f64..=1.0) {
            let v = vorvelc(p, true, a, b, beta, 0.01);
            let w = vorvelc(p + shift, true, a + shift, b + shift, beta, 0.01);
            prop_assert!((v - w).abs().max_element() <= 1e-9 * (1.0 + v.abs().max_element()));
        }

        /// Prandtl-Glauert stretch (T146): the velocity at `beta` is the
        /// incompressible (`beta = 1`) velocity of the geometry with every x
        /// divided by `beta`, with u divided by `beta` once more. Rounding of
        /// the x differences is the only change, so the match is to 1e-13 of
        /// the velocity scale of one leg, 2 PI4INV / (beta d), where d >= 0.05
        /// is the distance to the nearest leg in stretched space. (The legs'
        /// contributions can cancel, so the net velocity is no scale.)
        #[test]
        fn mach_scaling_is_the_prandtl_glauert_stretch(
            p in point(), a in point(), b in point(), bound in any::<bool>(),
            mach in 0.0f64..0.95, rc in 0.0f64..0.3,
        ) {
            let beta = (1.0 - mach * mach).sqrt();
            let s = |q: Vec3| Vec3::new(q.x / beta, q.y, q.z);
            let d = leg_distance(s(p), s(a), s(b), bound);
            prop_assume!(d >= 0.05);
            let v = vorvelc(p, bound, a, b, beta, rc);
            let w = vorvelc(s(p), bound, s(a), s(b), 1.0, rc);
            let expect = Vec3::new(w.x / beta, w.y, w.z);
            let tol = 1e-13 * 2.0 * PI4INV / (beta * d);
            prop_assert!((v - expect).abs().max_element() <= tol,
                "beta {}: {:?} vs stretched {:?}", beta, v, expect);
        }

        /// With `beta` a power of two the stretch is exact, so the match is bit
        /// for bit, for any point (NaN on a trailing leg included).
        #[test]
        fn mach_scaling_is_exact_for_power_of_two_beta(
            p in point(), a in point(), b in point(), bound in any::<bool>(),
            k in 0i32..4, rc in 0.0f64..0.3,
        ) {
            let beta = 0.5f64.powi(k);
            let s = |q: Vec3| Vec3::new(q.x / beta, q.y, q.z);
            let v = vorvelc(p, bound, a, b, beta, rc);
            let w = vorvelc(s(p), bound, s(a), s(b), 1.0, rc);
            let expect = Vec3::new(w.x / beta, w.y, w.z);
            for d in 0..3 {
                prop_assert_eq!(v[d].to_bits(), expect[d].to_bits(), "beta {} component {}", beta, d);
            }
        }

        /// With the point at x = 0 the stretch is exact for any `beta`.
        #[test]
        fn mach_scaling_is_exact_with_the_point_at_x_zero(
            p in point(), a in point(), b in point(), bound in any::<bool>(),
            mach in 0.0f64..0.95, rc in 0.0f64..0.3,
        ) {
            let p = Vec3::new(0.0, p.y, p.z);
            let beta = (1.0 - mach * mach).sqrt();
            let s = |q: Vec3| Vec3::new(q.x / beta, q.y, q.z);
            let v = vorvelc(p, bound, a, b, beta, rc);
            let w = vorvelc(s(p), bound, s(a), s(b), 1.0, rc);
            let expect = Vec3::new(w.x / beta, w.y, w.z);
            for d in 0..3 {
                prop_assert_eq!(v[d].to_bits(), expect[d].to_bits(), "beta {} component {}", beta, d);
            }
        }

        /// Splitting a bound leg at its midpoint into two horseshoes gives the
        /// same velocity: the two inner trailing legs cancel.
        #[test]
        fn bound_leg_superposition(p in point(), a in point(), b in point(), beta in 0.2f64..=1.0) {
            let mid = 0.5 * (a + b);
            let whole = vorvelc(p, true, a, b, beta, 0.0);
            let parts = vorvelc(p, true, a, mid, beta, 0.0) + vorvelc(p, true, mid, b, beta, 0.0);
            let scale = 1.0 + whole.abs().max_element() + parts.abs().max_element();
            prop_assert!((whole - parts).abs().max_element() <= 1e-9 * scale, "{:?} {:?}", whole, parts);
        }
    }
}
