//! T477: the plate-interference page's plot.
//!
//! - The committed `docs/theory/plate-interference.svg` is exactly what
//!   `cargo run -p volar-theory --bin theory-plots` writes.
//! - Every lattice point equals a fresh pair of solves at N 32 and every
//!   curve point the lumped-vortex share (to the SVG's 0.0005-pixel
//!   rounding).
//! - The rows show what the page says: the lattice share is within 1e-4
//!   of the reference (the span gap cancels in the share), the leading
//!   plate carries more, and reversing the stagger swaps the plates.

use std::fs;
use std::sync::OnceLock;

use volar_theory::analytic::plates_flat_2d;
use volar_theory::plots::{
    INTERFERENCE_AXES, INTERFERENCE_GAPS, INTERFERENCE_STAGGERS, interference_rows,
    interference_share, interference_svg, interference_svg_path,
};

/// The rows, solved once for all tests of this file.
fn rows() -> &'static Vec<Vec<f64>> {
    static ROWS: OnceLock<Vec<Vec<f64>>> = OnceLock::new();
    ROWS.get_or_init(interference_rows)
}

#[test]
fn committed_plot_is_current() {
    let want = interference_svg(rows());
    let got = fs::read_to_string(interference_svg_path())
        .unwrap()
        .replace("\r\n", "\n");
    assert!(
        got == want,
        "docs/theory/plate-interference.svg is out of date; run `cargo run -p volar-theory --bin theory-plots`"
    );
}

/// The polyline of `series`, in plot units.
fn series(svg: &str, name: &str) -> Vec<(f64, f64)> {
    let (x0, x1, y0, y1) = INTERFERENCE_AXES;
    let line = svg
        .lines()
        .find(|l| l.contains(&format!("data-series=\"{name}\"")))
        .unwrap();
    let pts = line
        .split("points=\"")
        .nth(1)
        .unwrap()
        .trim_end_matches("\"/>");
    pts.split(' ')
        .map(|xy| {
            let (x, y) = xy.split_once(',').unwrap();
            let (px, py): (f64, f64) = (x.parse().unwrap(), y.parse().unwrap());
            // Scales: x 70..620 px, y 20..360 px (see plots.rs).
            (
                x0 + (px - 70.0) / 550.0 * (x1 - x0),
                y1 - (py - 20.0) / 340.0 * (y1 - y0),
            )
        })
        .collect()
}

#[test]
fn plotted_points_are_fresh() {
    let svg = interference_svg(rows());
    // 0.0005 px is 1.8e-6 across and 5.9e-7 up.
    for (&g, row) in INTERFERENCE_GAPS.iter().zip(rows()) {
        let pts = series(&svg, &format!("lattice-gap-{g}"));
        assert_eq!(pts.len(), INTERFERENCE_STAGGERS.len());
        for ((&st, &v), (x, y)) in INTERFERENCE_STAGGERS.iter().zip(row).zip(&pts) {
            assert!((x - st).abs() < 2e-6 && (y - v).abs() < 1e-6, "{g} {st}");
        }
        let curve = series(&svg, &format!("reference-gap-{g}"));
        assert_eq!(curve.len(), 41);
        for (x, y) in curve {
            // The stagger's rounding moves the share by at most 0.13 x 1.8e-6.
            assert!((y - interference_share(x, g)).abs() < 1e-6, "{g} {x}");
        }
    }
}

#[test]
fn rows_show_the_interference() {
    for (&g, row) in INTERFERENCE_GAPS.iter().zip(rows()) {
        for (&st, &v) in INTERFERENCE_STAGGERS.iter().zip(row) {
            let r = interference_share(st, g);
            assert!((v - r).abs() < 1e-4, "gap {g} stagger {st}: {v} {r}");
        }
        // The leading plate carries more; zero stagger shares equally.
        assert!(row.windows(2).all(|w| w[1] > w[0]), "{row:?}");
        assert!((row[2] - 0.5).abs() < 1e-9, "{row:?}");
        // Reversing the stagger swaps the plates (a z flip of the pair).
        for k in 0..2 {
            assert!((row[k] + row[4 - k] - 1.0).abs() < 1e-9, "{row:?}");
        }
    }
    // A closer pair interferes more.
    assert!(rows()[0][4] > rows()[1][4]);
    // The share at 0.5 c stagger, 0.5 c gap (T474: 0.6101 with 200 panels).
    assert!((interference_share(0.5, 0.5) - 0.6101).abs() < 2e-4);
    // The page's totals: 9.185 unstaggered, 10.098 at 0.5 c stagger (gap 0.5).
    let total = |st: f64| {
        let r = plates_flat_2d(&[(0.0, 0.0), (st, -0.5)], None, 200);
        r[0].0 + r[1].0
    };
    assert!((total(0.0) - 9.185).abs() < 1e-3 && (total(0.5) - 10.098).abs() < 1e-3);
}
