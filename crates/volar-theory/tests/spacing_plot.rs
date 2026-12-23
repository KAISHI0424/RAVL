//! T280: the vortex-spacing page's plot.
//!
//! - The committed `docs/theory/vortex-spacing.svg` is exactly what
//!   `cargo run -p volar-theory --bin theory-plots` writes.
//! - Every mark carries the exact value from VOLAR's ports of `SPACER` and
//!   `CSPACER` (bit for bit) and sits where that value maps on the axis.
//! - The SVG was written on Linux, where `cos` is glibc's. Off glibc both
//!   checks allow [`exact_match_tol`] of the axis span 1 on each value (the
//!   project-wide rule Kaishi approved 2026-12-07); Windows's `cos` puts
//!   one control point 1 ulp off.
//! - The page's claims about the end nodes and AVL's truncated pi hold.

use std::fs;

use volar_geom::spacing::{cspacer, spacer};
use volar_testdata::exact_match_tol;
use volar_theory::plots::{
    CHORD_LAWS, SPACING_PANELS, SPAN_LAWS, SPAN_STRIPS, spacing_rows, spacing_svg, spacing_svg_path,
};

/// AVL's `SPACER` pi (`sgutil.f` line 259).
#[allow(clippy::approx_constant)] // deliberately AVL's truncated value
const AVL_PI: f64 = 3.1415926535;

#[test]
fn committed_plot_is_current() {
    let want = spacing_svg(&spacing_rows());
    let got = fs::read_to_string(spacing_svg_path())
        .unwrap()
        .replace("\r\n", "\n");
    let stale = "docs/theory/vortex-spacing.svg is out of date; run `cargo run -p volar-theory --bin theory-plots`";
    let Some(tol) = exact_match_tol() else {
        assert!(got == want, "{stale}");
        return;
    };
    // Off glibc: the same text apart from the marks, whose values may
    // differ by the libm tolerance and pixels by one unit of the last digit.
    let plain = |svg: &str| -> Vec<String> {
        svg.lines()
            .filter(|l| !l.contains("data-row="))
            .map(str::to_string)
            .collect()
    };
    assert_eq!(plain(&got), plain(&want), "{stale}");
    let (g, w) = (marks(&got), marks(&want));
    assert_eq!(g.len(), w.len(), "{stale}");
    for (a, b) in g.iter().zip(&w) {
        assert!(a.0 == b.0 && a.1 == b.1, "{stale}");
        assert!((a.2 - b.2).abs() <= tol, "{stale}: {a:?} vs {b:?}");
        assert!((a.3 - b.3).abs() <= 0.0011, "{stale}: {a:?} vs {b:?}");
    }
}

fn attr<'a>(line: &'a str, name: &str) -> &'a str {
    let key = format!(" {name}=\"");
    let start = line
        .find(&key)
        .unwrap_or_else(|| panic!("{name} in {line}"))
        + key.len();
    let len = line[start..].find('"').unwrap();
    &line[start..start + len]
}

/// Every mark in the SVG: (row, kind, exact value, pixel x).
fn marks(svg: &str) -> Vec<(usize, String, f64, f64)> {
    svg.lines()
        .filter(|l| l.contains("data-row="))
        .map(|l| {
            let px = if l.starts_with("<line") {
                attr(l, "x1")
            } else {
                attr(l, "cx")
            };
            (
                attr(l, "data-row").parse().unwrap(),
                attr(l, "data-kind").to_string(),
                attr(l, "data-x").parse().unwrap(),
                px.parse().unwrap(),
            )
        })
        .collect()
}

