//! Point spacing along the span and the chord, as AVL lays out its vortex lattice.

use volar_math::Portable;

/// AVL's `SPACER` uses this truncated value of pi (`DATA PI / 3.1415926535 /`).
/// VOLAR keeps it so that strip positions match AVL's to the last digit.
#[allow(clippy::approx_constant)] // deliberately AVL's truncated value, not `PI`
const SPACER_PI: f64 = 3.1415926535;

/// Normalized spacing of `n` points from 0 to 1, as AVL's `SPACER`.
///
/// `pspace` picks the distribution, blending linearly between the integer values:
/// `0` equal, `1` cosine, `2` sine (points packed near 0), `3` equal. A negative
/// value reverses the sine part (points packed near 1). As in AVL, a magnitude of
/// 4 or more falls back to the equal/cosine blend formula, extrapolated.
///
/// The first point is 0. The last is 1 to within 1e-20 for the equal, cosine
/// and negative sine parts, but a positive sine part (`pspace` between 1 and 3)
/// ends at 1 - 4.5e-11 times its weight: AVL's truncated pi gives
/// cos(pi / 2) = 4.5e-11. `n` should be at least 2: with `n = 1`
/// AVL divides 0 by 0, and so does this function.
// Ported from AVL 3.52 sgutil.f: SPACER
pub fn spacer(n: usize, pspace: f64) -> Vec<f64> {
    let pabs = pspace.abs();
    // NABS = IFIX(PABS) + 1, then GO TO (10,20,30,30), NABS. An index past the
    // list falls through to the statement after the GO TO, which is label 10.
    let nabs = pabs.trunc() + 1.0;
    let (pequ, pcos, psin) = if nabs == 2.0 {
        (0.0, 2.0 - pabs, pabs - 1.0)
    } else if nabs == 3.0 || nabs == 4.0 {
        (pabs - 2.0, 0.0, 3.0 - pabs)
    } else {
        (1.0 - pabs, pabs, 0.0)
    };

    let denom = (n as f64) - 1.0;
    (1..=n)
        .map(|k| {
            let frac = ((k - 1) as f64) / denom;
            let theta = frac * SPACER_PI;
            let mut x = 0.0;
            if pspace >= 0.0 {
                x = pequ * frac
                    + pcos * (1.0 - theta.pcos()) / 2.0
                    + psin * (1.0 - (theta / 2.0).pcos());
            }
            if pspace <= 0.0 {
                x = pequ * frac + pcos * (1.0 - theta.pcos()) / 2.0 + psin * (theta / 2.0).psin();
            }
            x
        })
        .collect()
}

/// Chordwise positions on one strip, as fractions of the chord (0 at the leading
/// edge, 1 at the trailing edge).
#[derive(Debug, Clone, PartialEq)]
pub struct ChordSpacing {
    /// Panel edges: `n + 1` points from 0 to 1 (AVL's `XPT`).
    pub edges: Vec<f64>,
    /// Bound vortex in each panel, near its quarter-chord (AVL's `XVR`).
    pub vortex: Vec<f64>,
    /// Source point in each panel, near its half-chord (AVL's `XSR`).
    pub source: Vec<f64>,
    /// Control point in each panel, near its three-quarter chord, moved by the
    /// `CLAF` lift-slope factor (AVL's `XCP`).
    pub control: Vec<f64>,
}

