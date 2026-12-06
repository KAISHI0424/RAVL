//! Cubic splines through 2D curves, as AVL uses them for airfoil camber lines.
//!
//! A spline here is the derivative array `xs = dx/ds` at each point of `x(s)`;
//! together with `x` and `s` it defines a piecewise-cubic (Hermite) curve.
//! These are line-by-line ports of Drela's `spline.f`, so RAVL's airfoil
//! geometry matches AVL's to the last digits.

use std::fmt;

/// End condition of a spline (AVL's `XS1`/`XS2` argument of `SPLIND`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SplineEnd {
    /// Zero second derivative (a "natural" end; AVL's `999.0`).
    ZeroSecond,
    /// Zero third derivative (AVL's `-999.0`).
    ZeroThird,
    /// Given first derivative `dx/ds`.
    Slope(f64),
}

impl SplineEnd {
    /// The end condition AVL means by the number `v`: `999` and `-999` are the
    /// special values, anything else is a slope.
    pub fn from_avl(v: f64) -> Self {
        if v == 999.0 {
            SplineEnd::ZeroSecond
        } else if v == -999.0 {
            SplineEnd::ZeroThird
        } else {
            SplineEnd::Slope(v)
        }
    }
}

/// A spline input AVL would stop on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplineError {
    /// Fewer than 2 points (or a segment of [`segspl`] with fewer than 2 points).
    TooFewPoints,
    /// `x` and `s` have different lengths.
    LengthMismatch,
    /// The first two `s` values are equal (AVL: "First input point duplicated").
    FirstPointDuplicated,
    /// The last two `s` values are equal (AVL: "Last input point duplicated").
    LastPointDuplicated,
}

impl fmt::Display for SplineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            SplineError::TooFewPoints => "a spline needs at least 2 points",
            SplineError::LengthMismatch => "x and s have different lengths",
            SplineError::FirstPointDuplicated => "first input point duplicated",
            SplineError::LastPointDuplicated => "last input point duplicated",
        })
    }
}

impl std::error::Error for SplineError {}

/// Arc length along the polyline `(x, y)`, starting at 0.
///
/// # Panics
/// If `x` and `y` have different lengths.
// Ported from AVL 3.52 spline.f: SCALC
pub fn scalc(x: &[f64], y: &[f64]) -> Vec<f64> {
    assert_eq!(x.len(), y.len(), "x and y must have the same length");
    let mut s = Vec::with_capacity(x.len());
    if x.is_empty() {
        return s;
    }
    s.push(0.0);
    for i in 1..x.len() {
        let step = ((x[i] - x[i - 1]).powi(2) + (y[i] - y[i - 1]).powi(2)).sqrt();
        s.push(s[i - 1] + step);
    }
    s
}