#[test]
fn every_mark_is_the_ported_value_at_its_place() {
    let svg = fs::read_to_string(spacing_svg_path())
        .unwrap()
        .replace("\r\n", "\n");
    let m = marks(&svg);
    let pick = |row: usize, kind: &str| -> Vec<(f64, f64)> {
        m.iter()
            .filter(|(r, k, _, _)| *r == row && k == kind)
            .map(|&(_, _, v, px)| (v, px))
            .collect()
    };
    let check = |got: Vec<(f64, f64)>, want: Vec<f64>, what: &str| {
        assert_eq!(got.len(), want.len(), "{what}: count");
        for (k, ((v, px), w)) in got.iter().zip(&want).enumerate() {
            match exact_match_tol() {
                None => assert_eq!(v.to_bits(), w.to_bits(), "{what}[{k}]: {v:e} vs {w:e}"),
                Some(tol) => assert!((v - w).abs() <= tol, "{what}[{k}]: {v:e} vs {w:e}"),
            }
            let want_px = 250.0 + 450.0 * w;
            assert!(
                (px - want_px).abs() <= 0.0005 + 1e-9 + 450.0 * exact_match_tol().unwrap_or(0.0),
                "{what}[{k}]: pixel {px} vs {want_px}"
            );
        }
    };
    for (r, &(p, _)) in SPAN_LAWS.iter().enumerate() {
        let f = spacer(2 * SPAN_STRIPS + 1, p);
        let edges: Vec<f64> = f.iter().step_by(2).copied().collect();
        let cps: Vec<f64> = f.iter().skip(1).step_by(2).copied().collect();
        check(pick(r, "node"), edges, &format!("SPACER {p} edges"));
        check(
            pick(r, "control"),
            cps,
            &format!("SPACER {p} control points"),
        );
        assert!(pick(r, "vortex").is_empty());
    }
    for (j, &(c, _)) in CHORD_LAWS.iter().enumerate() {
        let r = SPAN_LAWS.len() + j;
        let cs = cspacer(SPACING_PANELS, c, 1.0);
        check(pick(r, "node"), cs.edges, &format!("CSPACER {c} edges"));
        check(
            pick(r, "vortex"),
            cs.vortex,
            &format!("CSPACER {c} vortices"),
        );
        check(
            pick(r, "control"),
            cs.control,
            &format!("CSPACER {c} controls"),
        );
    }
    let rows = SPAN_LAWS.len() + CHORD_LAWS.len();
    assert_eq!(
        m.len(),
        SPAN_LAWS.len() * (2 * SPAN_STRIPS + 1) + CHORD_LAWS.len() * (3 * SPACING_PANELS + 1)
    );
    assert!(m.iter().all(|(r, ..)| *r < rows));
}

/// The page's end-node claims: every law starts at exactly 0; equal and
/// cosine (and minus sine, whose sin(pi/2 - 4.5e-11) rounds to 1) end at
/// exactly 1; plain sine ends 4.5e-11 short of 1 because `SPACER`'s pi is
/// truncated (1 - cos(AVL_PI/2), cos(AVL_PI/2) = 4.48966e-11), which
/// MAKESURF carries into the last strip edge (T220).
#[test]
fn end_nodes_and_truncated_pi() {
    for n in [2, 3, 5, 13, 40] {
        for p in [0.0, 1.0, -1.0, 3.0, -3.0, 0.5, -2.0, -1.5] {
            let x = spacer(n, p);
            assert_eq!(x[0], 0.0, "n {n} p {p}");
            assert_eq!(x[n - 1], 1.0, "n {n} p {p}");
        }
        {
            let p = 2.0;
            let x = spacer(n, p);
            assert_eq!(x[0], 0.0);
            let short = 1.0 - x[n - 1];
            let want = (AVL_PI / 2.0).cos();
            assert!(
                (short - want).abs() <= 1e-16,
                "n {n} p {p}: 1 - last = {short:e}, cos(AVL_PI/2) = {want:e}"
            );
            assert!((4.48e-11..4.50e-11).contains(&short), "{short:e}");
        }
    }
    // CSPACER uses the full pi (4 atan 1) and pins both ends.
    for n in [1, 2, 8, 30] {
        for c in [0.0, 1.0, 2.0, -2.0, 2.5] {
            let cs = cspacer(n, c, 1.0);
            assert_eq!((cs.edges[0], cs.edges[n]), (0.0, 1.0), "n {n} c {c}");
        }
    }
}

/// Cosine chordwise spacing puts edges, vortices and control points on one
/// grid of equal angle steps pi/(4n+2): edge k at angle (4k+1) step, its
/// vortex one step later and its control point (CLAF = 1) three steps
/// later, so vortex and control points alternate across the chord.
#[test]
fn cosine_chord_marks_share_one_angle_grid() {
    let n = SPACING_PANELS;
    let cs = cspacer(n, 1.0, 1.0);
    let step = std::f64::consts::PI / (4 * n + 2) as f64;
    let at = |j: usize| 0.5 * (1.0 - (j as f64 * step).cos());
    for k in 0..n {
        if k > 0 {
            assert!((cs.edges[k] - at(4 * k + 1)).abs() <= 1e-15);
        }
        assert!((cs.vortex[k] - at(4 * k + 2)).abs() <= 1e-15);
        assert!((cs.control[k] - at(4 * k + 4)).abs() <= 1e-15);
    }
}