/// Chordwise spacing of `nvc` panels, as AVL's `CSPACER`.
///
/// `cspace` picks the distribution like [`spacer`]'s `pspace` (0 equal, 1
/// cosine, 2 sine, 3 equal; negative reverses the sine part). `claf` is the
/// section's lift-slope factor (`CLAF`, 1 for a thin airfoil): it moves the
/// control point within the panel.
// Ported from AVL 3.52 sgutil.f: CSPACER
pub fn cspacer(nvc: usize, cspace: f64, claf: f64) -> ChordSpacing {
    let pi = 4.0 * 1.0f64.patan();

    // Blending weights.
    let acsp = cspace.abs();
    let ncsp = acsp.trunc();
    let (f0, f1, f2) = if ncsp == 0.0 {
        (1.0 - acsp, acsp, 0.0)
    } else if ncsp == 1.0 {
        (0.0, 2.0 - acsp, acsp - 1.0)
    } else {
        (acsp - 2.0, 0.0, 3.0 - acsp)
    };

    let n4 = 4 * nvc;
    let dth1 = pi / ((n4 + 2) as f64);
    let dth2 = 0.5 * pi / ((n4 + 1) as f64);
    let dxc0 = 1.0 / (n4 as f64);

    let mut out = ChordSpacing {
        edges: vec![0.0; nvc + 1],
        vortex: vec![0.0; nvc],
        source: vec![0.0; nvc],
        control: vec![0.0; nvc],
    };
    for ivc in 1..=nvc {
        let i = ivc - 1;
        // Uniform.
        let xc0 = ((4 * ivc - 4) as f64) * dxc0;
        let xpt0 = xc0;
        let xvr0 = xc0 + dxc0;
        let xsr0 = xc0 + 2.0 * dxc0;
        let xcp0 = xc0 + dxc0 + 2.0 * dxc0 * claf;

        // Cosine.
        let th1 = ((4 * ivc - 3) as f64) * dth1;
        let xpt1 = 0.5 * (1.0 - th1.pcos());
        let xvr1 = 0.5 * (1.0 - (th1 + dth1).pcos());
        let xsr1 = 0.5 * (1.0 - (th1 + 2.0 * dth1).pcos());
        let xcp1 = 0.5 * (1.0 - (th1 + dth1 + 2.0 * dth1 * claf).pcos());

        // Sine, or minus sine.
        let (xpt2, xvr2, xsr2, xcp2) = if cspace > 0.0 {
            let th2 = ((4 * ivc - 3) as f64) * dth2;
            (
                1.0 - th2.pcos(),
                1.0 - (th2 + dth2).pcos(),
                1.0 - (th2 + 2.0 * dth2).pcos(),
                1.0 - (th2 + dth2 + 2.0 * dth2 * claf).pcos(),
            )
        } else {
            let th2 = ((4 * ivc - 4) as f64) * dth2;
            (
                th2.psin(),
                (th2 + dth2).psin(),
                (th2 + 2.0 * dth2).psin(),
                (th2 + dth2 + 2.0 * dth2 * claf).psin(),
            )
        };

        // Blend them.
        out.edges[i] = f0 * xpt0 + f1 * xpt1 + f2 * xpt2;
        out.vortex[i] = f0 * xvr0 + f1 * xvr1 + f2 * xvr2;
        out.source[i] = f0 * xsr0 + f1 * xsr1 + f2 * xsr2;
        out.control[i] = f0 * xcp0 + f1 * xcp1 + f2 * xcp2;
    }
    out.edges[0] = 0.0;
    out.edges[nvc] = 1.0;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use volar_testdata::probe_rows;

    /// Tolerance against the Fortran: a few units in the last place for values
    /// near 1. The arithmetic is the same; only `cos` and `sin` from the system
    /// math library may differ by an ulp between Linux, Windows and macOS.
    const TOL: f64 = 1e-15;

    fn assert_close(got: &[f64], want: &[f64], what: &str) {
        assert_eq!(got.len(), want.len(), "{what}: length");
        for (k, (g, w)) in got.iter().zip(want).enumerate() {
            assert!((g - w).abs() <= TOL, "{what}[{k}]: {g:e} vs Fortran {w:e}");
        }
    }

    #[test]
    fn spacer_matches_avl_on_every_probe_row() {
        let rows = probe_rows("spacer").unwrap();
        assert_eq!(rows.len(), 126);
        for r in &rows {
            let (n, p) = (r[0] as usize, r[1]);
            assert_close(&spacer(n, p), &r[2..], &format!("SPACER({n}, {p})"));
        }
    }

    #[test]
    fn cspacer_matches_avl_on_every_probe_row() {
        let rows = probe_rows("cspacer").unwrap();
        assert_eq!(rows.len(), 7 * 15 * 4);
        for r in &rows {
            let (n, c, claf) = (r[0] as usize, r[1], r[2]);
            let s = cspacer(n, c, claf);
            let what = format!("CSPACER({n}, {c}, {claf})");
            let (mut a, mut b) = (3, 3 + n + 1);
            assert_close(&s.edges, &r[a..b], &format!("{what} XPT"));
            for (got, name) in [(&s.vortex, "XVR"), (&s.source, "XSR"), (&s.control, "XCP")] {
                (a, b) = (b, b + n);
                assert_close(got, &r[a..b], &format!("{what} {name}"));
            }
            assert_eq!(b, r.len(), "{what}: row length");
        }
    }

    #[test]
    fn equal_spacing_is_exactly_uniform() {
        assert_eq!(spacer(5, 0.0), [0.0, 0.25, 0.5, 0.75, 1.0]);
        assert_eq!(spacer(5, 3.0), [0.0, 0.25, 0.5, 0.75, 1.0]);
        let s = cspacer(4, 0.0, 1.0);
        assert_eq!(s.edges, [0.0, 0.25, 0.5, 0.75, 1.0]);
        // Vortex at the panel quarter-chord, control point at three quarters.
        assert_eq!(s.vortex, [0.0625, 0.3125, 0.5625, 0.8125]);
        assert_eq!(s.control, [0.1875, 0.4375, 0.6875, 0.9375]);
        assert_eq!(s.source, [0.125, 0.375, 0.625, 0.875]);
    }

    #[test]
    fn cosine_spacing_is_symmetric_up_to_avls_pi() {
        // AVL's pi is short by 9e-11, which breaks the symmetry by up to about
        // that much (and no more).
        let x = spacer(9, 1.0);
        for k in 0..9 {
            assert!((x[k] + x[8 - k] - 1.0).abs() < 1e-10, "k = {k}");
        }
        // CSPACER uses the full pi: its cosine edges are symmetric to rounding.
        let e = cspacer(8, 1.0, 1.0).edges;
        for k in 0..=8 {
            assert!((e[k] + e[8 - k] - 1.0).abs() < 1e-15, "k = {k}");
        }
    }

    #[test]
    fn sine_spacing_packs_points_at_the_right_end() {
        // +2 packs points near 0, -2 near 1.
        let plus = spacer(11, 2.0);
        let minus = spacer(11, -2.0);
        assert!(plus[1] < 0.02 && plus[10] - plus[9] > 0.15);
        assert!(minus[1] > 0.15 && minus[10] - minus[9] < 0.02);
    }

    #[test]
    fn avl_truncated_pi_shows_in_the_last_point() {
        // With AVL's pi = 3.1415926535 the cosine end point is 1 - 2.4e-21,
        // which rounds to exactly 1, but the mid point is not exactly 0.5.
        let x = spacer(3, 1.0);
        assert_eq!(x[2], 1.0);
        assert!(x[1] != 0.5 && (x[1] - 0.5).abs() < 1e-10);
    }

    #[test]
    fn magnitude_four_falls_through_like_avl() {
        // AVL's computed GO TO has no branch for |PSPACE| >= 4 and falls through
        // to the equal/cosine blend: PEQU = 1 - 4 = -3, PCOS = 4.
        let x = spacer(3, 4.0);
        let mid = -3.0 * 0.5 + 4.0 * (1.0 - (0.5 * SPACER_PI).pcos()) / 2.0;
        assert_eq!(x[1], mid);
    }

    #[test]
    fn control_point_moves_with_claf() {
        let a = cspacer(1, 0.0, 1.0).control[0];
        let b = cspacer(1, 0.0, 0.5).control[0];
        // Equal spacing: XCP = 0.25 + 0.5 * CLAF.
        assert_eq!((a, b), (0.75, 0.5));
    }
}
