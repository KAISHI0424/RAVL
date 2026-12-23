//! T469: the tunnel-corrections page's plot.
//!
//! - The committed `docs/theory/tunnel-corrections.svg` is exactly what
//!   `cargo run -p volar-theory --bin theory-plots` writes.
//! - Every plotted lattice point equals a fresh solve (to the SVG's
//!   0.0005-pixel rounding) and the dashed lines are the 2D references.
//! - The rows show what the page says: side walls close as about 0.25/N,
//!   the closed tunnel reaches its value by N 4, the free surface's gap is
//!   larger than the side walls'.

use std::fs;
use std::sync::OnceLock;

use volar_theory::plots::{
    WALL_AXES, WALL_CASES, WALL_PAIRS, WallCase, wall_reference, wall_rows, wall_svg, wall_svg_path,
};

/// The rows, solved once for all tests of this file.
fn rows() -> &'static Vec<Vec<f64>> {
    static ROWS: OnceLock<Vec<Vec<f64>>> = OnceLock::new();
    ROWS.get_or_init(wall_rows)
}

#[test]
fn committed_plot_is_current() {
    let want = wall_svg(rows());
    let got = fs::read_to_string(wall_svg_path())
        .unwrap()
        .replace("\r\n", "\n");
    assert!(
        got == want,
        "docs/theory/tunnel-corrections.svg is out of date; run `cargo run -p volar-theory --bin theory-plots`"
    );
}

/// The polyline of `series`, in plot units.
fn series(svg: &str, name: &str) -> Vec<(f64, f64)> {
    let (x0, x1, y0, y1) = WALL_AXES;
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
    let svg = wall_svg(rows());
    let names = ["side-walls", "closed-tunnel", "free-surface"];
    // 0.0005 px is 9.1e-7 across and 7.4e-7 up.
    for ((case, row), name) in WALL_CASES.iter().zip(rows()).zip(names) {
        let pts = series(&svg, name);
        assert_eq!(pts.len(), WALL_PAIRS.len());
        for ((&n, &v), (x, y)) in WALL_PAIRS.iter().zip(row).zip(&pts) {
            assert!((x - 1.0 / f64::from(n)).abs() < 1e-6, "{name} N {n}");
            assert!((y - v).abs() < 1e-6, "{name} N {n}: {y} {v}");
        }
        let r = wall_reference(*case);
        for (_, y) in series(&svg, &format!("{name}-reference")) {
            assert!((y - r).abs() < 1e-6, "{name} reference {y} {r}");
        }
    }
}

#[test]
fn rows_show_the_wall_effects() {
    let r = rows();
    let at = |c: WallCase| WALL_CASES.iter().position(|&k| k == c).unwrap();
    // Side walls: rising toward 2 pi, gap about 0.25/N.
    let side = &r[at(WallCase::SideWalls)];
    for (&n, &v) in WALL_PAIRS.iter().zip(side) {
        let g = (1.0 - v) * f64::from(n);
        assert!(g > 0.19 && g < 0.26, "side walls N {n}: {g}");
    }
    assert!(side.windows(2).all(|w| w[1] > w[0]));
    // Closed tunnel c/H 0.3: within 0.25% of its reference from N 4 on
    // (the 3 explicit ceiling rows overshoot the gain by about 2.4%).
    let (closed, ref_closed) = (
        &r[at(WallCase::ClosedTunnel)],
        wall_reference(WallCase::ClosedTunnel),
    );
    assert!((ref_closed - 1.03594).abs() < 1e-5, "{ref_closed}");
    for (&n, &v) in WALL_PAIRS.iter().zip(closed).skip(2) {
        assert!((v / ref_closed - 1.0).abs() < 2.5e-3, "closed N {n}: {v}");
    }
    // Free surface 1 c above: below its reference, a larger gap than the
    // side walls', and Richardson from N 8 and 16 within 0.3%.
    let (surf, ref_surf) = (
        &r[at(WallCase::FreeSurface)],
        wall_reference(WallCase::FreeSurface),
    );
    assert!((ref_surf - 0.94725).abs() < 1e-5, "{ref_surf}");
    for (k, &v) in surf.iter().enumerate() {
        assert!(v < ref_surf && 1.0 - v / ref_surf > 1.0 - side[k], "{k}");
    }
    let rich = 2.0 * surf[4] - surf[3];
    assert!((rich / ref_surf - 1.0).abs() < 3e-3, "{rich} {ref_surf}");
}
