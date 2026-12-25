//! NACA 4-digit shapes for STL export (tasks T158, T164).
//!
//! [`crate::naca`] reproduces what AVL computes for the `NACA` keyword, quirks
//! included. This module gives the standard NACA shapes instead, for the
//! closed surfaces VOLAR exports to CFD meshers: the thickness with an open
//! (published) or closed trailing edge (T158), the standard mean line and
//! the surface points (T164).
//!
//! The half-thickness is
//! `y_t = 5 t (0.2969 sqrt(x) - 0.1260 x - 0.3516 x^2 + 0.2843 x^3 - a4 x^4)`
//! with `a4 = 0.1015` for the published sections
//! (a trailing edge 0.126 t thick) and `a4 = 0.1036` for the closed variant
//! used for watertight lofting.

use volar_math::Portable;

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

/// Height and slope of the standard NACA 4-digit mean line with maximum
/// camber `c` (0.04 for a 4412) at chord fraction `p` (0.4), at `x`:
///
/// - ahead of `p`: `z = c x (2p - x) / p^2`,
/// - from `p` on: `z = c (1 - x)(1 + x - 2p) / (1 - p)^2`
///   (= `c ((1 - 2p) + 2px - x^2) / (1 - p)^2`),
///
/// with `z(p) = c` exactly and written so that `z(1) = 0` exactly. The slope is AVL's own
/// (`ainput.f`, the same operations), 0 at `x = p`. AVL's height differs
/// ahead of `p` (see [`crate::naca`]); this is the published shape.
///
/// With `p = 0` and `c > 0` (not a real NACA section) the aft formula holds
/// everywhere, as AVL's slope does.
pub fn mean_line(c: f64, p: f64, x: f64) -> (f64, f64) {
    let slope = if x < p {
        c * 2.0 * (p - x) / (p * p)
    } else if x > p {
        c * 2.0 * (p - x) / ((1.0 - p) * (1.0 - p))
    } else {
        0.0
    };
    let z = if x < p {
        c * (x * (2.0 * p - x)) / (p * p)
    } else if x == p {
        c
    } else {
        c * ((1.0 - x) * (1.0 + x - 2.0 * p)) / ((1.0 - p) * (1.0 - p))
    };
    (z, slope)
}

/// The digits of a NACA 4-digit designation as `(c, p, t)`: maximum
/// camber, its position and thickness, as fractions of chord (2412 gives
/// 0.02, 0.4, 0.12), decoded as AVL decodes them.
pub fn naca4_digits(designation: i32) -> (f64, f64, f64) {
    let icam = designation / 1000;
    let ipos = (designation - 1000 * icam) / 100;
    let ithk = designation - 1000 * icam - 100 * ipos;
    (
        f64::from(icam) / 100.0,
        f64::from(ipos) / 10.0,
        f64::from(ithk) / 100.0,
    )
}

/// Upper and lower surface points `[x, z]` of a NACA 4-digit section at
/// mean-line station `x`: the half-thickness laid off normal to the mean
/// line (`x_u = x - y_t sin(theta)`, `z_u = z + y_t cos(theta)`, and the
/// reverse below, `theta = atan(dz/dx)`).
pub fn surface_points(designation: i32, x: f64, te: TrailingEdge) -> ([f64; 2], [f64; 2]) {
    let (c, p, t) = naca4_digits(designation);
    let (z, slope) = mean_line(c, p, x);
    let yt = half_thickness(t, x, te);
    let th = slope.patan();
    let (s, co) = th.psin_cos();
    ([x - yt * s, z + yt * co], [x + yt * s, z - yt * co])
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
