//! Closed-form results from aerodynamic theory.
//!
//! Each function names its source: book, edition and section. Keep these
//! independent of RAVL's ported code, so a test that compares the two is a
//! real cross-check.

use std::f64::consts::PI;

/// Tangential speed induced by a 2-D point vortex of circulation `gamma` at
/// distance `r`: `|gamma| / (2 pi r)`.
///
/// Source: J. D. Anderson, *Fundamentals of Aerodynamics*, 6th ed., section
/// 3.14 (vortex flow), `V_theta = -Gamma / (2 pi r)` with Anderson's
/// clockwise-positive circulation; this function returns the magnitude.
///
/// `r` must be positive; `r = 0` gives infinity, as the formula does.
pub fn point_vortex_speed(gamma: f64, r: f64) -> f64 {
    gamma.abs() / (2.0 * PI * r)
}

/// Velocity `(u, v)` at `(x, y)` induced by a 2-D point vortex of circulation
/// `gamma` at the origin, with counter-clockwise circulation positive:
/// `u = -gamma y / (2 pi r^2)`, `v = gamma x / (2 pi r^2)`.
///
/// Source: as [`point_vortex_speed`]; the sign follows the right-hand rule
/// about +z, the convention AVL uses for its vortex filaments.
pub fn point_vortex_velocity(gamma: f64, x: f64, y: f64) -> [f64; 2] {
    let r2 = x * x + y * y;
    let k = gamma / (2.0 * PI * r2);
    [-k * y, k * x]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) -> bool {
        (a - b).abs() <= rel * b.abs().max(f64::MIN_POSITIVE)
    }

    #[test]
    fn speed_matches_hand_values() {
        assert!(close(point_vortex_speed(2.0 * PI, 1.0), 1.0, 1e-15));
        assert!(close(point_vortex_speed(-2.0 * PI, 0.5), 2.0, 1e-15));
        assert!(close(
            point_vortex_speed(1.0, 1.0),
            0.159_154_943_091_895_35,
            1e-15
        ));
        assert_eq!(point_vortex_speed(0.0, 3.0), 0.0);
        assert_eq!(point_vortex_speed(1.0, 0.0), f64::INFINITY);
    }

    #[test]
    fn velocity_is_tangential_with_the_right_magnitude_and_sense() {
        for &(g, x, y) in &[
            (1.0, 1.0, 0.0),
            (1.0, 0.0, 2.0),
            (-3.0, -1.5, 0.25),
            (0.7, 1e-6, -1e-6),
            (5.0, 1e6, 3e5),
        ] {
            let [u, v] = point_vortex_velocity(g, x, y);
            let r = f64::hypot(x, y);
            // Perpendicular to the radius.
            assert!((u * x + v * y).abs() <= 1e-15 * r * f64::hypot(u, v));
            // Magnitude.
            assert!(close(f64::hypot(u, v), point_vortex_speed(g, r), 1e-14));
            // Counter-clockwise for positive gamma: z of (r x V) has the sign of gamma.
            assert_eq!((x * v - y * u).signum(), g.signum());
        }
        // On the +x axis a positive vortex blows in +y.
        assert_eq!(point_vortex_velocity(2.0 * PI, 1.0, 0.0), [-0.0, 1.0]);
    }

    /// The line integral of the velocity round any circle about the vortex is
    /// the circulation (Kelvin / Stokes). Trapezoidal rule on a periodic
    /// integrand converges spectrally, so 64 points give round-off accuracy.
    #[test]
    fn circulation_round_a_circle_is_gamma() {
        for &(g, r) in &[(1.0, 1.0), (-2.5, 0.01), (10.0, 300.0)] {
            let n = 64;
            let mut sum = 0.0;
            for i in 0..n {
                let t = 2.0 * PI * f64::from(i) / f64::from(n);
                let (x, y) = (r * t.cos(), r * t.sin());
                let [u, v] = point_vortex_velocity(g, x, y);
                // dl = r (-sin t, cos t) dt
                sum += (u * -t.sin() + v * t.cos()) * r * (2.0 * PI / f64::from(n));
            }
            assert!(close(sum, g, 1e-13), "gamma {g}, r {r}: got {sum}");
        }
    }

    #[test]
    fn speed_scales_as_one_over_r() {
        for &r in &[1e-8, 1e-3, 1.0, 7.5, 1e9] {
            let a = point_vortex_speed(3.0, r);
            let b = point_vortex_speed(3.0, 2.0 * r);
            assert!(close(a, 2.0 * b, 1e-15));
        }
    }

    mod props {
        use super::super::*;
        use proptest::prelude::*;

        proptest! {
            /// Linear in gamma: velocity(a g) = a velocity(g).
            #[test]
            fn velocity_is_linear_in_gamma(
                g in -1e3f64..1e3, a in -1e3f64..1e3,
                x in -1e3f64..1e3, y in -1e3f64..1e3,
            ) {
                prop_assume!(x.abs() + y.abs() > 1e-3);
                let v1 = point_vortex_velocity(a * g, x, y);
                let v0 = point_vortex_velocity(g, x, y);
                for k in 0..2 {
                    let want = a * v0[k];
                    prop_assert!((v1[k] - want).abs() <= 1e-12 * (want.abs() + f64::MIN_POSITIVE) + 1e-300);
                }
            }

            /// Point symmetry: the velocity at -p is minus the velocity at p.
            #[test]
            fn velocity_is_odd_in_position(
                g in -1e3f64..1e3, x in -1e3f64..1e3, y in -1e3f64..1e3,
            ) {
                prop_assume!(x.abs() + y.abs() > 1e-3);
                let a = point_vortex_velocity(g, x, y);
                let b = point_vortex_velocity(g, -x, -y);
                prop_assert_eq!(a[0], -b[0]);
                prop_assert_eq!(a[1], -b[1]);
            }
        }
    }
}
