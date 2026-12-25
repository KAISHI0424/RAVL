//! Airfoil shape utilities, ported from AVL's `airutil.f`: leading-edge search
//! normalization to unit chord, and camber-line extraction.
//!
//! Airfoils are closed outlines given as points `(x, y)` running from the
//! trailing edge over one surface to the leading edge and back along the other,
//! splined against arc length `s` (see [`crate::spline`]).

use crate::interp::{akima, nrmliz};
use crate::spline::{SplineError, d2val, deval, scalc, segspl, seval, sinvrt};
use volar_math::Portable;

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

/// Camber line and thickness of an airfoil outline, from [`getcam`].
#[derive(Debug, Clone, PartialEq)]
pub struct Camber {
    /// Stations along the chord, cosine-spaced from the leading edge (the first
    /// point) to the trailing edge (the last).
    pub x: Vec<f64>,
    /// Camber: the mean of the two surfaces' `y` at each station.
    pub y: Vec<f64>,
    /// Thickness: first surface's `y` minus second surface's `y` at each
    /// station (0 at the leading edge). It is negative where the outline runs
    /// along its lower surface first.
    pub t: Vec<f64>,
    /// False if [`lefind`] did not converge (AVL prints "LEFIND: Leading edge
    /// not found" and carries on from the leftmost data point).
    pub le_found: bool,
    /// How many of the [`sinvrt`] calls did not converge (AVL prints "SINVRT:
    /// spline inversion failed" for each and carries on).
    pub failed_inversions: usize,
}

/// The number of camber points [`getcam`] makes when asked for 0, as AVL's
/// `GETCAM` does for `NC <= 0`.
pub const GETCAM_DEFAULT_POINTS: usize = 30;

/// Camber line and thickness of the airfoil outline `(x, y)`, at `nc` stations
/// (0 means [`GETCAM_DEFAULT_POINTS`]), as AVL's `GETCAM`.
///
/// The outline is splined against arc length, its leading edge found with
/// [`lefind`], and, if `normalize` is true, scaled to unit chord with the
/// leading edge at `x = 0` ([`normit`]). The stations are cosine-spaced between
/// the leading edge and the trailing edge (the mean of the first and last
/// points); at each one both surfaces are found with [`sinvrt`], each search
/// starting where the previous station's ended (the first from 0.01 either
/// side of the leading edge).
///
/// AVL uses `normalize = true` and 50 points for a section's `AFILE` or
/// `AIRFOIL`, and `normalize = false` and 50 points for a body's `BFILE`. AVL
/// stops if the outline has more than 500 points; VOLAR has no such limit.
///
/// # Errors
/// Those of [`segspl`], where AVL stops: fewer than 2 points, or the first or
/// last point repeated.
///
/// # Panics
/// If `x` and `y` have different lengths.
// Ported from AVL 3.52 airutil.f: GETCAM
pub fn getcam(x: &[f64], y: &[f64], nc: usize, normalize: bool) -> Result<Camber, SplineError> {
    assert_eq!(x.len(), y.len(), "x and y have different lengths");
    if x.len() < 2 {
        return Err(SplineError::TooFewPoints);
    }
    let (mut x, mut y) = (x.to_vec(), y.to_vec());
    let n = x.len();
    let mut s = scalc(&x, &y);
    let xp = segspl(&x, &s)?;
    let yp = segspl(&y, &s)?;
    let le = lefind(&x, &xp, &s);
    let mut sle = le.s;
    if normalize {
        sle = normit(sle, &mut x, &xp, &mut y, &mut s);
    }
    let xle = seval(sle, &x, &xp, &s);
    let yle = seval(sle, &y, &yp, &s);
    let xte = 0.5 * (x[0] + x[n - 1]);

    let nc = if nc == 0 { GETCAM_DEFAULT_POINTS } else { nc };
    // Fortran: PI = 4.0*ATAN(1.0), which is exactly the f64 nearest pi.
    let pi = std::f64::consts::PI;
    let fnc1 = (nc - 1) as f64;
    let (mut su, mut sl) = (sle - 0.01, sle + 0.01);
    let mut camber = Camber {
        x: vec![xle],
        y: vec![yle],
        t: vec![0.0],
        le_found: le.found,
        failed_inversions: 0,
    };
    for i in 2..=nc {
        let xout = xle + (xte - xle) * 0.5 * (1.0 - (pi * ((i - 1) as f64) / fnc1).pcos());
        let upper = sinvrt(su, xout, &x, &xp, &s);
        su = upper.s;
        let yu = seval(su, &y, &yp, &s);
        let lower = sinvrt(sl, xout, &x, &xp, &s);
        sl = lower.s;
        let yl = seval(sl, &y, &yp, &s);
        camber.failed_inversions += usize::from(!upper.converged) + usize::from(!lower.converged);
        camber.x.push(xout);
        camber.y.push(0.5 * (yu + yl));
        camber.t.push(yu - yl);
    }
    Ok(camber)
}

/// Number of stations AVL samples an `AFILE` or `AIRFOIL` section at
/// (`NIN = MIN(50, IBX)`).
pub const AIRFOIL_STATIONS: usize = 50;

