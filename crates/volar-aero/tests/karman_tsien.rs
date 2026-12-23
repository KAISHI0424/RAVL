//! T1043 (plan C1): the Karman-Tsien rule for section polars measured at
//! Mach 0 (`volar_aero::compress`).
//!
//! - `karman_tsien` against the formula by hand at Mach 0.3, 0.5 and 0.7
//!   for several coefficients (1e-12 relative); its inverse takes it back
//!   (1e-12); its slope equals a central difference (1e-8).
//! - `lookup_karman_tsien` at Mach 0 equals `polar::lookup` at Mach 0 bit
//!   for bit; at 0.3, 0.5 and 0.7 its cd is the table's at the Mach-0 lift
//!   `cl0` and its cm the rule applied to the table's cm there, both by
//!   hand (1e-12); the slopes equal central differences of the lookup in
//!   cl away from the rows (1e-7).

use volar_aero::compress::{
    karman_tsien, karman_tsien_inverse, karman_tsien_slope, lookup_karman_tsien,
};
use volar_aero::polar::lookup;
use volar_io::polar::PolarSet;

fn close(a: f64, b: f64, rel: f64) -> bool {
    (a - b).abs() <= rel * b.abs().max(1e-12)
}

const MACHS: [f64; 3] = [0.3, 0.5, 0.7];

#[test]
fn the_rule_by_hand() {
    for m in MACHS {
        let beta = (1.0 - m * m).sqrt();
        for c0 in [-1.2, -0.4, -0.1, 0.0, 0.05, 0.3, 0.8, 1.5] {
            let want = c0 / (beta + (m * m / (1.0 + beta)) * c0 / 2.0);
            let got = karman_tsien(c0, m);
            assert!(close(got, want, 1e-12), "{m} {c0}: {got} {want}");
            // Back again.
            assert!(close(karman_tsien_inverse(got, m), c0, 1e-12), "{m} {c0}");
            // The slope.
            let h = 1e-6;
            let fd = (karman_tsien(c0 + h, m) - karman_tsien(c0 - h, m)) / (2.0 * h);
            assert!(close(karman_tsien_slope(c0, m), fd, 1e-8), "{m} {c0}");
        }
        // Larger in size than Prandtl-Glauert's c0 / beta for negative c0
        // (suction, as for a pressure coefficient) and smaller for
        // positive: Karman-Tsien's asymmetry.
        assert!(karman_tsien(-0.5, m).abs() > 0.5 / beta);
        assert!(karman_tsien(0.5, m) < 0.5 / beta);
    }
    for c0 in [-1.0, 0.0, 0.37, 2.0] {
        assert_eq!(karman_tsien(c0, 0.0).to_bits(), f64::to_bits(c0));
        assert_eq!(karman_tsien_inverse(c0, 0.0).to_bits(), f64::to_bits(c0));
        assert_eq!(karman_tsien_slope(c0, 0.0), 1.0);
    }
}

fn table() -> Vec<PolarSet> {
    let set = |reynolds: f64, k: f64| PolarSet {
        reynolds,
        mach: 0.0,
        alpha: vec![-4.0, -1.0, 2.0, 5.0, 8.0, 11.0],
        cl: vec![-0.3, 0.0, 0.35, 0.7, 1.0, 1.2],
        cd: [0.012, 0.008, 0.009, 0.012, 0.018, 0.03]
            .iter()
            .map(|x| x * k)
            .collect(),
        cm: [-0.06, -0.055, -0.05, -0.046, -0.043, -0.04]
            .iter()
            .map(|x| x * k)
            .collect(),
    };
    vec![set(3e5, 1.2), set(3e6, 1.0)]
}

#[test]
fn the_lookup_with_the_rule() {
    let t = table();
    for cl in [-0.5, -0.2, 0.0, 0.1, 0.35, 0.5, 0.9, 1.4] {
        for re in [2e5, 1e6, 5e6] {
            let a = lookup_karman_tsien(&t, cl, re, 0.0);
            let b = lookup(&t, cl, re, 0.0);
            assert_eq!(format!("{a:?}"), format!("{b:?}"));
            assert_eq!(a.cd.to_bits(), b.cd.to_bits());
            assert_eq!(a.cm.to_bits(), b.cm.to_bits());
            for m in MACHS {
                let beta = (1.0 - m * m).sqrt();
                let k = m * m / (1.0 + beta);
                let cl0 = cl * beta / (1.0 - cl * k / 2.0);
                let p0 = lookup(&t, cl0, re, 0.0);
                let got = lookup_karman_tsien(&t, cl, re, m);
                assert!(close(got.cd, p0.cd, 1e-12), "{cl} {re} {m}");
                let cm = p0.cm / (beta + k * p0.cm / 2.0);
                assert!(close(got.cm, cm, 1e-12), "{cl} {re} {m}");
                assert_eq!(got.clamped, p0.clamped);
            }
        }
    }
}

#[test]
fn slopes_are_central_differences() {
    let t = table();
    let h = 1e-6;
    for m in MACHS {
        for cl in [-0.2, 0.15, 0.5, 0.85, 1.1] {
            // Away from the rows of the table, in cl0.
            let cl0 = karman_tsien_inverse(cl, m);
            assert!(t[0].cl.iter().all(|r| (r - cl0).abs() > 1e-3), "{cl0}");
            let f = |c: f64| lookup_karman_tsien(&t, c, 1e6, m);
            let p = f(cl);
            let dcd = (f(cl + h).cd - f(cl - h).cd) / (2.0 * h);
            let dcm = (f(cl + h).cm - f(cl - h).cm) / (2.0 * h);
            assert!(close(p.dcd_dcl, dcd, 1e-7), "{m} {cl}: {} {dcd}", p.dcd_dcl);
            assert!(close(p.dcm_dcl, dcm, 1e-7), "{m} {cl}: {} {dcm}", p.dcm_dcl);
        }
    }
}
