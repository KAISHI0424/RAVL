//! One-dimensional interpolation helpers from AVL's `sgutil.f`.

/// Interpolate `y(x)` at `xx` with Akima's local cubic, as AVL's `AKIMA`.
/// Returns `(y, dy/dx)`.
///
/// `x` must be in ascending or descending order. Two points give a straight
/// line; otherwise each interval is a cubic built from the neighbouring slopes,
/// which avoids the wiggles of a global spline. (AVL's comment says three points
/// give a parabola; they do not, and VOLAR matches what AVL computes.) Outside the data the curve is
/// extended with the slopes of the end intervals. If `x` starts and ends at the
/// same value, AVL returns `(y[0], 0)`; so does this function.
///
/// A NaN `xx`, or a NaN met in `x` by the search, returns NaN where AVL's
/// search loops for ever (see [`akima_hangs`]).
///
/// # Panics
/// If `x` is empty or `x` and `y` differ in length.
// Ported from AVL 3.52 sgutil.f: AKIMA
pub fn akima(x: &[f64], y: &[f64], xx: f64) -> (f64, f64) {
    let n = x.len();
    assert!(
        n >= 1 && y.len() == n,
        "x and y must be non-empty and the same length"
    );
    if x[0] == x[n - 1] {
        return (y[0], 0.0);
    }
    if xx.is_nan() {
        return (f64::NAN, f64::NAN);
    }

    // Binary search; `i` (0-based) ends as the lower point of the interval.
    let xordr = if x[0] > x[n - 1] { -1.0 } else { 1.0 };
    let (mut ibot, mut itop) = (0usize, n - 1);
    let xxo = xx * xordr;
    let mut i;
    loop {
        let nstep = (itop - ibot) / 2;
        i = ibot + nstep;
        let xo = x[i] * xordr;
        if xo.is_nan() && nstep != 0 {
            // AVL loops for ever here.
            return (f64::NAN, f64::NAN);
        }
        if xxo >= xo {
            ibot = i;
        }
        if xxo < xo {
            itop = i;
        }
        if nstep == 0 {
            break;
        }
    }

    // Straight-line slopes around the interval; d[2] is the interval's own.
    // In 1-based terms, D(J) uses points K-1 and K with K = I + J - 2.
    let mut d = [0.0f64; 5];
    for (j, dj) in d.iter_mut().enumerate() {
        // 0-based upper point of the slope: k = i + j - 1.
        if let Some(k) = (i + j).checked_sub(1)
            && k >= 1
            && k < n
        {
            *dj = (y[k] - y[k - 1]) / (x[k] - x[k - 1]);
        }
    }
    // Synthesize missing slopes, in AVL's order.
    if n == 2 {
        d[1] = d[2];
    }
    if i + 3 > n {
        d[3] = 2.0 * d[2] - d[1];
    }
    if i + 4 > n {
        d[4] = 2.0 * d[3] - d[2];
    }
    if i < 1 {
        d[1] = 2.0 * d[2] - d[3];
    }
    if i < 2 {
        d[0] = 2.0 * d[1] - d[2];
    }

    // Slopes at the interval ends.
    let mut t = [0.0f64; 2];
    for (j, tj) in t.iter_mut().enumerate() {
        let mut a = (d[j + 3] - d[j + 2]).abs();
        let mut b = (d[j + 1] - d[j]).abs();
        if a + b == 0.0 {
            a = 1.0;
            b = 1.0;
        }
        *tj = (a * d[j + 1] + b * d[j + 2]) / (a + b);
    }

    if xx == x[i + 1] {
        return (y[i + 1], t[1]);
    }

    let xint = x[i + 1] - x[i];
    let xdif = xx - x[i];
    let p0 = y[i];
    let p1 = t[0];
    let p2 = (3.0 * d[2] - 2.0 * t[0] - t[1]) / xint;
    let p3 = (t[0] + t[1] - 2.0 * d[2]) / (xint * xint);
    let yy = p0 + xdif * (p1 + xdif * (p2 + xdif * p3));
    let slp = p1 + xdif * (2.0 * p2 + xdif * (3.0 * p3));
    (yy, slp)
}

/// `true` when AVL's `AKIMA` loops for ever on `x` and `xx`: its binary
/// search compares with a NaN (`xx` or a point it visits), so neither end of
/// the interval moves. It doesn't search, and so returns, when `x` starts and
/// ends at the same (non-NaN) value.
///
/// # Panics
/// If `x` is empty.
// Ported from AVL 3.52 sgutil.f: AKIMA (search loop at label 20)
pub fn akima_hangs(x: &[f64], xx: f64) -> bool {
    let n = x.len();
    assert!(n >= 1, "x must be non-empty");
    // Fortran: IF (X(1) .NE. X(N)) GO TO 10, which a NaN takes.
    if x[0] == x[n - 1] {
        return false;
    }
    let xordr = if x[0] > x[n - 1] { -1.0 } else { 1.0 };
    let (mut ibot, mut itop) = (0usize, n - 1);
    let xxo = xx * xordr;
    loop {
        let nstep = (itop - ibot) / 2;
        let i = ibot + nstep;
        let xo = x[i] * xordr;
        if xxo.is_nan() || xo.is_nan() {
            // Neither test moves an end: with nstep > 0 the loop repeats
            // the same step for ever; with nstep = 0 it leaves.
            return nstep != 0;
        }
        if xxo >= xo {
            ibot = i;
        } else {
            itop = i;
        }
        if nstep == 0 {
            return false;
        }
    }
}

