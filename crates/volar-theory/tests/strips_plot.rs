//! T281: the strips page's plot and its claims about MAKESURF.
//!
//! - The committed `docs/theory/strips.svg` is exactly what
//!   `cargo run -p volar-theory --bin theory-plots` writes, and its strip
//!   edges are `volar_geom::strips::surface_strips` bit for bit.
//! - With a surface `Nspanwise`, every section falls exactly on a strip
//!   edge (AVL's "fudge"), and the strips tile the span.
//! - The spanwise spacing uses the sections as written, before `SCALE`.
//! - The SVG was written on Linux (glibc `cos`). Off glibc the plot checks
//!   allow [`exact_match_tol`] of the largest edge y on each drawn y, and
//!   one unit of the last printed digit on pixels (Kaishi's 2026-12-07 rule).

use std::fs;

use volar_geom::placement::surface_intervals;
use volar_geom::strips::surface_strips;
use volar_testdata::exact_match_tol;
use volar_theory::plots::{strips_surface, strips_svg, strips_svg_path};

#[test]
fn committed_plot_is_current() {
    let want = strips_svg(&strips_surface());
    let got = fs::read_to_string(strips_svg_path())
        .unwrap()
        .replace("\r\n", "\n");
    let stale =
        "docs/theory/strips.svg is out of date; run `cargo run -p volar-theory --bin theory-plots`";
    let Some(tol) = exact_match_tol() else {
        assert!(got == want, "{stale}");
        return;
    };
    // Off glibc: equal line by line, except that numbers may differ by the
    // libm tolerance (data-y, relative to the largest) or by one unit of
    // the last printed digit (pixels, 3 decimals).
    let (g, w): (Vec<&str>, Vec<&str>) = (got.lines().collect(), want.lines().collect());
    assert_eq!(g.len(), w.len(), "{stale}");
    let peak = w
        .iter()
        .filter(|l| l.contains("data-y="))
        .map(|l| attr(l, "data-y").parse::<f64>().unwrap().abs())
        .fold(0.0, f64::max);
    for (a, b) in g.iter().zip(&w) {
        if a == b {
            continue;
        }
        assert!(
            a.contains("data-y=") && b.contains("data-y="),
            "{stale}: {a} vs {b}"
        );
        let ya: f64 = attr(a, "data-y").parse().unwrap();
        let yb: f64 = attr(b, "data-y").parse().unwrap();
        assert!((ya - yb).abs() <= tol * peak, "{stale}: {a} vs {b}");
        let words = |l: &str| -> Vec<String> { l.split('"').map(str::to_string).collect() };
        let (wa, wb) = (words(a), words(b));
        assert_eq!(wa.len(), wb.len(), "{stale}");
        for (x, y) in wa.iter().zip(&wb) {
            if x != y {
                let (fx, fy): (f64, f64) = (x.parse().unwrap(), y.parse().unwrap());
                assert!(
                    (fx - fy).abs() <= tol * peak + 0.0011,
                    "{stale}: {a} vs {b}"
                );
            }
        }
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

#[test]
fn drawn_edges_are_the_ported_strips() {
    let surface = strips_surface();
    let strips = surface_strips(&surface).unwrap();
    assert_eq!(strips.len(), 26, "b737 Wing has Nspanwise 26");
    let svg = fs::read_to_string(strips_svg_path())
        .unwrap()
        .replace("\r\n", "\n");
    let lines: Vec<(String, f64)> = svg
        .lines()
        .filter(|l| l.starts_with("<line data-kind") || l.starts_with("<circle data-kind"))
        .map(|l| {
            (
                attr(l, "data-kind").to_string(),
                attr(l, "data-y").parse().unwrap(),
            )
        })
        .collect();
    let edges: Vec<f64> = lines
        .iter()
        .filter(|(k, _)| k != "control")
        .map(|&(_, y)| y)
        .collect();
    let mut want: Vec<f64> = strips.iter().map(|s| s.le1.y).collect();
    want.push(strips.last().unwrap().le2.y);
    assert_eq!(edges.len(), want.len());
    let peak = want.iter().map(|y| y.abs()).fold(0.0, f64::max);
    let same = |g: f64, w: f64| match exact_match_tol() {
        None => g.to_bits() == w.to_bits(),
        Some(tol) => (g - w).abs() <= tol * peak,
    };
    for (g, w) in edges.iter().zip(&want) {
        assert!(same(*g, *w), "{g:e} vs {w:e}");
    }
    let controls: Vec<f64> = lines
        .iter()
        .filter(|(k, _)| k == "control")
        .map(|&(_, y)| y)
        .collect();
    let want_cp: Vec<f64> = strips.iter().map(|s| s.le.y).collect();
    assert_eq!(controls.len(), want_cp.len());
    for (g, w) in controls.iter().zip(&want_cp) {
        assert!(same(*g, *w), "{g:e} vs {w:e}");
    }
    // One bold line per section.
    let n_sec = lines.iter().filter(|(k, _)| k == "section").count();
    assert_eq!(n_sec, surface.sections.len());
}

/// AVL moves the nodes so each section sits exactly on a strip edge: the
/// first strip of each interval starts at its section's leading edge, bit
/// for bit, and the strips tile the placed span.
#[test]
fn sections_sit_on_strip_edges_and_strips_tile_the_span() {
    for case in ["b737", "plane", "bd", "supra", "vanilla"] {
        let path = volar_testdata::sample_path(&format!("{case}.avl"));
        let file =
            volar_io::avl::parse_avl(&String::from_utf8_lossy(&fs::read(path).unwrap())).unwrap();
        for surface in &file.surfaces {
            let Ok(strips) = surface_strips(surface) else {
                continue;
            };
            let ivs = surface_intervals(surface);
            for (isec, iv) in ivs.iter().enumerate() {
                let mine: Vec<_> = strips.iter().filter(|s| s.section == isec).collect();
                let Some(first) = mine.first() else { continue };
                assert_eq!(
                    first.le1, iv.left.le,
                    "{case} {} interval {isec}",
                    surface.name
                );
                assert_eq!(first.chord1, iv.left.chord);
                let width: f64 = mine.iter().map(|s| s.width).sum();
                assert!(
                    (width - iv.width).abs() <= 1e-12 * iv.width,
                    "{case} {} interval {isec}: strips {width} vs interval {}",
                    surface.name,
                    iv.width
                );
                for s in &mine {
                    assert!(s.frac > 0.0 && s.frac < 1.0);
                    assert!(s.width > 0.0);
                }
            }
        }
    }
}

/// MAKESURF spaces the nodes on the sections' y-z arc lengths as written,
/// before `SCALE` (`amake.f` lines 101 to 107, `XYZLES` not `XYZSCAL`):
/// changing the z scale moves the strips with the wing but keeps every
/// fraction, while writing the same scaled wing out (scale folded into the
/// sections) changes them.
#[test]
fn spacing_uses_the_sections_before_scale() {
    let surface = strips_surface();
    assert_eq!(surface.scale, [1.0, 1.0, 0.07], "b737 Wing's SCALE");
    let fracs = |s: &volar_io::avl::Surface| -> Vec<f64> {
        surface_strips(s).unwrap().iter().map(|t| t.frac).collect()
    };
    let base = fracs(&surface);

    let mut rescaled = surface.clone();
    rescaled.scale[2] = 1.0;
    assert_eq!(fracs(&rescaled), base);

    let mut folded = surface.clone();
    folded.scale[2] = 1.0;
    for sec in &mut folded.sections {
        sec.xle[2] *= 0.07;
    }
    let other = fracs(&folded);
    assert_eq!(other.len(), base.len());
    let max_diff = other
        .iter()
        .zip(&base)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max);
    assert!(
        max_diff > 1e-3,
        "folding SCALE in changes the strips: {max_diff:e}"
    );
}

/// AVL's documentation says the incidence is "linearly interpolated between
/// defining sections" (lines 672 to 673), but MAKESURF interpolates
/// chord·sin(Ainc) and chord·cos(Ainc) and takes atan2 (`amake.f` lines 295
/// to 298 and the strip loop): the same at the sections, different between
/// them when the chord or the incidence changes. On the b737 wing the
/// largest gap at a strip control point is 0.2506 degrees.
#[test]
fn incidence_is_interpolated_through_chord_sin_and_cos() {
    let surface = strips_surface();
    let strips = surface_strips(&surface).unwrap();
    let ivs = surface_intervals(&surface);
    let mut max_dev: f64 = 0.0;
    for s in &strips {
        let iv = &ivs[s.section];
        let f = s.frac;
        let (l, r) = (iv.left, iv.right);
        let cs = (1.0 - f) * l.chsin + f * r.chsin;
        let cc = (1.0 - f) * l.chcos + f * r.chcos;
        assert!((s.ainc - cs.atan2(cc)).abs() <= 1e-15);
        let linear = (1.0 - f) * l.ainc + f * r.ainc;
        max_dev = max_dev.max((s.ainc - linear).abs());
    }
    let dev_deg = max_dev.to_degrees();
    assert!(
        (0.250..0.251).contains(&dev_deg),
        "b737 Wing: atan2 interpolation is {dev_deg} deg off linear"
    );
}
