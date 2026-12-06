//! NACA 4-digit shapes for STL export (tasks T158, T164).
//!
//! [`crate::naca`] reproduces what AVL computes for the `NACA` keyword, quirks
//! included. This module gives the standard NACA shapes instead, for the
//! closed surfaces RAVL exports to CFD meshers: the thickness with an open
//! (published) or closed trailing edge.
//!
//! The half-thickness is
//! `y_t = 5 t (0.2969 sqrt(x) - 0.1260 x - 0.3516 x^2 + 0.2843 x^3 - a4 x^4)`
//! with `a4 = 0.1015` for the published sections
//! (a trailing edge 0.126 t thick) and `a4 = 0.1036` for the closed variant
//! used for watertight lofting.

/// The trailing edge of a NACA 4-digit thickness form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrailingEdge {
    /// The published sections: last coefficient -0.1015, a finite
    /// trailing-edge thickness (`y_t(1) = 0.0105 t`, total 0.021 t).
    Open,
    /// Last coefficient -0.1036: `y_t(1) = 0` exactly.
    Closed,
}

/// The published thickness polynomial divided by `5 t`, at `x`.
fn open_poly(x: f64) -> f64 {
    let x2 = x * x;
    0.29690 * x.sqrt() - 0.12600 * x - 0.35160 * x2 + 0.28430 * (x2 * x) - 0.10150 * (x2 * x2)
}

/// Half-thickness `y_t` of a NACA 4-digit section of thickness ratio `t`
/// (0.12 for a 12 % section) at chord fraction `x` in `0..=1`.
///
/// The closed form is computed as the open one minus `y_t(1) x^4`, which is
/// the -0.1036 coefficient (0.1015 + 0.0021) but gives exactly 0 at `x = 1`
/// in floating point.
pub fn half_thickness(t: f64, x: f64, te: TrailingEdge) -> f64 {
    let poly = match te {
        TrailingEdge::Open => open_poly(x),
        TrailingEdge::Closed => {
            let x2 = x * x;
            open_poly(x) - open_poly(1.0) * (x2 * x2)
        }
    };
    5.0 * t * poly
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_trailing_edge_is_exactly_zero() {
        for t in [0.06, 0.12, 0.21, 1.0] {
            assert_eq!(half_thickness(t, 1.0, TrailingEdge::Closed), 0.0);
            let open = half_thickness(t, 1.0, TrailingEdge::Open);
            assert!((open - 0.0105 * t).abs() < 1e-15 * t.max(1.0), "{open}");
        }
    }
}