/// A section's airfoil from a coordinate file (`AFILE`) or inline coordinates
/// (`AIRFOIL`), sampled as AVL's `INPUT` samples it. The fields are the same
/// as [`crate::naca::NacaSection`]'s.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionAirfoil {
    /// `XASEC`: the stations, rescaled to run from 0 to 1 (`NRMLIZ`).
    pub x: Vec<f64>,
    /// `SASEC`: camber-line slope dz/dx at each station.
    pub slope: Vec<f64>,
    /// `TASEC`: thickness at each station, as a fraction of chord.
    pub thickness: Vec<f64>,
    /// `XLASEC`, `ZLASEC`: lower-surface points (x before rescaling).
    pub x_lower: Vec<f64>,
    pub z_lower: Vec<f64>,
    /// `XUASEC`, `ZUASEC`: upper-surface points (x before rescaling).
    pub x_upper: Vec<f64>,
    pub z_upper: Vec<f64>,
    /// [`Camber::le_found`] of the camber line it was sampled from.
    pub le_found: bool,
    /// [`Camber::failed_inversions`] of the camber line it was sampled from.
    pub failed_inversions: usize,
}

/// The section airfoil of the outline `(x, y)` between the chord fractions
/// `x_range[0]` and `x_range[1]` (already clamped to 0..1 by the reader), at
/// [`AIRFOIL_STATIONS`] stations, as AVL's `INPUT` builds it for `AFILE` and
/// `AIRFOIL`: the camber line from [`getcam`] (normalized, 50 points), then
/// the slope, thickness and surface points at each station from [`akima`].
///
/// The stations are equally spaced in the range, measured along the camber
/// line's chord from its first to its last point; the surface points lie a
/// half thickness straight above and below the camber line (unlike a NACA
/// section's, which are offset normal to it).
///
/// # Errors
/// Those of [`getcam`].
///
/// # Panics
/// If `x` and `y` have different lengths.
// Ported from AVL 3.52 ainput.f: INPUT (keywords AFILE and AIRFOIL)
pub fn section_airfoil(
    x: &[f64],
    y: &[f64],
    x_range: [f64; 2],
) -> Result<SectionAirfoil, SplineError> {
    let c = getcam(x, y, AIRFOIL_STATIONS, true)?;
    let [xfmin, xfmax] = x_range;
    let n = c.x.len();
    let mut s = SectionAirfoil {
        x: Vec::with_capacity(n),
        slope: Vec::with_capacity(n),
        thickness: Vec::with_capacity(n),
        x_lower: Vec::with_capacity(n),
        z_lower: Vec::with_capacity(n),
        x_upper: Vec::with_capacity(n),
        z_upper: Vec::with_capacity(n),
        le_found: c.le_found,
        failed_inversions: c.failed_inversions,
    };
    for i in 0..n {
        let xf = xfmin + (xfmax - xfmin) * (i as f64) / ((n - 1) as f64);
        let xa = c.x[0] + xf * (c.x[n - 1] - c.x[0]);
        let (zc, slope) = akima(&c.x, &c.y, xa);
        let (thickness, _) = akima(&c.x, &c.t, xa);
        s.x.push(xa);
        s.slope.push(slope);
        s.thickness.push(thickness);
        s.x_lower.push(xa);
        s.x_upper.push(xa);
        s.z_lower.push(zc - 0.5 * thickness);
        s.z_upper.push(zc + 0.5 * thickness);
    }
    nrmliz(&mut s.x);
    Ok(s)
}

/// Number of thread-line points AVL makes for a body's `BFILE`
/// (`NBOD = MIN(50, IBX)`).
pub const BODY_STATIONS: usize = 50;

/// The thread line of a body shape read from a `BFILE`, as AVL's `INPUT`
/// builds it (`XBOD`, `YBOD`, `TBOD`): [`getcam`] at [`BODY_STATIONS`] points
/// without normalizing, so the result keeps the file's units. `y` is the
/// thread line's height (the middle of the shape) and `t` its full thickness
/// (twice the radius).
///
/// AVL only gets here for shapes of more than 2 points; the reader refuses
/// smaller ones (`volar_io::coords::read_body_shape`).
///
/// # Errors
/// Those of [`getcam`].
///
/// # Panics
/// If `x` and `y` have different lengths.
// Ported from AVL 3.52 ainput.f: INPUT (keyword BFILE)
pub fn body_thread_line(x: &[f64], y: &[f64]) -> Result<Camber, SplineError> {
    getcam(x, y, BODY_STATIONS, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spline::{scalc, segspl};
    use volar_testdata::probe_text;

    fn same(a: &[f64], b: &[f64]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.to_bits() == q.to_bits())
    }

    /// On every airfoil file the samples use: AVL's own points, splined and
    /// searched by VOLAR, give the Fortran's leading edge and normalized outline
    /// bit for bit (only `+ - * /` and `sqrt` are involved).
    #[test]
    fn matches_avl_on_every_sample_airfoil() {
        let text = probe_text("lefind_normit").unwrap();
        assert!(
            !text.contains("LEFIND:"),
            "no sample needs the LEFIND fallback"
        );
        let rows = volar_testdata::parse_probe(&text).unwrap();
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
                (0.5 + 1.5 * t.pcos(), 0.2 * t.psin())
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