/// Spline derivatives `dx/ds` with the given end conditions.
///
/// With 2 points and zero third derivative at both ends, AVL uses a zero second
/// derivative at the right end instead (a straight line); so does this function.
/// AVL stops above 1000 points; RAVL has no limit.
// Ported from AVL 3.52 spline.f: SPLIND
pub fn splind(
    x: &[f64],
    s: &[f64],
    end1: SplineEnd,
    end2: SplineEnd,
) -> Result<Vec<f64>, SplineError> {
    let n = x.len();
    if s.len() != n {
        return Err(SplineError::LengthMismatch);
    }
    if n < 2 {
        return Err(SplineError::TooFewPoints);
    }
    let mut a = vec![0.0; n];
    let mut b = vec![0.0; n];
    let mut c = vec![0.0; n];
    let mut xs = vec![0.0; n];

    for i in 1..n - 1 {
        let dsm = s[i] - s[i - 1];
        let dsp = s[i + 1] - s[i];
        b[i] = dsp;
        a[i] = 2.0 * (dsm + dsp);
        c[i] = dsm;
        xs[i] = 3.0 * ((x[i + 1] - x[i]) * dsm / dsp + (x[i] - x[i - 1]) * dsp / dsm);
    }

    // Left end.
    match end1 {
        SplineEnd::ZeroSecond => {
            a[0] = 2.0;
            c[0] = 1.0;
            xs[0] = 3.0 * (x[1] - x[0]) / (s[1] - s[0]);
        }
        SplineEnd::ZeroThird => {
            a[0] = 1.0;
            c[0] = 1.0;
            xs[0] = 2.0 * (x[1] - x[0]) / (s[1] - s[0]);
        }
        SplineEnd::Slope(d) => {
            a[0] = 1.0;
            c[0] = 0.0;
            xs[0] = d;
        }
    }

    // Right end.
    let zero_second_right = |a: &mut [f64], b: &mut [f64], xs: &mut [f64]| {
        b[n - 1] = 1.0;
        a[n - 1] = 2.0;
        xs[n - 1] = 3.0 * (x[n - 1] - x[n - 2]) / (s[n - 1] - s[n - 2]);
    };
    match end2 {
        SplineEnd::ZeroSecond => zero_second_right(&mut a, &mut b, &mut xs),
        SplineEnd::ZeroThird => {
            b[n - 1] = 1.0;
            a[n - 1] = 1.0;
            xs[n - 1] = 2.0 * (x[n - 1] - x[n - 2]) / (s[n - 1] - s[n - 2]);
        }
        SplineEnd::Slope(d) => {
            a[n - 1] = 1.0;
            b[n - 1] = 0.0;
            xs[n - 1] = d;
        }
    }

    // Two points cannot have a zero third derivative at both ends.
    if n == 2 && end1 == SplineEnd::ZeroThird && end2 == SplineEnd::ZeroThird {
        zero_second_right(&mut a, &mut b, &mut xs);
    }

    trisol(&mut a, &b, &mut c, &mut xs);
    Ok(xs)
}

/// Spline `x(s)` like [`splind`] with zero third derivatives at the ends, but
/// broken into separate splines at segment joints, which are marked by two
/// successive equal `s` values. The slope may jump at a joint (a corner).
// Ported from AVL 3.52 spline.f: SEGSPL
pub fn segspl(x: &[f64], s: &[f64]) -> Result<Vec<f64>, SplineError> {
    let n = x.len();
    if s.len() != n {
        return Err(SplineError::LengthMismatch);
    }
    if n < 2 {
        return Err(SplineError::TooFewPoints);
    }
    if s[0] == s[1] {
        return Err(SplineError::FirstPointDuplicated);
    }
    if s[n - 1] == s[n - 2] {
        return Err(SplineError::LastPointDuplicated);
    }
    let mut xs = vec![0.0; n];
    let mut seg0 = 0;
    // Fortran ISEG = 2 .. N-2 (1-based), comparing S(ISEG) and S(ISEG+1).
    for iseg in 1..n.saturating_sub(2) {
        if s[iseg] == s[iseg + 1] {
            let part = splind(
                &x[seg0..=iseg],
                &s[seg0..=iseg],
                SplineEnd::ZeroThird,
                SplineEnd::ZeroThird,
            )?;
            xs[seg0..=iseg].copy_from_slice(&part);
            seg0 = iseg + 1;
        }
    }
    let part = splind(
        &x[seg0..],
        &s[seg0..],
        SplineEnd::ZeroThird,
        SplineEnd::ZeroThird,
    )?;
    xs[seg0..].copy_from_slice(&part);
    Ok(xs)
}

