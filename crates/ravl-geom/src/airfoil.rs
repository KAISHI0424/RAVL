//! Airfoil shape utilities, ported from AVL's `airutil.f`: leading-edge search
//! and normalization to unit chord (and, later, camber-line extraction).
//!
//! Airfoils are closed outlines given as points `(x, y)` running from the
//! trailing edge over one surface to the leading edge and back along the other,
//! splined against arc length `s` (see [`crate::spline`]).

use crate::spline::{d2val, deval, seval};

/// Result of [`lefind`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeadingEdge {
    /// Arc-length position of the leading edge (the leftmost point, `dx/ds = 0`).
    pub s: f64,
    /// False if Newton's method failed; `s` is then the leftmost data point, as in
    /// AVL (which prints "LEFIND: Leading edge not found" and carries on).
    pub found: bool,
}

/// Find the arc-length position of the leading edge: the leftmost point of the
/// splined outline, where `dx/ds = 0`. `xp` is the spline of `x(s)`.
///
/// Starts from the first data point after which `x` increases (the last point
/// if `x` never increases) and refines it with up to 20 Newton steps, stopping
/// when a step is below 1e-5 of the total arc length.
///
/// # Panics
/// If there are fewer than 2 points.
// Ported from AVL 3.52 airutil.f: LEFIND
pub fn lefind(x: &[f64], xp: &[f64], s: &[f64]) -> LeadingEdge {
    let n = x.len();
    // Fortran: DO I = 2, N; IF(X(I).GT.X(I-1)) GO TO 6; then SLE = S(I-1). If the
    // loop runs out, I = N+1 and S(I-1) is the last point.
    let start = (1..n).find(|&i| x[i] > x[i - 1]).unwrap_or(n) - 1;
    let mut sle = s[start];
    let sref = s[n - 1] - s[0];
    for _ in 0..20 {
        let res = deval(sle, x, xp, s);
        let resp = d2val(sle, x, xp, s);
        let dsle = -res / resp;
        sle += dsle;
        if dsle.abs() / sref < 1.0e-5 {
            return LeadingEdge {
                s: sle,
                found: true,
            };
        }
    }
    LeadingEdge {
        s: s[start],
        found: false,
    }
}

/// Scale an airfoil outline to unit chord with its leading edge at `x = 0`, as
/// AVL's `NORMIT`: `x`, `y` and `s` are scaled by `1 / (x_te - x_le)` and `x` is
/// shifted. The spline derivatives `xp` and `yp` do not change under this
/// scaling. Returns the leading edge's new arc-length position.
///
/// The leading edge is the spline point at `sle`; the trailing edge `x` is the
/// mean of the first and last points.
// Ported from AVL 3.52 airutil.f: NORMIT
pub fn normit(sle: f64, x: &mut [f64], xp: &[f64], y: &mut [f64], s: &mut [f64]) -> f64 {
    let n = x.len();
    let xle = seval(sle, x, xp, s);
    let xte = 0.5 * (x[0] + x[n - 1]);
    let dnorm = 1.0 / (xte - xle);
    for i in 0..n {
        x[i] = (x[i] - xle) * dnorm;
        y[i] *= dnorm;
        s[i] *= dnorm;
    }
    sle * dnorm
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spline::{scalc, segspl};
    use ravl_testdata::probe_text;

    fn same(a: &[f64], b: &[f64]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.to_bits() == q.to_bits())
    }

    /// On every airfoil file the samples use: AVL's own points, splined and
    /// searched by RAVL, give the Fortran's leading edge and normalized outline
    /// bit for bit (only `+ - * /` and `sqrt` are involved).
    #[test]
    fn matches_avl_on_every_sample_airfoil() {
        let text = probe_text("lefind_normit").unwrap();
        assert!(
            !text.contains("LEFIND:"),
            "no sample needs the LEFIND fallback"
        );
        let rows = ravl_testdata::parse_probe(&text).unwrap();
        assert_eq!(rows.len(), 24);
        for r in &rows {
            let (id, n) = (r[0] as usize, r[1] as usize);
            assert_eq!(r.len(), 4 + 5 * n, "file {id}");
            let col = |k: usize| &r[4 + k * n..4 + (k + 1) * n];
            let (mut x, mut y) = (col(0).to_vec(), col(1).to_vec());
            let mut s = scalc(&x, &y);
            let xp = segspl(&x, &s).unwrap();
            let le = lefind(&x, &xp, &s);
            assert!(le.found, "file {id}");
            assert_eq!(
                le.s.to_bits(),
                r[2].to_bits(),
                "file {id}: SLE {:e} vs {:e}",
                le.s,
                r[2]
            );
            let sle = normit(le.s, &mut x, &xp, &mut y, &mut s);
            assert_eq!(sle.to_bits(), r[3].to_bits(), "file {id}: normalized SLE");
            assert!(same(&x, col(2)), "file {id}: X");
            assert!(same(&y, col(3)), "file {id}: Y");
            assert!(same(&s, col(4)), "file {id}: S");
        }
    }

    /// An ellipse-like outline from (2, 0) round the left end at (-1, 0).
    fn ellipse(n: usize) -> (Vec<f64>, Vec<f64>) {
        let pi = std::f64::consts::PI;
        (0..n)
            .map(|i| {
                let t = 2.0 * pi * (i as f64) / ((n - 1) as f64);
                (0.5 + 1.5 * t.cos(), 0.2 * t.sin())
            })
            .unzip()
    }

    #[test]
    fn finds_the_leftmost_point_of_a_symmetric_outline() {
        let (x, y) = ellipse(41);
        let s = scalc(&x, &y);
        let xp = segspl(&x, &s).unwrap();
        let le = lefind(&x, &xp, &s);
        assert!(le.found);
        // By symmetry the leading edge is half-way round.
        assert!((le.s - 0.5 * s[40]).abs() < 1e-9 * s[40]);
        assert!((seval(le.s, &x, &xp, &s) + 1.0).abs() < 1e-6);
    }

    #[test]
    fn normalizes_to_unit_chord_with_the_leading_edge_at_zero() {
        let (mut x, mut y) = ellipse(41);
        let mut s = scalc(&x, &y);
        let xp = segspl(&x, &s).unwrap();
        let sle = lefind(&x, &xp, &s).s;
        let s_total = s[40];
        let new_sle = normit(sle, &mut x, &xp, &mut y, &mut s);
        // Trailing edge at x = 1 and leading edge at x = 0 after scaling.
        assert!((0.5 * (x[0] + x[40]) - 1.0).abs() < 1e-15);
        assert!(seval(new_sle, &x, &xp, &s).abs() < 1e-15);
        // Chord was 3, so everything shrinks by 3 (up to the spline's LE error).
        assert!((s[40] - s_total / 3.0).abs() < 1e-6);
        assert!((new_sle - sle / 3.0).abs() < 1e-6);
    }

    #[test]
    fn start_point_falls_back_to_the_last_point() {
        // x never increases: AVL's search runs out and starts from the last point.
        let x = [3.0, 2.0, 1.0];
        let s = [0.0, 1.0, 2.0];
        let xp = segspl(&x, &s).unwrap();
        let le = lefind(&x, &xp, &s);
        // A straight line has no leftmost turning point: Newton divides by zero.
        assert!(!le.found);
        assert_eq!(le.s, 2.0);
    }
}
