//! NACA 4-digit sections as AVL builds them for the `NACA` keyword
//! (`ainput.f`): camber-line slope, thickness and the lower and upper surface
//! points at 50 stations.
//!
//! VOLAR keeps the thickness and the surface points (AVL only needs the slope
//! for the lattice), so the real airfoil shape is available for the STL
//! export later.

use crate::interp::nrmliz;
use volar_math::Portable;

/// Number of stations AVL uses for a NACA section (`MIN(50, IBX)`).
pub const NACA_STATIONS: usize = 50;

/// A NACA 4-digit section sampled as AVL samples it.
#[derive(Debug, Clone, PartialEq)]
pub struct NacaSection {
    /// `XASEC`: the stations, rescaled to run from 0 to 1 (`NRMLIZ`).
    pub x: Vec<f64>,
    /// `SASEC`: camber-line slope dz/dx at each station.
    pub slope: Vec<f64>,
    /// `TASEC`: full thickness (both sides) at each station, as a fraction of chord.
    pub thickness: Vec<f64>,
    /// `XLASEC`, `ZLASEC`: lower-surface points (x before rescaling).
    pub x_lower: Vec<f64>,
    pub z_lower: Vec<f64>,
    /// `XUASEC`, `ZUASEC`: upper-surface points (x before rescaling).
    pub x_upper: Vec<f64>,
    pub z_upper: Vec<f64>,
}

/// Camber slope, full thickness and camber height of the NACA section with
/// maximum camber `c`, its position `p` and thickness `t` at `xf`, written in
/// the same operation order as AVL.
///
/// AVL quirks kept: ahead of `p` the camber height is `c (2 p x - 1) x / p^2`
/// instead of the NACA `c (2 p - x) x / p^2`, and exactly at `xf == p` it is
/// set to 0 (not `c`). Only the surface points use the height; the slope and
/// thickness are the standard NACA ones.
fn station(c: f64, p: f64, t: f64, xf: f64) -> (f64, f64, f64) {
    let slp = if xf < p {
        c * 2.0 * (p - xf) / (p * p)
    } else if xf > p {
        c * 2.0 * (p - xf) / ((1.0 - p) * (1.0 - p))
    } else {
        0.0
    };
    let x2 = xf * xf;
    let thk = (0.29690 * xf.sqrt() - 0.12600 * xf - 0.35160 * x2 + 0.28430 * (x2 * xf)
        - 0.10150 * (x2 * x2))
        * t
        * 10.0;
    let zf = if xf < p {
        c * (2.0 * p * xf - 1.0) * xf / (p * p)
    } else if xf > p {
        c * ((1.0 - 2.0 * p) + (2.0 * p - xf) * xf) / ((1.0 - p) * (1.0 - p))
    } else {
        0.0
    };
    (slp, thk, zf)
}

/// The NACA 4-digit section `designation` (for example 2412) between the
/// chord fractions `x_range[0]` and `x_range[1]`, at [`NACA_STATIONS`]
/// stations, exactly as AVL computes it.
// Ported from AVL 3.52 ainput.f: INPUT (keyword NACA)
pub fn naca4(designation: i32, x_range: [f64; 2]) -> NacaSection {
    let icam = designation / 1000;
    let ipos = (designation - 1000 * icam) / 100;
    let ithk = designation - 1000 * icam - 100 * ipos;
    let c = f64::from(icam) / 100.0;
    let p = f64::from(ipos) / 10.0;
    let t = f64::from(ithk) / 100.0;
    section(c, p, t, x_range)
}

/// [`naca4`] with the published NACA mean line under the thickness
/// ([`crate::naca_shape::mean_line`]) in place of AVL's camber height: the
/// same stations, slopes, thickness and surface x, and the real section's
/// surface z. For the solids VOLAR exports (task T2571): AVL's height is
/// wrong ahead of the maximum camber (a NACA 4412's nose hangs 6 % of the
/// chord below its chord line), which AVL's own forces never use.
pub fn naca4_published(designation: i32, x_range: [f64; 2]) -> NacaSection {
    let mut s = naca4(designation, x_range);
    let (c, p, _) = crate::naca_shape::naca4_digits(designation);
    for i in 0..NACA_STATIONS {
        let xf = station_x(x_range, i);
        let zf = crate::naca_shape::mean_line(c, p, xf).0;
        let half = 0.5 * s.thickness[i] * s.slope[i].patan().pcos();
        s.z_lower[i] = zf - half;
        s.z_upper[i] = zf + half;
    }
    s
}

