//! The freestream direction for an angle of attack and a sideslip angle.

use volar_geom::Vec3;
use volar_math::Portable;

/// The unit freestream velocity in AVL's body axes (x aft, y right, z up) and
/// its derivatives with respect to the angles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Freestream {
    /// `VINF`: the freestream velocity per unit speed.
    pub v: Vec3,
    /// `VINF_A`: d`v`/d(alpha).
    pub v_alpha: Vec3,
    /// `VINF_B`: d`v`/d(beta).
    pub v_beta: Vec3,
}

/// The freestream for angle of attack `alpha` and sideslip `beta`, both in
/// radians. Positive `beta` is wind on the right cheek facing forward, so the
/// flow comes from the right and `v.y` is negative.
// Ported from AVL 3.52 aero.f: VINFAB
pub fn vinfab(alpha: f64, beta: f64) -> Freestream {
    let (sina, cosa) = (alpha.psin(), alpha.pcos());
    let (sinb, cosb) = (beta.psin(), beta.pcos());
    Freestream {
        v: Vec3::new(cosa * cosb, -sinb, sina * cosb),
        v_alpha: Vec3::new(-sina * cosb, 0.0, cosa * cosb),
        v_beta: Vec3::new(-cosa * sinb, -cosb, -sina * sinb),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use volar_testdata::probe_rows;

    /// Platform `sin`/`cos` may differ from glibc's by an ulp; every value here
    /// is at most 1 in size.
    const TOL: f64 = 1e-15;

    fn close(a: Vec3, b: [f64; 3]) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() <= TOL)
    }

    #[test]
    fn matches_avl_for_every_probe_row() {
        let rows = probe_rows("vinfab").unwrap();
        assert_eq!(rows.len(), 229);
        for r in &rows {
            let f = vinfab(r[0], r[1]);
            assert!(close(f.v, [r[2], r[3], r[4]]), "v {r:?} {f:?}");
            assert!(close(f.v_alpha, [r[5], r[6], r[7]]), "v_a {r:?} {f:?}");
            assert!(close(f.v_beta, [r[8], r[9], r[10]]), "v_b {r:?} {f:?}");
        }
    }

    #[test]
    fn exact_values_at_simple_angles() {
        let f = vinfab(0.0, 0.0);
        assert_eq!(f.v, Vec3::X);
        assert_eq!(f.v_alpha, Vec3::Z);
        assert_eq!(f.v_beta, Vec3::new(-0.0, -1.0, -0.0));
        // Wind from the right (positive beta) blows toward -y.
        assert!(vinfab(0.0, 0.1).v.y < 0.0);
        // Positive alpha: flow from below, toward +z.
        assert!(vinfab(0.1, 0.0).v.z > 0.0);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        /// The direction is a unit vector, and both derivatives are orthogonal
        /// to it (a unit vector's derivative is), with |dv/dbeta| = 1 and
        /// |dv/dalpha| = |cos beta|.
        #[test]
        fn unit_vector_and_orthogonal_derivatives(a in -10.0f64..10.0, b in -10.0f64..10.0) {
            let f = vinfab(a, b);
            prop_assert!((f.v.length() - 1.0).abs() <= 4e-16);
            prop_assert!(f.v.dot(f.v_alpha).abs() <= 4e-16);
            prop_assert!(f.v.dot(f.v_beta).abs() <= 4e-16);
            prop_assert!((f.v_beta.length() - 1.0).abs() <= 4e-16);
            prop_assert!((f.v_alpha.length() - b.pcos().abs()).abs() <= 4e-16);
        }

        /// The derivatives match central finite differences.
        #[test]
        fn derivatives_match_finite_differences(a in -3.2f64..3.2, b in -3.2f64..3.2) {
            let h = 1e-6;
            let f = vinfab(a, b);
            let da = (vinfab(a + h, b).v - vinfab(a - h, b).v) / (2.0 * h);
            let db = (vinfab(a, b + h).v - vinfab(a, b - h).v) / (2.0 * h);
            prop_assert!((da - f.v_alpha).abs().max_element() <= 1e-9, "{:?} {:?}", da, f.v_alpha);
            prop_assert!((db - f.v_beta).abs().max_element() <= 1e-9, "{:?} {:?}", db, f.v_beta);
        }

        /// Mirror symmetry: flipping beta flips the side component only.
        #[test]
        fn sideslip_sign_mirrors_y(a in -3.2f64..3.2, b in -3.2f64..3.2) {
            let p = vinfab(a, b);
            let m = vinfab(a, -b);
            prop_assert_eq!(m.v, Vec3::new(p.v.x, -p.v.y, p.v.z));
            prop_assert_eq!(m.v_alpha, p.v_alpha);
        }
    }
}
