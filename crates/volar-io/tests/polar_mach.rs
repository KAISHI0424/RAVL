//! T1071: polar lookup across Mach numbers. At a set's Mach number
//! `lookup_mach` equals `lookup` bit for bit; halfway between two Mach
//! numbers it is the mean of the two lookups; outside the Mach range, with
//! no sets, or where a needed Mach number's lookup fails, the exact
//! message; a property test keeps every result between its two Mach
//! neighbours' values.

use proptest::prelude::*;
use volar_io::polar::{
    LookupError, MachLookupError, PolarSet, lookup, lookup_mach, read_polar_csv,
};

const CSV: &str = "re,mach,alpha,cl,cd,cm\n\
                   1e5,0,-4,-0.40,0.014,-0.010\n1e5,0,8,0.90,0.020,-0.030\n\
                   1e7,0,-4,-0.44,0.006,-0.012\n1e7,0,8,0.98,0.009,-0.034\n\
                   1e5,0.4,-4,-0.44,0.015,-0.011\n1e5,0.4,8,0.98,0.022,-0.033\n\
                   1e7,0.4,-4,-0.48,0.007,-0.013\n1e7,0.4,8,1.07,0.010,-0.037\n\
                   1e6,0.7,-2,-0.30,0.009,-0.015\n1e6,0.7,4,0.70,0.012,-0.040\n";

fn sets() -> Vec<PolarSet> {
    read_polar_csv(CSV).unwrap()
}

#[test]
fn at_a_sets_mach_it_is_lookup() {
    let sets = sets();
    for (m, re) in [(0.0, 1e6), (0.0, 1e5), (0.4, 3e6), (0.7, 1e6)] {
        for a in [-2.0, 0.0, 1.5, 4.0] {
            assert_eq!(
                lookup_mach(&sets, m, re, a).unwrap(),
                lookup(&sets, m, re, a).unwrap(),
                "Mach {m} Re {re} alpha {a}"
            );
        }
    }
}

#[test]
fn halfway_is_the_mean() {
    let sets = sets();
    for (re, a) in [(1e5, 0.0), (1e6, 3.0), (1e7, -4.0)] {
        let (lo, hi) = (
            lookup(&sets, 0.0, re, a).unwrap(),
            lookup(&sets, 0.4, re, a).unwrap(),
        );
        let mid = lookup_mach(&sets, 0.2, re, a).unwrap();
        for (m, x, y) in [
            (mid.cl, lo.cl, hi.cl),
            (mid.cd, lo.cd, hi.cd),
            (mid.cm, lo.cm, hi.cm),
        ] {
            assert!(
                (m - 0.5 * (x + y)).abs() <= 1e-15 * (x.abs() + y.abs()),
                "{m} {x} {y}"
            );
        }
    }
}

#[test]
fn refusals_are_exact() {
    let sets = sets();
    let e = lookup_mach(&sets, 0.8, 1e6, 0.0).unwrap_err();
    assert_eq!(
        e,
        MachLookupError::OutsideMach {
            mach: 0.8,
            first: 0.0,
            last: 0.7
        }
    );
    assert_eq!(
        e.to_string(),
        "Mach 0.8 is outside the polars' range 0 to 0.7"
    );
    assert!(matches!(
        lookup_mach(&sets, f64::NAN, 1e6, 0.0),
        Err(MachLookupError::OutsideMach { .. })
    ));
    assert_eq!(
        lookup_mach(&[], 0.0, 1e6, 0.0),
        Err(MachLookupError::NoSets)
    );
    assert_eq!(MachLookupError::NoSets.to_string(), "no polars");
    // Between 0.4 and 0.7 the 0.7 sets cover only Re 1e6.
    let e = lookup_mach(&sets, 0.55, 3e6, 0.0).unwrap_err();
    assert_eq!(
        e,
        MachLookupError::At {
            mach: 0.7,
            error: LookupError::OutsideReynolds {
                reynolds: 3e6,
                first: 1e6,
                last: 1e6
            }
        }
    );
    assert_eq!(
        e.to_string(),
        "at Mach 0.7: Reynolds number 3000000 is outside the polars' range 1000000 to 1000000"
    );
    // An alpha outside the 0.7 set.
    let e = lookup_mach(&sets, 0.55, 1e6, 6.0).unwrap_err();
    assert!(
        matches!(e, MachLookupError::At { mach, error: LookupError::Alpha { .. } } if mach == 0.4 || mach == 0.7),
        "{e:?}"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]
    #[test]
    fn between_its_mach_neighbours(m in 0.0f64..0.4, re in 1e5f64..1e7, a in -4.0f64..8.0) {
        let sets = sets();
        let got = lookup_mach(&sets, m, re, a).unwrap();
        let (lo, hi) = (lookup(&sets, 0.0, re, a).unwrap(), lookup(&sets, 0.4, re, a).unwrap());
        for (g, x, y) in [(got.cl, lo.cl, hi.cl), (got.cd, lo.cd, hi.cd), (got.cm, lo.cm, hi.cm)] {
            let tol = 1e-15 * (x.abs() + y.abs());
            prop_assert!(g >= x.min(y) - tol && g <= x.max(y) + tol, "{} not in {} {}", g, x, y);
        }
    }
}
