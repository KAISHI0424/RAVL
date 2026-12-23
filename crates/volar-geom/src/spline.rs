//! Cubic splines through 2D curves, as AVL uses them for airfoil camber lines.
//!
//! A spline here is the derivative array `xs = dx/ds` at each point of `x(s)`;
//! together with `x` and `s` it defines a piecewise-cubic (Hermite) curve.
//! These are line-by-line ports of Drela's `spline.f`, so VOLAR's airfoil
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
/// AVL stops above 1000 points; VOLAR has no limit.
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

/// Index `i` (1 or more) of the spline interval `s[i-1]..s[i]` used for `ss`,
/// found by AVL's bisection. Points outside the spline use the end intervals.
/// At a duplicated `s` (a segment joint) AVL's search picks the interval after
/// the joint; this does the same.
fn interval(ss: f64, s: &[f64]) -> usize {
    assert!(s.len() >= 2, "a spline needs at least 2 points");
    let mut ilow = 0;
    let mut i = s.len() - 1;
    while i - ilow > 1 {
        let imid = (i + ilow) / 2;
        if ss < s[imid] {
            i = imid;
        } else {
            ilow = imid;
        }
    }
    i
}

/// The interval data AVL computes before evaluating: `(i, ds, t, cx1, cx2)`.
fn local(ss: f64, x: &[f64], xs: &[f64], s: &[f64]) -> (usize, f64, f64, f64, f64) {
    let i = interval(ss, s);
    let ds = s[i] - s[i - 1];
    let t = (ss - s[i - 1]) / ds;
    let cx1 = ds * xs[i - 1] - x[i] + x[i - 1];
    let cx2 = ds * xs[i] - x[i] + x[i - 1];
    (i, ds, t, cx1, cx2)
}

/// Value of the spline `x(s)` at `ss` (`xs` from [`splind`] or [`segspl`]).
///
/// # Panics
/// If the spline has fewer than 2 points.
// Ported from AVL 3.52 spline.f: SEVAL
pub fn seval(ss: f64, x: &[f64], xs: &[f64], s: &[f64]) -> f64 {
    let (i, _, t, cx1, cx2) = local(ss, x, xs, s);
    t * x[i] + (1.0 - t) * x[i - 1] + (t - t * t) * ((1.0 - t) * cx1 - t * cx2)
}

/// First derivative `dx/ds` of the spline at `ss`.
///
/// # Panics
/// If the spline has fewer than 2 points.
// Ported from AVL 3.52 spline.f: DEVAL
pub fn deval(ss: f64, x: &[f64], xs: &[f64], s: &[f64]) -> f64 {
    let (i, ds, t, cx1, cx2) = local(ss, x, xs, s);
    let d = x[i] - x[i - 1] + (1.0 - 4.0 * t + 3.0 * t * t) * cx1 + t * (3.0 * t - 2.0) * cx2;
    d / ds
}

/// Second derivative `d2x/ds2` of the spline at `ss`.
///
/// # Panics
/// If the spline has fewer than 2 points.
// Ported from AVL 3.52 spline.f: D2VAL
pub fn d2val(ss: f64, x: &[f64], xs: &[f64], s: &[f64]) -> f64 {
    let (_, ds, t, cx1, cx2) = local(ss, x, xs, s);
    let d = (6.0 * t - 4.0) * cx1 + (6.0 * t - 2.0) * cx2;
    d / ds.powi(2)
}

/// Result of [`sinvrt`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inversion {
    /// The `s` reached (the last Newton iterate, even if it did not converge).
    pub s: f64,
    /// False if 10 Newton steps were not enough (AVL then prints "SINVRT: spline
    /// inversion failed" and carries on with the last iterate).
    pub converged: bool,
}

