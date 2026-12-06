//! NACA 4-digit shapes for STL (T158): the open thickness form matches the
//! published NACA 0012 ordinates, the closed variant ends at exactly zero
//! and differs from the open one only by the x^4 term, and both agree with
//! the thickness AVL computes.

use proptest::prelude::*;
use ravl_geom::naca::naca4;
use ravl_geom::naca_shape::{TrailingEdge, half_thickness};

/// NACA 0012 ordinates (x, y in percent chord, 4 decimals), from the
/// "NACA Profile 0012" table of Public Domain Aeronautical Software's
/// Appendix I profiles (https://www.pdas.com/profiles.html), which
/// tabulates the published 4-digit thickness form.
const NACA_0012: [(f64, f64); 26] = [
    (0.0, 0.0),
    (0.5, 1.2213),
    (0.75, 1.4849),
    (1.25, 1.8939),
    (2.5, 2.6147),
    (5.0, 3.5547),
    (7.5, 4.1999),
    (10.0, 4.6828),
    (15.0, 5.3452),
    (20.0, 5.7375),
    (25.0, 5.9412),
    (30.0, 6.0017),
    (35.0, 5.9486),
    (40.0, 5.8030),
    (45.0, 5.5807),
    (50.0, 5.2940),
    (55.0, 4.9524),
    (60.0, 4.5634),
    (65.0, 4.1325),
    (70.0, 3.6639),
    (75.0, 3.1603),
    (80.0, 2.6231),
    (85.0, 2.0526),
    (90.0, 1.4477),
    (95.0, 0.8066),
    (100.0, 0.1260),
];

#[test]
fn open_form_matches_published_naca_0012() {
    for (x, y) in NACA_0012 {
        let mine = half_thickness(0.12, x / 100.0, TrailingEdge::Open);
        // The table is rounded to 0.0001 % chord = 1e-6 chord.
        assert!(
            (mine - y / 100.0).abs() <= 1e-6,
            "x {x}%: {mine:.8} vs {:.8}",
            y / 100.0
        );
    }
}

#[test]
fn closed_form_ends_at_zero_and_uses_minus_0_1036() {
    for t in [0.01, 0.06, 0.09, 0.12, 0.15, 0.18, 0.21, 0.3] {
        assert_eq!(half_thickness(t, 1.0, TrailingEdge::Closed), 0.0, "t {t}");
        assert_eq!(half_thickness(t, 0.0, TrailingEdge::Closed), 0.0);
        assert_eq!(half_thickness(t, 0.0, TrailingEdge::Open), 0.0);
        for i in 0..=1000 {
            let x = f64::from(i) / 1000.0;
            let x2 = x * x;
            let literal = 5.0
                * t
                * (0.2969 * x.sqrt() - 0.1260 * x - 0.3516 * x2 + 0.2843 * x2 * x
                    - 0.1036 * x2 * x2);
            let mine = half_thickness(t, x, TrailingEdge::Closed);
            // Rounding of the two operation orders (terms up to ~0.3 * 5t).
            assert!(
                (mine - literal).abs() <= 1e-15 * t,
                "t {t} x {x}: {mine:e} {literal:e}"
            );
        }
    }
    // The closed 0012 ends 0.126 % thinner than the published one.
    let d = half_thickness(0.12, 1.0, TrailingEdge::Open)
        - half_thickness(0.12, 1.0, TrailingEdge::Closed);
    assert!((d - 0.00126).abs() < 1e-15);
}

#[test]
fn open_form_is_half_of_avls_thickness() {
    for des in [12, 6, 9, 15, 21, 2412, 4415, 6409] {
        let t = f64::from(des % 100) / 100.0;
        let s = naca4(des, [0.0, 1.0]);
        for i in 0..s.thickness.len() {
            // AVL's TASEC is the full thickness at its stations (x before
            // NRMLIZ, which leaves [0, 1] unchanged here).
            let x = f64::from(i as u32) / 49.0;
            let mine = 2.0 * half_thickness(t, x, TrailingEdge::Open);
            assert!(
                (mine - s.thickness[i]).abs() <= 1e-15,
                "NACA {des:04} station {i}: {mine:e} vs {:e}",
                s.thickness[i]
            );
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    /// Closed = open - y_t(1) x^4: never thicker, the gap grows as x^4.
    #[test]
    fn closed_differs_by_the_x4_term(t in 0.0f64..0.4, x in 0.0f64..=1.0) {
        let open = half_thickness(t, x, TrailingEdge::Open);
        let closed = half_thickness(t, x, TrailingEdge::Closed);
        prop_assert!(closed <= open);
        let want = 5.0 * t * 0.0021 * x.powi(4);
        prop_assert!(((open - closed) - want).abs() <= 1e-15 * t, "{} vs {}", open - closed, want);
    }

    /// Thickness scales linearly with t.
    #[test]
    fn linear_in_thickness_ratio(t in 0.0f64..0.4, k in 0.0f64..4.0, x in 0.0f64..=1.0) {
        for te in [TrailingEdge::Open, TrailingEdge::Closed] {
            let a = half_thickness(k * t, x, te);
            let b = k * half_thickness(t, x, te);
            prop_assert!((a - b).abs() <= 1e-15 * (1.0 + b.abs()));
        }
    }

    /// Positive inside the chord, for both forms.
    #[test]
    fn positive_inside(t in 0.001f64..0.4, x in 1e-9f64..0.999_999) {
        prop_assert!(half_thickness(t, x, TrailingEdge::Open) > 0.0);
        prop_assert!(half_thickness(t, x, TrailingEdge::Closed) > 0.0);
    }
}
