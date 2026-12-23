//! T225: properties of `spacer` (AVL's SPACER). Its values are checked
//! against the Fortran in `spacing` probe tests; these are the invariants,
//! including the end point that AVL's truncated pi (3.1415926535) moves.

use proptest::prelude::*;
use volar_geom::spacing::spacer;

/// 1 - cos(PI / 2) with AVL's pi: the shortfall of a full sine part.
fn sine_shortfall() -> f64 {
    #[allow(clippy::approx_constant)]
    let pi = 3.1415926535f64;
    (0.5 * pi).cos()
}

/// The weights SPACER gives the equal, cosine and sine parts.
fn weights(p: f64) -> (f64, f64, f64) {
    let a = p.abs();
    match a.trunc() as i64 {
        1 => (0.0, 2.0 - a, a - 1.0),
        2 | 3 => (a - 2.0, 0.0, 3.0 - a),
        _ => (1.0 - a, a, 0.0),
    }
}

#[test]
fn the_shortfall_is_4_5e_minus_11() {
    let s = sine_shortfall();
    assert!(s > 4.4e-11 && s < 4.6e-11, "{s:e}");
    // A pure positive sine spacing ends there; the negative one at 1.
    assert_eq!(spacer(5, 2.0)[4], 1.0 - s);
    assert_eq!(spacer(5, -2.0)[4], 1.0);
    // Cosine and equal end exactly at 1.
    assert_eq!(spacer(5, 1.0)[4], 1.0);
    assert_eq!(spacer(5, 0.0)[4], 1.0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(500))]

    /// n points, the first exactly 0, the last 1 less the sine part's
    /// shortfall (positive pspace only), to a few ulps.
    #[test]
    fn ends(n in 2usize..600, p in -3.0f64..3.0) {
        let x = spacer(n, p);
        prop_assert_eq!(x.len(), n);
        prop_assert_eq!(x[0], 0.0);
        let (_, _, psin) = weights(p);
        let want = if p > 0.0 { 1.0 - psin * sine_shortfall() } else { 1.0 };
        prop_assert!((x[n - 1] - want).abs() <= 4.0 * f64::EPSILON, "{} vs {}", x[n - 1], want);
    }

    /// Never decreasing for |pspace| <= 3 (all three weights are >= 0).
    #[test]
    fn monotone(n in 2usize..600, p in -3.0f64..3.0) {
        let x = spacer(n, p);
        prop_assert!(x.windows(2).all(|w| w[1] >= w[0]));
    }

    /// pspace and -pspace are mirror images: x(-p)[k] = 1 - x(p)[n-1-k], to
    /// 1e-10 (the truncated pi again).
    #[test]
    fn negative_mirrors_positive(n in 2usize..600, p in 0.0f64..3.0) {
        let (a, b) = (spacer(n, p), spacer(n, -p));
        for k in 0..n {
            prop_assert!((b[k] - (1.0 - a[n - 1 - k])).abs() <= 1e-10, "k {}: {} vs {}", k, b[k], 1.0 - a[n - 1 - k]);
        }
    }

    /// Equal and cosine spacing (|pspace| <= 1, no sine part) are symmetric
    /// about the middle, to 1e-10.
    #[test]
    fn symmetric_without_sine(n in 2usize..600, p in -1.0f64..1.0) {
        let x = spacer(n, p);
        for k in 0..n {
            prop_assert!((x[k] + x[n - 1 - k] - 1.0).abs() <= 1e-10);
        }
    }

    /// Any pspace is the blend of the pure spacings with SPACER's weights,
    /// including |pspace| >= 4, which falls through to the equal/cosine
    /// formula (weights 1 - |p| and |p|).
    #[test]
    fn blend_of_pure_spacings(n in 2usize..200, p in -6.0f64..6.0) {
        let (pe, pc, ps) = weights(p);
        let x = spacer(n, p);
        let (eq, cos) = (spacer(n, 0.0), spacer(n, 1.0));
        let sine = spacer(n, if p >= 0.0 { 2.0 } else { -2.0 });
        for k in 0..n {
            let want = pe * eq[k] + pc * cos[k] + ps * sine[k];
            let tol = 1e-12 * (pe.abs() + pc.abs() + ps.abs()).max(1.0);
            prop_assert!((x[k] - want).abs() <= tol, "k {}: {} vs {}", k, x[k], want);
        }
    }
}