/// Rescale `x` in place so it runs from 0 (first value) to 1 (last value), as
/// AVL's `NRMLIZ`. If the first and last values are equal, `x` is only shifted
/// to start at 0. Arrays of 0 or 1 values are left alone.
// Ported from AVL 3.52 sgutil.f: NRMLIZ
pub fn nrmliz(x: &mut [f64]) {
    let n = x.len();
    if n <= 1 {
        return;
    }
    let mut dx = x[n - 1] - x[0];
    if dx == 0.0 {
        dx = 1.0;
    }
    let x1 = x[0];
    for v in x.iter_mut() {
        *v = (*v - x1) / dx;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use volar_testdata::probe_rows;

    fn bits(a: f64, b: f64) -> bool {
        a.to_bits() == b.to_bits()
    }

    /// Every AKIMA and NRMLIZ call of the probe is reproduced bit for bit (the
    /// arithmetic uses only `+ - * /` and `abs`).
    #[test]
    fn matches_avl_on_every_probe_row() {
        let rows = probe_rows("akima_nrmliz").unwrap();
        let mut sets = BTreeMap::new();
        let mut counts = [0; 3];
        for r in &rows {
            match r[0] as usize {
                0 => {
                    let n = r[2] as usize;
                    sets.insert(r[1] as usize, (r[3..3 + n].to_vec(), r[3 + n..].to_vec()));
                }
                1 => {
                    let (x, y) = &sets[&(r[1] as usize)];
                    let (yy, slp) = akima(x, y, r[2]);
                    let what = format!("set {} at {:e}", r[1], r[2]);
                    assert!(bits(yy, r[3]), "{what}: y {yy:e} vs {:e}", r[3]);
                    assert!(bits(slp, r[4]), "{what}: slope {slp:e} vs {:e}", r[4]);
                }
                2 => {
                    let n = r[1] as usize;
                    let mut a = r[2..2 + n].to_vec();
                    nrmliz(&mut a);
                    assert!(
                        a.iter().zip(&r[2 + n..]).all(|(p, q)| bits(*p, *q)),
                        "NRMLIZ {r:?}"
                    );
                }
                k => panic!("unknown kind {k}"),
            }
            counts[r[0] as usize] += 1;
        }
        assert_eq!(counts, [9, 257, 6]);
    }

    #[test]
    fn straight_lines_are_reproduced() {
        let (y, s) = akima(&[0.0, 2.0], &[1.0, 5.0], 0.5);
        assert_eq!((y, s), (2.0, 2.0));
        // Collinear points (any number) give the line itself, also outside them.
        let x = [0.0, 1.0, 3.0, 3.5];
        let y: Vec<f64> = x.iter().map(|v| 2.0 * v + 1.0).collect();
        for xx in [-1.0, 0.25, 0.5, 2.0, 2.9, 5.0] {
            let (yy, s) = akima(&x, &y, xx);
            assert!(
                (yy - (2.0 * xx + 1.0)).abs() < 1e-14 && (s - 2.0).abs() < 1e-14,
                "{xx}"
            );
        }
    }

    #[test]
    fn data_points_are_reproduced() {
        let x = [0.0, 0.3, 0.7, 1.2, 2.0, 2.1];
        let y = [1.0, -2.0, 0.5, 0.5, 3.0, -1.0];
        for k in 0..6 {
            assert_eq!(akima(&x, &y, x[k]).0, y[k], "point {k}");
        }
    }

    #[test]
    fn descending_data_gives_the_same_curve() {
        let x = [0.0, 0.3, 0.7, 1.2, 2.0];
        let y = [1.0, -2.0, 0.5, 0.7, 3.0];
        let xr: Vec<f64> = x.iter().rev().copied().collect();
        let yr: Vec<f64> = y.iter().rev().copied().collect();
        for xx in [0.1, 0.5, 1.0, 1.9] {
            let (a, b) = (akima(&x, &y, xx), akima(&xr, &yr, xx));
            assert!(
                (a.0 - b.0).abs() < 1e-14 && (a.1 - b.1).abs() < 1e-13,
                "{xx}"
            );
        }
    }

    #[test]
    fn straight_segments_stay_straight() {
        // Akima does not overshoot: on the flat part the curve is flat.
        let x = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let y = [0.0, 1.0, 2.0, 3.0, 3.0, 3.0, 3.0];
        for xx in [4.2, 4.5, 5.5] {
            assert_eq!(akima(&x, &y, xx), (3.0, 0.0), "{xx}");
        }
    }

    #[test]
    fn degenerate_and_nan_inputs() {
        assert_eq!(akima(&[1.0, 2.0, 1.0], &[7.0, 8.0, 9.0], 1.5), (7.0, 0.0));
        assert_eq!(akima(&[4.0], &[2.0], 9.0), (2.0, 0.0));
        let (y, s) = akima(&[0.0, 1.0], &[0.0, 1.0], f64::NAN);
        assert!(y.is_nan() && s.is_nan());
    }

    #[test]
    fn nrmliz_cases() {
        let mut a = [0.5, 1.0, 1.5];
        nrmliz(&mut a);
        assert_eq!(a, [0.0, 0.5, 1.0]);
        let mut b = [3.0, 1.0, -1.0];
        nrmliz(&mut b);
        assert_eq!(b, [0.0, 0.5, 1.0]);
        let mut c = [2.0, 2.5, 2.0];
        nrmliz(&mut c);
        assert_eq!(c, [0.0, 0.5, 0.0]);
        let mut d = [4.0];
        nrmliz(&mut d);
        assert_eq!(d, [4.0]);
    }
}