/// The chord fraction of station `i` (from 0) of [`NACA_STATIONS`].
fn station_x([xfmin, xfmax]: [f64; 2], i: usize) -> f64 {
    xfmin + (xfmax - xfmin) * (i as f64) / ((NACA_STATIONS - 1) as f64)
}

/// The symmetric NACA 4-digit section of any thickness `t` (a fraction of
/// the chord, not only whole percents), at the stations of [`naca4`]:
/// `naca_symmetric(0.12)` is `naca4(12, [0.0, 1.0])` bit for bit. For
/// `volar stl --flat-thickness` (task T2552).
pub fn naca_symmetric(t: f64) -> NacaSection {
    section(0.0, 0.0, t, [0.0, 1.0])
}

/// The full thickness of a NACA 4-digit section of thickness `t` at chord
/// fraction `x`.
pub(crate) fn thickness_at(t: f64, x: f64) -> f64 {
    station(0.0, 0.0, t, x).1
}

/// The section with maximum camber `c` at `p` and thickness `t`, as
/// [`naca4`] samples it.
fn section(c: f64, p: f64, t: f64, x_range: [f64; 2]) -> NacaSection {
    let n = NACA_STATIONS;
    let mut s = NacaSection {
        x: Vec::with_capacity(n),
        slope: Vec::with_capacity(n),
        thickness: Vec::with_capacity(n),
        x_lower: Vec::with_capacity(n),
        z_lower: Vec::with_capacity(n),
        x_upper: Vec::with_capacity(n),
        z_upper: Vec::with_capacity(n),
    };
    for i in 0..n {
        let xf = station_x(x_range, i);
        let (slp, thk, zf) = station(c, p, t, xf);
        let th = slp.patan();
        s.x.push(xf);
        s.slope.push(slp);
        s.thickness.push(thk);
        s.x_lower.push(xf + 0.5 * thk * th.psin());
        s.x_upper.push(xf - 0.5 * thk * th.psin());
        s.z_lower.push(zf - 0.5 * thk * th.pcos());
        s.z_upper.push(zf + 0.5 * thk * th.pcos());
    }
    nrmliz(&mut s.x);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use volar_testdata::probe_rows;

    /// The probe's sections: (designation, range, rows of 7 values).
    fn probe() -> Vec<(i32, [f64; 2], Vec<[f64; 7]>)> {
        let mut out: Vec<(i32, [f64; 2], Vec<[f64; 7]>)> = Vec::new();
        for r in probe_rows("naca").unwrap() {
            match r[0] as i32 {
                1 => {
                    assert_eq!(r[4] as usize, NACA_STATIONS);
                    out.push((r[1] as i32, [r[2], r[3]], Vec::new()));
                }
                2 => {
                    let st = &mut out.last_mut().unwrap().2;
                    assert_eq!(r[1] as usize, st.len() + 1);
                    st.push([r[2], r[3], r[4], r[5], r[6], r[7], r[8]]);
                }
                t => panic!("unknown tag {t}"),
            }
        }
        out
    }

    #[test]
    fn matches_avl_on_every_probe_section() {
        let sections = probe();
        assert_eq!(sections.len(), 70);
        for (des, range, rows) in sections {
            let s = naca4(des, range);
            assert_eq!(rows.len(), NACA_STATIONS);
            for (i, r) in rows.iter().enumerate() {
                let what = format!("NACA {des:04} {range:?} station {}", i + 1);
                // Only + - * / and sqrt: bit for bit.
                assert_eq!(s.x[i].to_bits(), r[0].to_bits(), "{what} x");
                assert_eq!(s.slope[i].to_bits(), r[1].to_bits(), "{what} slope");
                assert_eq!(s.thickness[i].to_bits(), r[2].to_bits(), "{what} thickness");
                // The surface points go through atan, sin and cos (platform libm).
                let mine = [s.x_lower[i], s.x_upper[i], s.z_lower[i], s.z_upper[i]];
                for (k, (m, a)) in mine.iter().zip(&r[3..]).enumerate() {
                    assert!(
                        (m - a).abs() <= 1e-15,
                        "{what} point {k}: {m:e} vs AVL {a:e}"
                    );
                }
            }
        }
    }

    #[test]
    fn known_naca_values() {
        // NACA 0012: published half-thickness 0.06002 at x = 0.3.
        let (slp, thk, zf) = station(0.0, 0.0, 0.12, 0.3);
        assert!((thk / 2.0 - 0.06002).abs() <= 1e-5, "{thk}");
        assert_eq!((slp, zf), (0.0, 0.0));
        // The open trailing edge: NACA 0012 thickness 0.00252 at x = 1.
        let (_, thk1, _) = station(0.0, 0.0, 0.12, 1.0);
        assert!((thk1 - 0.002520).abs() <= 1e-9, "{thk1}");
        // NACA 2412 ahead of p = 0.4: the slope is the true camber slope
        // 2c (p - x) / p^2 = 0.05 at x = 0.2.
        let (slp, _, zf) = station(0.02, 0.4, 0.12, 0.2);
        assert!((slp - 0.05).abs() <= 1e-15, "{slp}");
        // AVL quirk: its camber height ahead of p is c (2 p x - 1) x / p^2,
        // not the NACA c (2 p - x) x / p^2 (0.015 here), so its surface
        // points (used only for its CPOML output) are off there. Kept as is.
        assert!((zf - (-0.021)).abs() <= 1e-15, "{zf}");
        // Behind p, at the trailing edge the camber is back to 0.
        let (_, _, zte) = station(0.02, 0.4, 0.12, 1.0);
        assert!(zte.abs() <= 1e-17, "{zte}");
        // AVL quirk: exactly at x = p the camber height is 0, not c.
        assert_eq!(
            station(0.02, 0.4, 0.12, 0.4),
            (0.0, station(0.0, 0.0, 0.12, 0.4).1, 0.0)
        );
        // Digits: 2412 is c = 0.02, p = 0.4, t = 0.12; 12 (written 0012) is symmetric.
        let s = naca4(12, [0.0, 1.0]);
        assert!(s.slope.iter().all(|&v| v == 0.0));
        assert_eq!(s.x[0], 0.0);
        assert_eq!(s.x[NACA_STATIONS - 1], 1.0);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        /// A symmetric section (no camber) is mirror-symmetric: the lower
        /// surface is the upper one reflected, and the slope is zero.
        #[test]
        fn symmetric_sections_are_mirror_symmetric(t in 1i32..40, a in 0.0f64..0.5, b in 0.5f64..1.0) {
            let s = naca4(t, [a, b]);
            for i in 0..NACA_STATIONS {
                prop_assert_eq!(s.slope[i], 0.0);
                prop_assert_eq!(s.z_lower[i], -s.z_upper[i]);
                prop_assert_eq!(s.x_lower[i], s.x_upper[i]);
            }
        }

        /// Thickness scales linearly with the last two digits, and the upper
        /// surface lies above the lower one by exactly the thickness measured
        /// across the camber line.
        #[test]
        fn thickness_is_linear_and_normal_to_the_camber_line(
            c in 0i32..10, p in 1i32..10, t in 1i32..50, a in 0.0f64..0.4, b in 0.6f64..1.0,
        ) {
            let s = naca4(1000 * c + 100 * p + t, [a, b]);
            let s1 = naca4(1000 * c + 100 * p + 1, [a, b]);
            for i in 0..NACA_STATIONS {
                let ratio = s.thickness[i] / s1.thickness[i];
                prop_assert!((ratio - f64::from(t)).abs() <= 1e-12 * f64::from(t) || s1.thickness[i] == 0.0);
                let dx = s.x_upper[i] - s.x_lower[i];
                let dz = s.z_upper[i] - s.z_lower[i];
                prop_assert!(((dx * dx + dz * dz).sqrt() - s.thickness[i].abs()).abs() <= 1e-14);
            }
        }
    }
}