/// Solve `x(s) = xi` for `s` by Newton's method from the guess `si`, as AVL's
/// `SINVRT`. Stops when a step is below 1e-5 of the spline's `s` range, or after
/// 10 steps. `x(s)` may have several solutions, so the guess picks one.
///
/// # Panics
/// If the spline has fewer than 2 points.
// Ported from AVL 3.52 spline.f: SINVRT
pub fn sinvrt(si: f64, xi: f64, x: &[f64], xs: &[f64], s: &[f64]) -> Inversion {
    let n = s.len();
    let mut si = si;
    for _ in 0..10 {
        let res = seval(si, x, xs, s) - xi;
        let resp = deval(si, x, xs, s);
        let ds = -res / resp;
        si += ds;
        if (ds / (s[n - 1] - s[0])).abs() < 1.0e-5 {
            return Inversion {
                s: si,
                converged: true,
            };
        }
    }
    Inversion {
        s: si,
        converged: false,
    }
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
    use volar_testdata::probe_rows;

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

    /// SEVAL, DEVAL, D2VAL and SINVRT on the Fortran's own splines: every value
    /// bit-for-bit identical (only `+ - * /`), and SINVRT fails exactly where the
    /// Fortran printed its "inversion failed" message.
    #[test]
    fn evaluation_matches_avl_on_every_probe_row() {
        let text = volar_testdata::probe_text("spline_eval").unwrap();
        let mut splines = std::collections::BTreeMap::new();
        let (mut evals, mut inversions, mut failures) = (0, 0, 0);
        let mut failed_next = false;
        for line in text.lines() {
            if line.contains("SINVRT: spline inversion failed") {
                failed_next = true;
                continue;
            }
            let r = match volar_testdata::parse_probe(line).unwrap().pop() {
                Some(r) => r,
                None => continue,
            };
            let id = r[1] as usize;
            match r[0] as usize {
                0 => {
                    let n = r[2] as usize;
                    let a = &r[3..];
                    let sp = (a[..n].to_vec(), a[n..2 * n].to_vec(), a[2 * n..].to_vec());
                    assert_eq!(sp.2.len(), n);
                    splines.insert(id, sp);
                }
                1 => {
                    let (s, x, xs) = &splines[&id];
                    let ss = r[2];
                    let what = format!("spline {id} at {ss:e}");
                    assert!(close(seval(ss, x, xs, s), r[3]), "SEVAL {what}");
                    assert!(close(deval(ss, x, xs, s), r[4]), "DEVAL {what}");
                    assert!(close(d2val(ss, x, xs, s), r[5]), "D2VAL {what}");
                    evals += 1;
                }
                2 => {
                    let (s, x, xs) = &splines[&id];
                    let inv = sinvrt(r[2], r[3], x, xs, s);
                    let what = format!("SINVRT from {:e} to x = {:e}", r[2], r[3]);
                    assert!(close(inv.s, r[4]), "{what}: {:e} vs {:e}", inv.s, r[4]);
                    assert_eq!(inv.converged, !failed_next, "{what}");
                    failures += usize::from(failed_next);
                    failed_next = false;
                    inversions += 1;
                }
                k => panic!("unknown kind {k}"),
            }
        }
        assert_eq!(
            (splines.len(), evals, inversions, failures),
            (4, 226, 72, 6)
        );
    }

    #[test]
    fn evaluation_of_a_known_cubic() {
        let f = |s: f64| 0.5 * s.powi(3) - s * s + 2.0 * s - 1.0;
        let df = |s: f64| 1.5 * s * s - 2.0 * s + 2.0;
        let d2f = |s: f64| 3.0 * s - 2.0;
        let s = [0.0, 0.4, 1.1, 1.5, 2.6, 3.0];
        let x: Vec<f64> = s.iter().map(|&t| f(t)).collect();
        let xs = splind(&x, &s, SplineEnd::Slope(df(0.0)), SplineEnd::Slope(df(3.0))).unwrap();
        for t in [0.0, 0.2, 0.4, 1.3, 2.0, 2.99, 3.0] {
            assert!((seval(t, &x, &xs, &s) - f(t)).abs() < 1e-12, "x at {t}");
            assert!((deval(t, &x, &xs, &s) - df(t)).abs() < 1e-11, "dx at {t}");
            assert!((d2val(t, &x, &xs, &s) - d2f(t)).abs() < 1e-10, "d2x at {t}");
        }
        // Newton finds where the monotonic cubic equals 1.
        let inv = sinvrt(1.0, 1.0, &x, &xs, &s);
        assert!(inv.converged);
        assert!((f(inv.s) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn nodes_return_the_data_exactly() {
        let s = [0.0, 0.7, 1.0, 2.2];
        let x = [3.0, -1.0, 0.5, 4.0];
        let xs = splind(&x, &s, SplineEnd::ZeroSecond, SplineEnd::ZeroSecond).unwrap();
        for k in 0..4 {
            assert_eq!(seval(s[k], &x, &xs, &s), x[k]);
        }
    }

    #[test]
    fn joints_use_the_interval_after_them() {
        // At a duplicated s, the bisection lands in the following segment.
        let s = [0.0, 1.0, 1.0, 2.0];
        assert_eq!(interval(1.0, &s), 3);
        assert_eq!(interval(0.5, &s), 1);
        assert_eq!(interval(-1.0, &s), 1);
        assert_eq!(interval(9.0, &s), 3);
    }

    #[test]
    fn end_condition_codes() {
        assert_eq!(SplineEnd::from_avl(999.0), SplineEnd::ZeroSecond);
        assert_eq!(SplineEnd::from_avl(-999.0), SplineEnd::ZeroThird);
        assert_eq!(SplineEnd::from_avl(0.25), SplineEnd::Slope(0.25));
    }
}

#[cfg(test)]
mod trisol_tests {
    use super::trisol;

    /// Row k of the system: b[k] x[k-1] + a[k] x[k] + c[k] x[k+1] = d[k].
    fn residual(a: &[f64], b: &[f64], c: &[f64], x: &[f64], d: &[f64]) -> f64 {
        let n = a.len();
        (0..n)
            .map(|k| {
                let mut r = a[k] * x[k] - d[k];
                if k > 0 {
                    r += b[k] * x[k - 1];
                }
                if k + 1 < n {
                    r += c[k] * x[k + 1];
                }
                r.abs()
            })
            .fold(0.0, f64::max)
    }

    /// T1875: TRISOL on a known 4x4 system gives its exact answer.
    #[test]
    fn trisol_solves_a_known_system() {
        // [2 1 0 0; 1 2 1 0; 0 1 2 1; 0 0 1 2] x = [5 10 15 20]: x = (0, 5, 0, 10),
        // every step exact in binary.
        let mut a = vec![2.0; 4];
        let b = vec![0.0, 1.0, 1.0, 1.0];
        let mut c = vec![1.0, 1.0, 1.0, 0.0];
        let mut d = vec![5.0, 10.0, 15.0, 20.0];
        trisol(&mut a, &b, &mut c, &mut d);
        assert_eq!(d, [0.0, 5.0, 0.0, 10.0]);
    }

    /// T1875: random diagonally dominant systems of 1 to 60 rows solve to a
    /// residual within 1e-12 of the right-hand side's size.
    #[test]
    fn trisol_solves_random_dominant_systems() {
        let mut s: u64 = 99;
        let mut rnd = || {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (s >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
        };
        for n in 1..=60 {
            let b: Vec<f64> = (0..n).map(|k| if k == 0 { 0.0 } else { rnd() }).collect();
            let c0: Vec<f64> = (0..n)
                .map(|k| if k + 1 == n { 0.0 } else { rnd() })
                .collect();
            let a0: Vec<f64> = (0..n)
                .map(|k| 2.5 + rnd() + b[k].abs() + c0[k].abs())
                .collect();
            let d0: Vec<f64> = (0..n).map(|_| 10.0 * rnd()).collect();
            let (mut a, mut c, mut x) = (a0.clone(), c0.clone(), d0.clone());
            trisol(&mut a, &b, &mut c, &mut x);
            let size = d0.iter().fold(1.0f64, |m, v| m.max(v.abs()));
            let r = residual(&a0, &b, &c0, &x, &d0);
            assert!(r <= 1e-12 * size, "n {n}: residual {r:e}");
        }
    }
}
