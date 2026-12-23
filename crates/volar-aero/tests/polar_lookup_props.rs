//! T1072: property tests of the section-polar lookup on random tables
//! (1 or 2 Mach numbers, 1 to 3 Reynolds numbers each, 2 to 5 rows per
//! set with cl increasing in alpha):
//! - cd and cm lie between the smallest and largest values of the table's
//!   rows (each step is an interpolation or a clamp), to 1e-15 relative;
//! - the lookup is continuous: just below and just above every set's
//!   Reynolds and Mach number and every row's cl it agrees with the value
//!   there to 1e-12 (no jump where the blending switches sets or rows).
//! - T1094: `dcd_dcl` and `dcm_dcl` equal central differences of the
//!   lookup in cl away from every row's cl (to 1e-9), and are exactly 0
//!   past every set's cl range.

use proptest::prelude::*;
use volar_aero::polar::lookup;
use volar_io::polar::PolarSet;

fn set(reynolds: f64, mach: f64, rows: &[(f64, f64, f64)]) -> PolarSet {
    let n = rows.len();
    PolarSet {
        reynolds,
        mach,
        alpha: (0..n).map(|k| -4.0 + 3.0 * k as f64).collect(),
        cl: {
            let mut acc = -0.5;
            rows.iter()
                .map(|r| {
                    acc += r.0;
                    acc
                })
                .collect()
        },
        cd: rows.iter().map(|r| r.1).collect(),
        cm: rows.iter().map(|r| r.2).collect(),
    }
}

fn table() -> impl Strategy<Value = Vec<PolarSet>> {
    let rows = prop::collection::vec((0.05f64..0.5, 0.004f64..0.05, -0.1f64..0.05), 2..=5);
    let machs = prop::sample::select(vec![vec![0.0], vec![0.0, 0.5], vec![0.2, 0.6]]);
    let res = prop::sample::select(vec![vec![1e6], vec![3e5, 2e6], vec![1e5, 1e6, 1e7]]);
    (machs, res, prop::collection::vec(rows, 6)).prop_map(|(machs, res, rows)| {
        let mut out = Vec::new();
        let mut k = 0;
        for &m in &machs {
            for &r in &res {
                out.push(set(r, m, &rows[k % rows.len()]));
                k += 1;
            }
        }
        out
    })
}

fn bounds(t: &[PolarSet], f: impl Fn(&PolarSet) -> &Vec<f64>) -> (f64, f64) {
    t.iter()
        .flat_map(|s| f(s).iter().copied())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
            (a.min(x), b.max(x))
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn values_stay_within_the_table(
        t in table(),
        cl in -1.0f64..2.5,
        lre in 4.5f64..7.5,
        mach in -0.1f64..0.8,
    ) {
        let p = lookup(&t, cl, 10f64.powf(lre), mach);
        for (v, (lo, hi)) in [(p.cd, bounds(&t, |s| &s.cd)), (p.cm, bounds(&t, |s| &s.cm))] {
            let tol = 1e-15 * (lo.abs() + hi.abs());
            prop_assert!(v >= lo - tol && v <= hi + tol, "{} not in {}..{}", v, lo, hi);
        }
    }

    #[test]
    fn continuous_at_set_and_row_boundaries(t in table(), cl in -0.4f64..1.5, lre in 5.0f64..7.0) {
        let mach0 = t[0].mach;
        let re0 = 10f64.powf(lre);
        let eps = 1e-13;
        let close = |a: f64, b: f64| (a - b).abs() <= 1e-12 * (1.0 + a.abs().max(b.abs()));
        // Reynolds numbers of the sets.
        for s in &t {
            let at = lookup(&t, cl, s.reynolds, s.mach);
            for f in [1.0 - eps, 1.0 + eps] {
                let q = lookup(&t, cl, s.reynolds * f, s.mach);
                prop_assert!(close(q.cd, at.cd) && close(q.cm, at.cm), "Re {} x {}", s.reynolds, f);
            }
            // Rows' cl.
            for &c in &s.cl {
                let at = lookup(&t, c, re0, mach0);
                for d in [-eps, eps] {
                    let q = lookup(&t, c + d, re0, mach0);
                    prop_assert!(close(q.cd, at.cd) && close(q.cm, at.cm), "cl {} {:+e}", c, d);
                }
            }
            // Mach numbers.
            let at = lookup(&t, cl, re0, s.mach);
            for d in [-eps, eps] {
                let q = lookup(&t, cl, re0, s.mach + d);
                prop_assert!(close(q.cd, at.cd) && close(q.cm, at.cm), "Mach {} {:+e}", s.mach, d);
            }
        }
    }

    #[test]
    fn slopes_are_the_cl_derivatives(t in table(), cl in -1.0f64..2.5, lre in 4.5f64..7.5, mach in -0.1f64..0.8) {
        let re = 10f64.powf(lre);
        let h = 1e-6;
        let near_row = t.iter().flat_map(|s| s.cl.iter()).any(|&c| (c - cl).abs() < 1e-4);
        prop_assume!(!near_row);
        let p = lookup(&t, cl, re, mach);
        let (up, down) = (lookup(&t, cl + h, re, mach), lookup(&t, cl - h, re, mach));
        let fd_cd = (up.cd - down.cd) / (2.0 * h);
        let fd_cm = (up.cm - down.cm) / (2.0 * h);
        prop_assert!((fd_cd - p.dcd_dcl).abs() <= 1e-9 * (1.0 + p.dcd_dcl.abs()), "cd {} vs {}", fd_cd, p.dcd_dcl);
        prop_assert!((fd_cm - p.dcm_dcl).abs() <= 1e-9 * (1.0 + p.dcm_dcl.abs()), "cm {} vs {}", fd_cm, p.dcm_dcl);
        let (lo, hi) = bounds(&t, |s| &s.cl);
        if cl > hi || cl < lo {
            prop_assert!(p.dcd_dcl == 0.0 && p.dcm_dcl == 0.0 && p.clamped.cl);
        }
    }
}