/// Solve the tridiagonal system with diagonal `a`, sub-diagonal `b`, super-
/// diagonal `c` and right-hand side `d` (replaced by the solution). `a` and `c`
/// are overwritten, as in AVL.
// Ported from AVL 3.52 spline.f: TRISOL
fn trisol(a: &mut [f64], b: &[f64], c: &mut [f64], d: &mut [f64]) {
    let kk = a.len();
    for k in 1..kk {
        let km = k - 1;
        c[km] /= a[km];
        d[km] /= a[km];
        a[k] -= b[k] * c[km];
        d[k] -= b[k] * d[km];
    }
    d[kk - 1] /= a[kk - 1];
    for k in (0..kk - 1).rev() {
        d[k] -= c[k] * d[k + 1];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ravl_testdata::probe_rows;

    /// The operations are the same as the Fortran's, in the same order, and use
    /// only `+ - * /` and `sqrt` (correctly rounded everywhere), so the results
    /// must be bit-for-bit identical on every system.
    fn close(got: f64, want: f64) -> bool {
        got.to_bits() == want.to_bits()
    }

    fn check(got: &[f64], want: &[f64], what: &str) {
        assert_eq!(got.len(), want.len(), "{what}");
        for (k, (g, w)) in got.iter().zip(want).enumerate() {
            assert!(close(*g, *w), "{what}[{k}]: {g:e} vs Fortran {w:e}");
        }
    }

    #[test]
    fn matches_avl_on_every_probe_row() {
        let rows = probe_rows("spline_build").unwrap();
        assert_eq!(rows.len(), 35);
        let mut kinds = [0; 3];
        for (i, r) in rows.iter().enumerate() {
            let (kind, n) = (r[0] as usize, r[1] as usize);
            assert_eq!(r.len(), 4 + 3 * n, "row {i}");
            let (p, q, out) = (&r[4..4 + n], &r[4 + n..4 + 2 * n], &r[4 + 2 * n..]);
            let what = format!("row {i} (kind {kind}, N = {n}, ends {} {})", r[2], r[3]);
            match kind {
                1 => {
                    let ends = (SplineEnd::from_avl(r[2]), SplineEnd::from_avl(r[3]));
                    check(&splind(q, p, ends.0, ends.1).unwrap(), out, &what);
                }
                2 => check(&segspl(q, p).unwrap(), out, &what),
                3 => check(&scalc(p, q), out, &what),
                _ => panic!("unknown kind {kind}"),
            }
            kinds[kind - 1] += 1;
        }
        assert_eq!(kinds, [29, 4, 2]);
    }

    /// Evaluate the Hermite cubic of a spline between points `i` and `i + 1`.
    fn hermite(x: &[f64], xs: &[f64], s: &[f64], i: usize, ss: f64) -> f64 {
        let ds = s[i + 1] - s[i];
        let t = (ss - s[i]) / ds;
        let (h00, h10) = (
            2.0 * t.powi(3) - 3.0 * t * t + 1.0,
            t.powi(3) - 2.0 * t * t + t,
        );
        let (h01, h11) = (-2.0 * t.powi(3) + 3.0 * t * t, t.powi(3) - t * t);
        h00 * x[i] + h10 * ds * xs[i] + h01 * x[i + 1] + h11 * ds * xs[i + 1]
    }

    #[test]
    fn reproduces_a_cubic_exactly_with_its_end_slopes() {
        // A cubic spline with the true end slopes reproduces a cubic.
        let f = |s: f64| 0.5 * s.powi(3) - s * s + 2.0 * s - 1.0;
        let df = |s: f64| 1.5 * s * s - 2.0 * s + 2.0;
        let s = [0.0, 0.4, 1.1, 1.5, 2.6, 3.0];
        let x: Vec<f64> = s.iter().map(|&t| f(t)).collect();
        let xs = splind(&x, &s, SplineEnd::Slope(df(0.0)), SplineEnd::Slope(df(3.0))).unwrap();
        for (k, &t) in s.iter().enumerate() {
            assert!((xs[k] - df(t)).abs() < 1e-12, "slope at {t}");
        }
        assert!((hermite(&x, &xs, &s, 2, 1.3) - f(1.3)).abs() < 1e-12);
    }

    #[test]
    fn zero_third_derivative_reproduces_a_parabola() {
        let s = [0.0, 1.0, 2.5, 3.0];
        let x: Vec<f64> = s.iter().map(|t| 2.0 * t * t - t).collect();
        let xs = splind(&x, &s, SplineEnd::ZeroThird, SplineEnd::ZeroThird).unwrap();
        for (k, t) in s.iter().enumerate() {
            assert!((xs[k] - (4.0 * t - 1.0)).abs() < 1e-12);
        }
    }

    #[test]
    fn two_points_give_a_straight_line() {
        for (e1, e2) in [
            (SplineEnd::ZeroThird, SplineEnd::ZeroThird),
            (SplineEnd::ZeroSecond, SplineEnd::ZeroSecond),
            (SplineEnd::ZeroThird, SplineEnd::ZeroSecond),
        ] {
            let xs = splind(&[1.0, 3.0], &[0.0, 1.0], e1, e2).unwrap();
            assert_eq!(xs, [2.0, 2.0], "{e1:?} {e2:?}");
        }
    }

    #[test]
    fn segments_break_at_duplicated_s() {
        let s = [0.0, 1.0, 2.0, 2.0, 3.0, 4.5];
        let x = [1.0, 2.0, 0.0, 0.0, 1.0, -1.0];
        let xs = segspl(&x, &s).unwrap();
        // Each segment is splined on its own.
        let left = splind(&x[..3], &s[..3], SplineEnd::ZeroThird, SplineEnd::ZeroThird).unwrap();
        let right = splind(&x[3..], &s[3..], SplineEnd::ZeroThird, SplineEnd::ZeroThird).unwrap();
        assert_eq!(&xs[..3], &left[..]);
        assert_eq!(&xs[3..], &right[..]);
        // Without joints, SEGSPL is SPLIND with zero third derivatives.
        let s1 = [0.0, 1.0, 3.0, 4.0];
        let x1 = [0.0, 1.0, -1.0, 2.0];
        let whole = splind(&x1, &s1, SplineEnd::ZeroThird, SplineEnd::ZeroThird).unwrap();
        assert_eq!(segspl(&x1, &s1).unwrap(), whole);
    }

    #[test]
    fn inputs_avl_stops_on_are_errors() {
        assert_eq!(
            segspl(&[1.0, 2.0, 3.0], &[0.0, 0.0, 1.0]),
            Err(SplineError::FirstPointDuplicated)
        );
        assert_eq!(
            segspl(&[1.0, 2.0, 3.0], &[0.0, 1.0, 1.0]),
            Err(SplineError::LastPointDuplicated)
        );
        assert_eq!(segspl(&[1.0], &[0.0]), Err(SplineError::TooFewPoints));
        assert_eq!(
            splind(&[1.0], &[0.0], SplineEnd::ZeroSecond, SplineEnd::ZeroSecond),
            Err(SplineError::TooFewPoints)
        );
        assert_eq!(
            splind(
                &[1.0, 2.0],
                &[0.0],
                SplineEnd::ZeroSecond,
                SplineEnd::ZeroSecond
            ),
            Err(SplineError::LengthMismatch)
        );
        // A triple point leaves a one-point segment.
        let s = [0.0, 1.0, 1.0, 1.0, 2.0];
        assert_eq!(segspl(&[0.0; 5], &s), Err(SplineError::TooFewPoints));
    }

    #[test]
    fn arc_length_of_simple_shapes() {
        assert!(scalc(&[], &[]).is_empty());
        assert_eq!(scalc(&[0.0], &[0.0]), [0.0]);
        assert_eq!(scalc(&[0.0, 3.0, 3.0], &[0.0, 4.0, 4.0]), [0.0, 5.0, 5.0]);
    }

    #[test]
    fn end_condition_codes() {
        assert_eq!(SplineEnd::from_avl(999.0), SplineEnd::ZeroSecond);
        assert_eq!(SplineEnd::from_avl(-999.0), SplineEnd::ZeroThird);
        assert_eq!(SplineEnd::from_avl(0.25), SplineEnd::Slope(0.25));
    }
}
