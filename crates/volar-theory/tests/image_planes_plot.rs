//! T420: the image-planes page's ground-effect plot.
//!
//! - The committed `docs/theory/ground-effect.svg` is exactly what
//!   `cargo run -p volar-theory --bin theory-plots` writes.
//! - Every plotted lattice point equals a fresh solve of the T417 wing at
//!   that height (to the SVG's 0.0005-pixel rounding), and the dashed
//!   curve is Wieselsberger's factor.
//! - The rows show what the page says: the ground raises the lift and cuts
//!   the induced drag, both tending to free air, and Wieselsberger's
//!   formula crosses 1 near h/b 0.7 (outside its range).

use std::fs;

use volar_theory::plots::{
    GROUND_AXES, GROUND_HEIGHTS, ground_rows, ground_svg, ground_svg_path, wieselsberger_factor,
};

#[test]
fn committed_plot_is_current() {
    let want = ground_svg(&ground_rows());
    let got = fs::read_to_string(ground_svg_path())
        .unwrap()
        .replace("\r\n", "\n");
    assert!(
        got == want,
        "docs/theory/ground-effect.svg is out of date; run `cargo run -p volar-theory --bin theory-plots`"
    );
}

/// The polyline of `series`, in plot units.
fn series(svg: &str, name: &str) -> Vec<(f64, f64)> {
    let (x0, x1, y0, y1) = GROUND_AXES;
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
fn plotted_points_are_fresh_solves() {
    let rows = ground_rows();
    let svg = ground_svg(&rows);
    let (lift, drag) = (series(&svg, "lift"), series(&svg, "drag"));
    assert_eq!(lift.len(), GROUND_HEIGHTS.len());
    assert_eq!(drag.len(), GROUND_HEIGHTS.len());
    // 0.0005 px is 1.5e-6 in h/b and 1.8e-6 in the ratio.
    for ((r, l), d) in rows.iter().zip(&lift).zip(&drag) {
        assert!((l.0 - r.hb).abs() < 2e-6 && (d.0 - r.hb).abs() < 2e-6);
        assert!((l.1 - r.lift).abs() < 2e-6, "h/b {}: lift", r.hb);
        assert!((d.1 - r.drag).abs() < 2e-6, "h/b {}: drag", r.hb);
    }
    for (hb, f) in series(&svg, "wieselsberger") {
        // The h/b rounding moves the factor by its slope times 1.5e-6.
        let slope = (wieselsberger_factor(hb + 1e-6) - wieselsberger_factor(hb - 1e-6)) / 2e-6;
        let tol = 2e-6 + slope.abs() * 1.5e-6;
        assert!((f - wieselsberger_factor(hb)).abs() < tol, "h/b {hb}");
    }
}

#[test]
fn rows_show_ground_effect() {
    let rows = ground_rows();
    for w in rows.windows(2) {
        assert!(w[1].lift < w[0].lift && w[1].drag > w[0].drag, "{w:?}");
    }
    for r in &rows {
        assert!(r.lift > 1.0 && r.drag < 1.0, "{r:?}");
    }
    // T417's values at h/b 0.1: lift x1.225, drag 4% off Wieselsberger.
    let r = rows[0];
    assert!((r.lift - 1.225).abs() < 1e-3, "{r:?}");
    assert!(
        (r.drag / wieselsberger_factor(0.1) - 1.0).abs() < 0.05,
        "{r:?}"
    );
    // Wieselsberger's factor passes 1 between h/b 0.6 and 0.8.
    assert!(wieselsberger_factor(0.6) < 1.0 && wieselsberger_factor(0.8) > 1.0);
}
