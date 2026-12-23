//! T1069: polar lookup across Reynolds numbers. At a set's Reynolds
//! number `lookup` equals that set's own lookup bit for bit; halfway in
//! log(Re) it is the mean of the two sets; outside the Reynolds range,
//! for an unknown Mach number, a non-positive Re or an alpha outside a
//! needed set the exact message; a property test keeps every result
//! between the two neighbouring sets' values.

use proptest::prelude::*;
use volar_io::polar::{LookupError, PolarSet, lookup, read_polar_csv};

const CSV: &str = "re,mach,alpha,cl,cd,cm\n\
                   1e5,0,-2,-0.18,0.012,-0.002\n\
                   1e5,0,0,0,0.011,0\n\
                   1e5,0,4,0.38,0.014,0.004\n\
                   1e6,0,-2,-0.21,0.0056,-0.0026\n\
                   1e6,0,1,0.11,0.0055,0.0013\n\
                   1e6,0,6,0.66,0.0078,0.0081\n\
                   1e7,0,-3,-0.33,0.0048,-0.004\n\
                   1e7,0,8,0.9,0.0071,0.011\n\
                   1e6,0.5,0,0,0.006,0\n\
                   1e6,0.5,2,0.25,0.0062,0.002\n";

fn sets() -> Vec<PolarSet> {
    read_polar_csv(CSV).unwrap()
}

#[test]
fn at_a_sets_reynolds_number_it_is_that_set() {
    let sets = sets();
    for s in &sets {
        for &a in &[
            s.alpha[0],
            0.5 * (s.alpha[0] + s.alpha[1]),
            s.alpha[s.alpha.len() - 1],
        ] {
            assert_eq!(
                lookup(&sets, s.mach, s.reynolds, a).unwrap(),
                s.at_alpha(a).unwrap()
            );
        }
    }
}

#[test]
fn halfway_in_log_re_is_the_mean() {
    let sets = sets();
    // sqrt(1e5 * 1e6) is halfway in log(Re).
    let re = (1e5f64 * 1e6).sqrt();
    let got = lookup(&sets, 0.0, re, 0.0).unwrap();
    let (a, b) = (
        sets[0].at_alpha(0.0).unwrap(),
        sets[1].at_alpha(0.0).unwrap(),
    );
    for (g, x, y) in [
        (got.cl, a.cl, b.cl),
        (got.cd, a.cd, b.cd),
        (got.cm, a.cm, b.cm),
    ] {
        let want = 0.5 * (x + y);
        assert!(
            (g - want).abs() <= 1e-15 * want.abs().max(1e-3),
            "{g} vs {want}"
        );
    }
    // The Mach 0.5 set is not mixed in.
    assert_eq!(
        lookup(&sets, 0.5, 1e6, 1.0).unwrap(),
        sets[3].at_alpha(1.0).unwrap()
    );
}

#[test]
fn exact_errors() {
    let sets = sets();
    let e = |m: f64, r: f64, a: f64| lookup(&sets, m, r, a).unwrap_err().to_string();
    assert_eq!(e(0.3, 1e6, 0.0), "no polar for Mach 0.3");
    assert_eq!(e(0.0, 0.0, 0.0), "Reynolds number 0 is not positive");
    assert_eq!(e(0.0, f64::NAN, 0.0), "Reynolds number NaN is not positive");
    assert_eq!(
        e(0.0, 2e7, 0.0),
        "Reynolds number 20000000 is outside the polars' range 100000 to 10000000"
    );
    assert_eq!(
        e(0.0, 5e4, 0.0),
        "Reynolds number 50000 is outside the polars' range 100000 to 10000000"
    );
    // Between 1e5 and 1e6, alpha 5 is outside the 1e5 set (to 4).
    assert_eq!(
        e(0.0, 3e5, 5.0),
        "polar at Re 100000: alpha 5 is outside the polar's range -2 to 4"
    );
    assert!(matches!(
        lookup(&sets, 0.0, 3e6, 7.0),
        Err(LookupError::Alpha { reynolds, .. }) if reynolds == 1e6
    ));
    // At 1e7 exactly only that set is needed.
    assert_eq!(
        lookup(&sets, 0.0, 1e7, 7.0).unwrap(),
        sets[2].at_alpha(7.0).unwrap()
    );
}

proptest! {
    #[test]
    fn results_lie_between_the_neighbouring_sets(
        lre in 5.0f64..7.0,
        alpha in -2.0f64..4.0,
    ) {
        let sets = sets();
        let re = 10f64.powf(lre);
        let got = lookup(&sets, 0.0, re, alpha).unwrap();
        let (lo, hi) = if re < 1e6 { (&sets[0], &sets[1]) } else { (&sets[1], &sets[2]) };
        let (a, b) = (lo.at_alpha(alpha).unwrap(), hi.at_alpha(alpha).unwrap());
        for (g, x, y) in [(got.cl, a.cl, b.cl), (got.cd, a.cd, b.cd), (got.cm, a.cm, b.cm)] {
            let tol = 1e-15 * (x.abs() + y.abs());
            prop_assert!(g >= x.min(y) - tol && g <= x.max(y) + tol, "{} not in [{}, {}]", g, x, y);
        }
    }
}
