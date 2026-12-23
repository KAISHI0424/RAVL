//! T133: the CD(CL) polar page's plot and the polar's shape.
//!
//! - The committed `docs/theory/cdcl-polars.svg` is exactly what
//!   `cargo run -p volar-theory --bin theory-plots` writes, so the plotted
//!   points come from VOLAR's port of AVL's `CDCL`.
//! - Every point on each drawn curve equals `cdcl` at that CL (to the SVG's
//!   0.001-pixel rounding).
//! - Between the three defining points the polar is the two parabolas AVL's
//!   documentation describes: zero slope at the drag minimum, through the
//!   points, continuous at the stall joins.

use std::fs;

use volar_aero::cdcl;
use volar_theory::plots::{POLAR_POINTS, cdcl_svg, cdcl_svg_path, polar_curve, sample_polars};

#[test]
fn sample_polars_are_the_three_in_avls_samples() {
    let p = sample_polars();
    let got: Vec<(&str, [f64; 6])> = p.iter().map(|s| (s.label.as_str(), s.polar)).collect();
    assert_eq!(
        got,
        [
            (
                "testcdcl-section.avl, WING section 1",
                [-0.5, 0.05, 0.3, 0.008, 1.5, 0.05]
            ),
            (
                "testcdcl-section.avl, WING section 2",
                [-0.4, 0.06, 0.3, 0.010, 1.2, 0.06]
            ),
            (
                "testcdcl_surface.avl, WING (surface default)",
                [-0.5, 0.05, 0.3, 0.008, 1.5, 0.05]
            ),
        ]
    );
}

#[test]
fn committed_plot_is_current() {
    let want = cdcl_svg(&sample_polars());
    let got = fs::read_to_string(cdcl_svg_path())
        .unwrap()
        .replace("\r\n", "\n");
    assert!(
        got == want,
        "docs/theory/cdcl-polars.svg is out of date; run `cargo run -p volar-theory --bin theory-plots`"
    );
}

/// Parse the polylines back to pixel coordinates.
fn polylines(svg: &str) -> Vec<Vec<(f64, f64)>> {
    svg.lines()
        .filter(|l| l.starts_with("<polyline"))
        .map(|l| {
            let pts = l
                .split("points=\"")
                .nth(1)
                .unwrap()
                .trim_end_matches("\"/>");
            pts.split(' ')
                .map(|xy| {
                    let (x, y) = xy.split_once(',').unwrap();
                    (x.parse().unwrap(), y.parse().unwrap())
                })
                .collect()
        })
        .collect()
}

#[test]
fn drawn_points_are_cdcl_values() {
    let polars = sample_polars();
    let lines = polylines(&cdcl_svg(&polars));
    assert_eq!(lines.len(), polars.len());
    // The plot's scales (see plots.rs): CD 0..0.12 over x 70..620, CL 2..-1
    // over y 20..360.
    let cd_of = |x: f64| (x - 70.0) / 550.0 * 0.12;
    let cl_of = |y: f64| 2.0 - (y - 20.0) / 340.0 * 3.0;
    for (p, line) in polars.iter().zip(&lines) {
        assert!(
            line.len() > POLAR_POINTS / 2,
            "{}: {} points",
            p.label,
            line.len()
        );
        for &(x, y) in line {
            let (cd, cl) = (cd_of(x), cl_of(y));
            let (want, slope) = cdcl(&p.polar, cl).unwrap();
            // 0.0005 px in x is 1.1e-7 in CD; the CL rounding moves CD by at
            // most slope * 4.4e-6.
            let tol = 1.2e-7 + slope.abs() * 4.5e-6;
            assert!(
                (cd - want).abs() <= tol,
                "{}: CL {cl}: CD {cd} vs {want}",
                p.label
            );
        }
    }
}

