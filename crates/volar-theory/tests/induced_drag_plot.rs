//! T414: the induced-drag page's plot and its claims, on the AR 8
//! elliptic wing (one strip per section interval).
//!
//! - The committed `docs/theory/induced-drag.svg` is exactly what
//!   `cargo run -p volar-theory --bin theory-plots` writes, and every
//!   plotted point equals a fresh solve (to the SVG's rounding).
//! - Trefftz-plane `e` is above Munk's bound 1 on every mesh and the
//!   excess halves with each doubling of the strips (first order: 0.162,
//!   0.081, 0.039, 0.019, 0.0086, 0.0035 for 4 to 128 intervals); it does
//!   not depend on α (the Trefftz sum is quadratic in the circulation).
//! - The near-field (vortex-force) drag is below the Trefftz drag by an
//!   amount that does not shrink with the strips but with the chordwise
//!   vortices: within 1e-4 with one chordwise vortex, 1.2%, 0.60%,
//!   0.41%, 0.33% with 2, 4, 8, 16, at small α; at larger α it falls
//!   further (2.6% at α = 0.2 rad with 4 vortices) as the force direction
//!   and the flat wake part ways.

use std::fs;

use volar_theory::plots::{
    INDUCED_AXES, INDUCED_INTERVALS, elliptic_efficiencies, induced_rows, induced_svg,
    induced_svg_path,
};

#[test]
fn committed_plot_is_current() {
    let want = induced_svg(&induced_rows());
    let got = fs::read_to_string(induced_svg_path())
        .unwrap()
        .replace("\r\n", "\n");
    assert!(
        got == want,
        "docs/theory/induced-drag.svg is out of date; run `cargo run -p volar-theory --bin theory-plots`"
    );
}

/// The polyline of `series`, in plot units (x = log2 intervals).
fn series(svg: &str, name: &str) -> Vec<(f64, f64)> {
    let (x0, x1, y0, y1) = INDUCED_AXES;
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
            (
                x0 + (px - 70.0) / 550.0 * (x1 - x0),
                y1 - (py - 20.0) / 340.0 * (y1 - y0),
            )
        })
        .collect()
}

#[test]
fn plotted_points_are_fresh_solves() {
    let rows = induced_rows();
    let svg = induced_svg(&rows);
    let (far, near) = (series(&svg, "far"), series(&svg, "near"));
    assert_eq!(far.len(), INDUCED_INTERVALS.len());
    // 0.0005 px is 4.6e-6 in log2 and 3e-7 in e.
    for ((r, f), n) in rows.iter().zip(&far).zip(&near) {
        let x = (r.intervals as f64).log2();
        assert!((f.0 - x).abs() < 5e-6 && (n.0 - x).abs() < 5e-6);
        assert!((f.1 - r.far).abs() < 5e-7, "{}: far", r.intervals);
        assert!((n.1 - r.near).abs() < 5e-7, "{}: near", r.intervals);
    }
}

#[test]
fn trefftz_efficiency_tends_to_munk_from_above() {
    let rows = induced_rows();
    for w in rows.windows(2) {
        let (a, b) = (w[0].far - 1.0, w[1].far - 1.0);
        assert!(b > 0.0 && (0.4..0.55).contains(&(b / a)), "{w:?}");
        assert!(w[1].near > w[1].far && w[0].near > w[0].far, "{w:?}");
    }
    assert!((rows[0].far - 1.1623).abs() < 1e-4, "{:?}", rows[0]);
    assert!((rows[5].far - 1.0035).abs() < 1e-4, "{:?}", rows[5]);
    // Independent of alpha.
    let (lo, _) = elliptic_efficiencies(32, 4, 0.01);
    let (hi, _) = elliptic_efficiencies(32, 4, 0.2);
    assert!((lo / hi - 1.0).abs() < 1e-6, "{lo} {hi}");
}

#[test]
fn near_field_gap_follows_the_chordwise_vortices() {
    // CD_near / CD_far = (e_far / e_near) (CL_near / CL_far)², and the two
    // CL differ by 2e-5 at alpha 0.01: compare the efficiencies.
    let gap = |nc: u32| {
        let (far, near) = elliptic_efficiencies(32, nc, 0.01);
        1.0 - far / near
    };
    let gaps: Vec<f64> = [1, 2, 4, 8, 16].iter().map(|&nc| gap(nc)).collect();
    println!("near-field drag gap for 1, 2, 4, 8, 16 chordwise vortices: {gaps:?}");
    assert!(gaps[0].abs() < 1e-4, "{gaps:?}");
    for w in gaps[1..].windows(2) {
        assert!(w[1] > 0.0 && w[1] < w[0], "{gaps:?}");
    }
    assert!((0.011..0.013).contains(&gaps[1]) && (0.003..0.0035).contains(&gaps[4]));
    // Mesh-independent along the span.
    let (f8, n8) = elliptic_efficiencies(8, 4, 0.01);
    assert!(((1.0 - f8 / n8) / gaps[2] - 1.0).abs() < 0.03);
}
