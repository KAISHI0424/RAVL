//! NACA 4-digit checks (theory plan G3): `naca4`, the port of AVL's `NACA`
//! keyword, against the NACA 4-digit formulas (Abbott and von Doenhoff,
//! *Theory of Wing Sections*, Dover, 1959, section 6.4):
//!
//! ```text
//! camber  z = c/p² (2p x − x²)                  for x < p
//!         z = c/(1−p)² ((1 − 2p) + 2p x − x²)   for x ≥ p
//! slope  dz/dx = 2c/p² (p − x)  and  2c/(1−p)² (p − x)
//! thickness (full) = 10 t (0.2969 √x − 0.1260 x − 0.3516 x² + 0.2843 x³ − 0.1015 x⁴)
//! ```
//!
//! The slope and thickness, which AVL's lattice uses, follow the formulas.
//! The camber height, used only for the surface points, does not ahead of
//! the maximum-camber point: see `camber_height_differs_from_naca_ahead_of_p`.

use volar_geom::naca::{NACA_STATIONS, naca4};

/// (camber c, position p, thickness t) of a 4-digit designation.
fn digits(des: i32) -> (f64, f64, f64) {
    (
        f64::from(des / 1000) / 100.0,
        f64::from((des / 100) % 10) / 10.0,
        f64::from(des % 100) / 100.0,
    )
}

fn naca_slope(c: f64, p: f64, x: f64) -> f64 {
    if x < p {
        2.0 * c / (p * p) * (p - x)
    } else {
        2.0 * c / ((1.0 - p) * (1.0 - p)) * (p - x)
    }
}

fn naca_camber(c: f64, p: f64, x: f64) -> f64 {
    if x < p {
        c / (p * p) * (2.0 * p * x - x * x)
    } else {
        c / ((1.0 - p) * (1.0 - p)) * ((1.0 - 2.0 * p) + 2.0 * p * x - x * x)
    }
}

fn naca_thickness(t: f64, x: f64) -> f64 {
    10.0 * t
        * (0.2969 * x.sqrt() - 0.1260 * x - 0.3516 * x * x + 0.2843 * x.powi(3)
            - 0.1015 * x.powi(4))
}

/// Cambered designations (p > 0) and symmetric ones.
const DESIGNATIONS: [i32; 12] = [
    2412, 4412, 2415, 6409, 4415, 1408, 9512, 2212, 3612, 5710, 12, 9,
];

/// The stations `naca4` samples, before AVL rescales them to 0..1.
fn stations(range: [f64; 2]) -> Vec<f64> {
    let n = NACA_STATIONS;
    (0..n)
        .map(|i| range[0] + (range[1] - range[0]) * i as f64 / (n - 1) as f64)
        .collect()
}

const RANGES: [[f64; 2]; 4] = [[0.0, 1.0], [0.0, 0.7], [0.3, 1.0], [0.013, 0.987]];

#[test]
fn slope_is_the_derivative_of_the_naca_mean_line() {
    let mut checked = 0;
    for des in DESIGNATIONS {
        let (c, p, _) = digits(des);
        for range in RANGES {
            let s = naca4(des, range);
            for (i, x) in stations(range).into_iter().enumerate() {
                let want = if c == 0.0 { 0.0 } else { naca_slope(c, p, x) };
                assert!(
                    (s.slope[i] - want).abs() <= 1e-12 * want.abs().max(c),
                    "NACA {des:04} x {x}: slope {} vs {want}",
                    s.slope[i]
                );
                checked += 1;
            }
        }
    }
    assert_eq!(checked, DESIGNATIONS.len() * RANGES.len() * NACA_STATIONS);
}

