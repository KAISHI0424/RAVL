//! Profile drag from AVL's 3-point CD(CL) polar (the `CDCL` keyword).

use std::fmt;

/// The polar's CL values are not strictly increasing (`CLneg < CLmin < CLpos`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolarOrderError;

impl fmt::Display for PolarOrderError {
    /// AVL's message.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("* CDCL: input CL data out of order")
    }
}

impl std::error::Error for PolarOrderError {}

/// AVL's stall drag rise: CD grows by `CDINC` over `CLINC` beyond a stall point.
const CLINC: f64 = 0.2;
const CDINC: f64 = 0.05;

/// Profile drag `cd` and its slope `dcd/dcl` at `cl`, from the polar
/// `[CLneg, CDneg, CLmin, CDmin, CLpos, CDpos]` as written after `CDCL`.
///
/// Between the points the polar is two parabolas with zero slope at CLmin;
/// beyond CLneg and CLpos the drag rises quadratically. AVL prints the error's
/// message and uses zero drag when the CL values are out of order.
///
/// AVL quirk, kept: the code's comments say the slopes match at the stall
/// joins, but the drag is continuous there while the slope is not. On the
/// stall side of CLpos the slope is the parabola's slope divided by
/// (CLpos - CLmin), and likewise at CLneg with (CLmin - CLneg) (they match
/// only when that difference is 1).
// Ported from AVL 3.52 cdcl.f: CDCL
pub fn cdcl(polar: &[f64; 6], cl: f64) -> Result<(f64, f64), PolarOrderError> {
    let [clmin, cdmin, cl0, cd0, clmax, cdmax] = *polar;
    if clmax <= cl0 || cl0 <= clmin {
        return Err(PolarOrderError);
    }

    // Matching parameters that make the slopes smooth at the stall joins.
    let cdx1 = 2.0 * (cdmin - cd0) * (clmin - cl0) / ((clmin - cl0) * (clmin - cl0));
    let cdx2 = 2.0 * (cdmax - cd0) * (clmax - cl0) / ((clmax - cl0) * (clmax - cl0));
    let clfac = 1.0 / CLINC;
    let rise = CDINC * (clfac * clfac);

    Ok(if cl < clmin {
        // Negative stall: slope matches the lower side, quadratic drag rise.
        let cd = cdmin
            + rise * ((cl - clmin) * (cl - clmin))
            + cdx1 * (1.0 - (cl - cl0) / (clmin - cl0));
        let cd_cl = rise * (cl - clmin) * 2.0 - cdx1 / (clmin - cl0);
        (cd, cd_cl)
    } else if cl < cl0 {
        // Lower parabola: zero slope at the minimum-drag point.
        let d2 = (clmin - cl0) * (clmin - cl0);
        let cd = cd0 + (cdmin - cd0) * ((cl - cl0) * (cl - cl0)) / d2;
        let cd_cl = (cdmin - cd0) * (cl - cl0) * 2.0 / d2;
        (cd, cd_cl)
    } else if cl < clmax {
        // Upper parabola: zero slope at the minimum-drag point.
        let d2 = (clmax - cl0) * (clmax - cl0);
        let cd = cd0 + (cdmax - cd0) * ((cl - cl0) * (cl - cl0)) / d2;
        let cd_cl = (cdmax - cd0) * (cl - cl0) * 2.0 / d2;
        (cd, cd_cl)
    } else {
        // Positive stall: slope matches the upper side, quadratic drag rise.
        let cd = cdmax + rise * ((cl - clmax) * (cl - clmax))
            - cdx2 * (1.0 - (cl - cl0) / (clmax - cl0));
        let cd_cl = rise * (cl - clmax) * 2.0 + cdx2 / (clmax - cl0);
        (cd, cd_cl)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use volar_testdata::{parse_probe, probe_text};

    #[test]
    fn bit_identical_to_avl_for_every_probe_row() {
        let text = probe_text("cdcl").unwrap();
        let mut message = false;
        let (mut ok, mut errors) = (0, 0);
        for line in text.lines() {
            if line.starts_with('#') {
                continue;
            }
            if line.trim() == PolarOrderError.to_string() {
                message = true;
                continue;
            }
            let r = &parse_probe(line).unwrap()[0];
            let polar: [f64; 6] = r[..6].try_into().unwrap();
            match cdcl(&polar, r[6]) {
                Ok((cd, cd_cl)) => {
                    assert!(!message, "{r:?}");
                    assert_eq!(cd.to_bits(), r[7].to_bits(), "cd {r:?} got {cd:e}");
                    assert_eq!(cd_cl.to_bits(), r[8].to_bits(), "cd_cl {r:?} got {cd_cl:e}");
                    ok += 1;
                }
                Err(_) => {
                    // AVL printed the message and returned zeros.
                    assert!(message, "{r:?}");
                    assert_eq!((r[7], r[8]), (0.0, 0.0));
                    errors += 1;
                }
            }
            message = false;
        }
        assert_eq!((ok, errors), (288, 144));
    }

    #[test]
    fn values_at_the_points() {
        let p = [-0.5, 0.05, 0.3, 0.008, 1.5, 0.05];
        assert_eq!(cdcl(&p, 0.3), Ok((0.008, 0.0)));
        let (cd, _) = cdcl(&p, -0.5).unwrap();
        assert!((cd - 0.05).abs() <= 1e-17);
        let (cd, _) = cdcl(&p, 1.5).unwrap();
        assert!((cd - 0.05).abs() <= 1e-17);
        for bad in [
            [0.3, 0.05, 0.3, 0.008, 1.5, 0.05],
            [-0.5, 0.05, 1.5, 0.008, 1.5, 0.05],
            [1.5, 0.05, 0.3, 0.008, -0.5, 0.05],
        ] {
            assert_eq!(cdcl(&bad, 0.0), Err(PolarOrderError));
        }
        assert_eq!(
            PolarOrderError.to_string(),
            "* CDCL: input CL data out of order"
        );
    }

    fn polar() -> impl Strategy<Value = [f64; 6]> {
        (
            -1.5f64..0.5,
            0.05f64..1.0,
            0.05f64..1.5,
            0.0f64..0.02,
            0.0f64..0.1,
            0.0f64..0.1,
        )
            .prop_map(|(clneg, d1, d2, cd0, e1, e2)| {
                [clneg, cd0 + e1, clneg + d1, cd0, clneg + d1 + d2, cd0 + e2]
            })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        /// CD is continuous at all three joins, and so is the slope at CLmin.
        /// At the stall joins the slope jumps by exactly AVL's factor.
        #[test]
        fn joins_as_avl_has_them(p in polar()) {
            let h = 1e-9;
            for x in [p[0], p[2], p[4]] {
                let (a, _) = cdcl(&p, x - h).unwrap();
                let (b, _) = cdcl(&p, x).unwrap();
                prop_assert!((a - b).abs() <= 1e-7, "cd jump at {}: {} {}", x, a, b);
            }
            let (_, below) = cdcl(&p, p[2] - h).unwrap();
            let (_, at) = cdcl(&p, p[2]).unwrap();
            prop_assert!(below.abs() <= 1e-6 && at == 0.0);
            // Stall side = parabola side / (distance from CLmin).
            let (_, inside) = cdcl(&p, p[4] - h).unwrap();
            let (_, stall) = cdcl(&p, p[4]).unwrap();
            let want = inside / (p[4] - p[2]);
            prop_assert!((stall - want).abs() <= 1e-6 * (1.0 + want.abs()), "{} {}", stall, want);
            let (_, stall) = cdcl(&p, p[0] - h).unwrap();
            let (_, inside) = cdcl(&p, p[0]).unwrap();
            let want = inside / (p[2] - p[0]);
            prop_assert!((stall - want).abs() <= 1e-6 * (1.0 + want.abs()), "{} {}", stall, want);
        }

        /// The slope matches central finite differences in every region.
        #[test]
        fn slope_matches_finite_differences(p in polar(), t in -1.0f64..2.0) {
            let cl = p[0] - 0.5 + t * (p[4] - p[0] + 1.0);
            let h = 1e-7;
            prop_assume!([p[0], p[2], p[4]].iter().all(|&j| (cl - j).abs() > 2.0 * h));
            let (_, s) = cdcl(&p, cl).unwrap();
            let fd = (cdcl(&p, cl + h).unwrap().0 - cdcl(&p, cl - h).unwrap().0) / (2.0 * h);
            prop_assert!((fd - s).abs() <= 1e-6 * (1.0 + s.abs()), "{} {}", fd, s);
        }

        /// With both outer drags at or above the minimum, the minimum drag is at CLmin.
        #[test]
        fn minimum_drag_at_clmin(p in polar(), cl in -3.0f64..3.0) {
            let (cd, _) = cdcl(&p, cl).unwrap();
            prop_assert!(cd >= p[3] - 1e-15);
        }
    }
}