#[test]
fn polar_is_two_parabolas_through_the_points() {
    for p in sample_polars() {
        let [clneg, cdneg, cl0, cd0, clpos, cdpos] = p.polar;
        // Through the three points.
        for (cl, cd) in [(clneg, cdneg), (cl0, cd0), (clpos, cdpos)] {
            assert!(
                (cdcl(&p.polar, cl).unwrap().0 - cd).abs() <= 1e-15,
                "{}",
                p.label
            );
        }
        // Zero slope at the minimum, and the minimum is the least drag.
        assert_eq!(cdcl(&p.polar, cl0).unwrap().1, 0.0);
        for (cd, _) in polar_curve(&p.polar) {
            assert!(cd >= cd0 - 1e-15);
        }
        // Parabolas in between: CD = CDmin + (CDx - CDmin) ((CL - CL0) / (CLx - CL0))².
        for i in 1..100 {
            let t = f64::from(i) / 100.0;
            let up = cl0 + t * (clpos - cl0);
            let dn = cl0 + t * (clneg - cl0);
            let want_up = cd0 + (cdpos - cd0) * t * t;
            let want_dn = cd0 + (cdneg - cd0) * t * t;
            assert!((cdcl(&p.polar, up).unwrap().0 - want_up).abs() <= 1e-15);
            assert!((cdcl(&p.polar, dn).unwrap().0 - want_dn).abs() <= 1e-15);
        }
        // Continuous at the stall joins.
        for cl in [clneg, clpos] {
            let a = cdcl(&p.polar, cl - 1e-9).unwrap().0;
            let b = cdcl(&p.polar, cl + 1e-9).unwrap().0;
            assert!(
                (a - b).abs() <= 1e-9,
                "{}: jump {:e} at CL {cl}",
                p.label,
                a - b
            );
        }
    }
}

/// Slopes on both sides of each stall join, from `cdcl` itself. Each branch's
/// slope is linear in CL, so it is extrapolated to the join exactly from two
/// points on that branch.
fn join_slopes(polar: &[f64; 6]) -> [(f64, f64, f64); 2] {
    let [clneg, _, _, _, clpos, _] = *polar;
    let s = |cl: f64| cdcl(polar, cl).unwrap().1;
    let extrapolate = |a: f64, b: f64, at: f64| s(a) + (s(b) - s(a)) / (b - a) * (at - a);
    // At CLneg cdcl is on the parabola; the stall side is below.
    let neg_below = extrapolate(clneg - 0.2, clneg - 0.1, clneg);
    let neg_above = s(clneg);
    // At CLpos cdcl is on the stall side; the parabola is below.
    let pos_below = extrapolate(clpos - 0.2, clpos - 0.1, clpos);
    let pos_above = s(clpos);
    [(clneg, neg_below, neg_above), (clpos, pos_below, pos_above)]
}

/// T148: the jump table in `docs/theory/cdcl-drag-polar.md` lists, for every
/// sample polar and both joins, the slope below and above the join and the
/// jump; each listed number is recomputed from `cdcl` to 1e-12.
#[test]
fn slope_jump_table_matches_cdcl() {
    let page =
        fs::read_to_string(volar_testdata::workspace_root().join("docs/theory/cdcl-drag-polar.md"))
            .unwrap()
            .replace("\r\n", "\n");
    // Rows: | label | join | CL | slope below | slope above | jump | ratio |
    let rows: Vec<Vec<String>> = page
        .lines()
        .map(str::trim_start)
        .filter(|l| l.starts_with("| testcdcl"))
        .map(|l| {
            l.trim_matches('|')
                .split('|')
                .map(|c| c.trim().to_string())
                .collect()
        })
        .collect();
    let polars = sample_polars();
    assert_eq!(rows.len(), 2 * polars.len(), "one row per join per polar");
    for (k, p) in polars.iter().enumerate() {
        let slopes = join_slopes(&p.polar);
        let cl0 = p.polar[2];
        for (j, (name, (cl, below, above))) in ["CLneg", "CLpos"].iter().zip(slopes).enumerate() {
            let r = &rows[2 * k + j];
            let num = |i: usize| r[i].replace('−', "-").parse::<f64>().unwrap();
            assert_eq!(r[0], p.label);
            assert_eq!(r[1], *name);
            assert_eq!(num(2), cl);
            for (i, want) in [(3, below), (4, above), (5, above - below)] {
                assert!(
                    (num(i) - want).abs() <= 1e-12,
                    "{} {name} column {i}: {} vs {want:.13}",
                    p.label,
                    r[i]
                );
            }
            // The stall-side slope is the parabola's divided by |CL - CL0|.
            let (parabola, stall) = if j == 0 {
                (above, below)
            } else {
                (below, above)
            };
            let delta = (cl - cl0).abs();
            assert!(
                (stall - parabola / delta).abs() <= 1e-15,
                "{} {name}",
                p.label
            );
            assert!(
                (num(6) - delta).abs() <= 1e-15,
                "{} {name} |CL - CL0|",
                p.label
            );
            if delta != 1.0 {
                assert!((above - below).abs() > 1e-6, "{} {name}: no jump", p.label);
            }
        }
    }
}