/// The slope is continuous at p (both formulas give 0 there) but its
/// derivative jumps from -2c/p² to -2c/(1-p)², at p and nowhere else.
#[test]
fn slope_derivative_jumps_at_the_maximum_camber_point() {
    for des in [2412, 4415, 6409, 2212, 5710] {
        let (c, p, _) = digits(des);
        // Stations exactly symmetric about p, 1e-3 apart.
        let h = 1e-3;
        let s = naca4(des, [p - 2.0 * h, p + 2.0 * h]);
        let xs = stations([p - 2.0 * h, p + 2.0 * h]);
        let k = (0..NACA_STATIONS)
            .min_by(|&a, &b| (xs[a] - p).abs().total_cmp(&(xs[b] - p).abs()))
            .unwrap();
        // One-sided differences well inside each side.
        let left = (s.slope[k - 5] - s.slope[k - 10]) / (xs[k - 5] - xs[k - 10]);
        let right = (s.slope[k + 10] - s.slope[k + 5]) / (xs[k + 10] - xs[k + 5]);
        let (wl, wr) = (-2.0 * c / (p * p), -2.0 * c / ((1.0 - p) * (1.0 - p)));
        assert!(
            (left - wl).abs() <= 1e-8 * wl.abs(),
            "NACA {des:04}: {left} vs {wl}"
        );
        assert!(
            (right - wr).abs() <= 1e-8 * wr.abs(),
            "NACA {des:04}: {right} vs {wr}"
        );
        // Linear on each side: second differences vanish away from p.
        for j in [2, 3, 4] {
            let d2 = s.slope[j + 1] - 2.0 * s.slope[j] + s.slope[j - 1];
            assert!(d2.abs() <= 1e-14, "NACA {des:04}: second difference {d2:e}");
        }
    }
}

#[test]
fn thickness_is_the_naca_thickness_distribution() {
    for des in DESIGNATIONS {
        let (_, _, t) = digits(des);
        for range in RANGES {
            let s = naca4(des, range);
            for (i, x) in stations(range).into_iter().enumerate() {
                let want = naca_thickness(t, x);
                assert!(
                    (s.thickness[i] - want).abs() <= 1e-14,
                    "NACA {des:04} x {x}: {} vs {want}",
                    s.thickness[i]
                );
            }
        }
    }
    // Known values of the formula: 1.000288 t at 30% chord (the nominal
    // maximum) and an open trailing edge of 0.021 t.
    let s = naca4(12, [0.3, 1.0]);
    assert!(
        (s.thickness[0] / 0.12 - 1.000_287_773_232_838).abs() <= 1e-13,
        "{}",
        s.thickness[0]
    );
    assert!((s.thickness[NACA_STATIONS - 1] / 0.12 - 0.021).abs() <= 1e-12);
    // Thickness is always measured normal to the camber line: the upper
    // and lower points are 'thickness' apart.
    let s = naca4(4412, [0.0, 1.0]);
    for i in 0..NACA_STATIONS {
        let d = f64::hypot(s.x_upper[i] - s.x_lower[i], s.z_upper[i] - s.z_lower[i]);
        assert!((d - s.thickness[i]).abs() <= 1e-15, "station {i}");
    }
}

/// AVL (`ainput.f`, keyword NACA) writes the camber height ahead of p as
/// c (2p x − 1) x / p² instead of the NACA c (2p − x) x / p², and sets it to
/// 0 exactly at x = p. Behind p it is the NACA formula. Only the surface
/// points use it (the lattice uses the slope), so AVL's results are not
/// affected, but VOLAR's surface points for STL export will need the NACA
/// formula. This test pins the difference so a fix is a visible decision.
#[test]
fn camber_height_differs_from_naca_ahead_of_p() {
    for des in [2412, 4412, 6409, 9512] {
        let (c, p, _) = digits(des);
        let s = naca4(des, [0.0, 1.0]);
        for (i, x) in stations([0.0, 1.0]).into_iter().enumerate() {
            let mid = 0.5 * (s.z_upper[i] + s.z_lower[i]);
            let naca = naca_camber(c, p, x);
            if x > p {
                assert!(
                    (mid - naca).abs() <= 1e-15,
                    "NACA {des:04} x {x}: {mid} vs {naca}"
                );
            } else if x < p {
                let avl = c * (2.0 * p * x - 1.0) * x / (p * p);
                assert!((mid - avl).abs() <= 1e-15, "NACA {des:04} x {x}");
                if x > 0.0 {
                    assert!(
                        (mid - naca).abs() > 1e-3 * c,
                        "NACA {des:04} x {x}: no longer differs"
                    );
                }
            }
        }
    }
}
