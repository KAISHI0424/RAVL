//! T1067: polar lookup. At every row's alpha `at_alpha` returns the row
//! bit for bit; between rows it is linear (a midpoint is the mean of its
//! neighbours); outside the range it is refused with the exact message;
//! a property test keeps every result between its neighbours.

use proptest::prelude::*;
use volar_io::polar::{OutsidePolar, PolarPoint, XfoilPolar, read_xfoil_polar};

const POLAR: &str = "alpha CL CD CDp CM\n\
                     -4 -0.43 0.0071 0.002 -0.011\n\
                     -1.5 -0.16 0.0058 0.001 -0.004\n\
                     0 0 0.0054 0.0009 0\n\
                     2.25 0.24 0.0059 0.0011 0.006\n\
                     8 0.83 0.0102 0.004 0.019\n";

#[test]
fn rows_are_returned_bit_for_bit() {
    let p = read_xfoil_polar(POLAR).unwrap();
    assert_eq!(p.alpha_range(), (-4.0, 8.0));
    for r in &p.rows {
        let got = p.at_alpha(r[0]).unwrap();
        assert_eq!(
            got,
            PolarPoint {
                cl: r[1],
                cd: r[2],
                cm: r[4]
            }
        );
    }
}

#[test]
fn midpoints_are_the_mean_and_other_points_are_linear() {
    let p = read_xfoil_polar(POLAR).unwrap();
    for w in p.rows.windows(2) {
        let (lo, hi) = (&w[0], &w[1]);
        let mid = p.at_alpha(0.5 * (lo[0] + hi[0])).unwrap();
        for (got, k) in [(mid.cl, 1), (mid.cd, 2), (mid.cm, 4)] {
            let want = 0.5 * (lo[k] + hi[k]);
            assert!(
                (got - want).abs() <= 4.0 * f64::EPSILON * want.abs().max(1e-3),
                "{got} vs {want}"
            );
        }
        let q = lo[0] + 0.25 * (hi[0] - lo[0]);
        let at = p.at_alpha(q).unwrap();
        let want = lo[1] + 0.25 * (hi[1] - lo[1]);
        assert!((at.cl - want).abs() <= 1e-15, "{} vs {want}", at.cl);
    }
}

#[test]
fn outside_the_range_is_refused() {
    let p = read_xfoil_polar(POLAR).unwrap();
    assert_eq!(
        p.at_alpha(8.000_000_1).unwrap_err().to_string(),
        "alpha 8.0000001 is outside the polar's range -4 to 8"
    );
    assert_eq!(
        p.at_alpha(-5.0).unwrap_err(),
        OutsidePolar {
            alpha: -5.0,
            first: -4.0,
            last: 8.0
        }
    );
    assert_eq!(
        p.at_alpha(f64::NAN).unwrap_err().to_string(),
        "alpha NaN is outside the polar's range -4 to 8"
    );
    // A one-point polar answers its own alpha only.
    let one = read_xfoil_polar("alpha CL CD CM\n3 0.3 0.006 0.01\n").unwrap();
    assert_eq!(one.at_alpha(3.0).unwrap().cl, 0.3);
    assert!(one.at_alpha(3.1).is_err());
}

fn polar_of(rows: &[(f64, f64, f64, f64)]) -> XfoilPolar {
    XfoilPolar {
        name: None,
        mach: None,
        reynolds: None,
        ncrit: None,
        columns: ["alpha", "CL", "CD", "CM"].map(String::from).to_vec(),
        rows: rows.iter().map(|&(a, l, d, m)| vec![a, l, d, m]).collect(),
    }
}

proptest! {
    #[test]
    fn results_lie_between_their_neighbours(
        pts in prop::collection::vec((0.01f64..3.0, -2.0f64..2.0, 0.0f64..0.2, -0.3f64..0.3), 2..12),
        frac in 0.0f64..1.0,
    ) {
        let mut a = -10.0;
        let rows: Vec<(f64, f64, f64, f64)> = pts
            .iter()
            .map(|&(s, l, d, m)| {
                a += s;
                (a, l, d, m)
            })
            .collect();
        let p = polar_of(&rows);
        let (first, last) = p.alpha_range();
        let alpha = first + frac * (last - first);
        let got = p.at_alpha(alpha).unwrap();
        let i = rows.iter().position(|r| r.0 >= alpha).unwrap();
        let (lo, hi) = if i == 0 { (rows[0], rows[0]) } else { (rows[i - 1], rows[i]) };
        for (g, a, b) in [(got.cl, lo.1, hi.1), (got.cd, lo.2, hi.2), (got.cm, lo.3, hi.3)] {
            let tol = 1e-15 * (a.abs() + b.abs());
            prop_assert!(g >= a.min(b) - tol && g <= a.max(b) + tol, "{} not in [{}, {}]", g, a, b);
        }
    }
}
