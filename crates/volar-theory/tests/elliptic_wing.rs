//! T123: the elliptic test wing ([`EllipticWing`]) parses, round-trips
//! through VOLAR's `.avl` writer, holds the exact ellipse values it was
//! built from, and its strips (VOLAR's MAKESURF port) give the polygon's
//! area exactly and the span exactly; the polygon converges to the
//! ellipse as 1/N².

use std::f64::consts::PI;

use volar_geom::strips::surface_strips;
use volar_io::avl::{AvlFile, parse_avl, write_avl};
use volar_theory::wings::EllipticWing;

fn parse(w: &EllipticWing) -> AvlFile {
    let text = w.avl_text().unwrap();
    let file = parse_avl(&text).unwrap_or_else(|e| panic!("{e:?}\n{text}"));
    assert!(file.warnings.is_empty(), "{:?}", file.warnings);
    file
}

fn wings() -> Vec<EllipticWing> {
    let mut out = Vec::new();
    for ar in [2.0, 4.0, 6.0, 8.0, 12.0, 20.0, 50.0] {
        for (b, n) in [(2.0, 4), (1.0, 12), (35.5, 16), (0.3, 32), (10.0, 1)] {
            for (ss, mach) in [(0.0, 0.0), (1.0, 0.3), (-2.0, 0.85)] {
                out.push(EllipticWing {
                    aspect_ratio: ar,
                    span: b,
                    intervals: n,
                    s_space: ss,
                    mach,
                    ..Default::default()
                });
            }
        }
    }
    out
}

fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs()
}

#[test]
fn header_holds_the_ellipse_reference_values() {
    for w in wings() {
        let h = parse(&w).header;
        let c0 = 4.0 * w.span / (PI * w.aspect_ratio);
        assert_eq!(h.mach, w.mach);
        assert_eq!((h.iysym, h.izsym, h.zsym), (1, 0, 0.0));
        assert!(rel(h.sref, PI * w.span * c0 / 4.0) <= 1e-15, "{w:?}");
        assert!(
            rel(h.bref * h.bref / h.sref, w.aspect_ratio) <= 2e-15,
            "{w:?}"
        );
        assert!(rel(h.cref, h.sref / h.bref) <= 1e-15, "{w:?}");
        assert_eq!(h.bref, w.span);
        assert_eq!(h.xyz_ref, [0.0; 3]);
    }
}

/// Every section is on the ellipse, evenly spaced in angle, with its
/// quarter chord on x = 0 (no sweep), zero incidence and the panel counts
/// asked for.
#[test]
fn sections_lie_on_the_ellipse_with_a_straight_quarter_chord() {
    for w in wings() {
        let f = parse(&w);
        assert_eq!(f.surfaces.len(), 1);
        let s = &f.surfaces[0];
        assert_eq!(s.n_chord, w.n_chord as i32);
        assert_eq!(s.c_space, w.c_space);
        assert_eq!(s.sections.len(), w.intervals + 1);
        let c0 = w.root_chord();
        for (k, sec) in s.sections.iter().enumerate() {
            let theta = k as f64 * PI / (2.0 * w.intervals as f64);
            let [x, y, z] = sec.xle;
            // y on the ellipse in angle, chord the ellipse's at that y.
            assert!(
                (y - 0.5 * w.span * theta.sin()).abs() <= 1e-15 * w.span,
                "{w:?} k {k}"
            );
            let eta = 2.0 * y / w.span;
            let c_ell = c0 * (1.0 - eta * eta).max(0.0).sqrt();
            assert!(
                (sec.chord - c_ell).abs() <= 1e-13 * c0,
                "{w:?} k {k}: {} vs {c_ell}",
                sec.chord
            );
            assert!((sec.chord - c0 * theta.cos()).abs() <= 1e-15 * c0 || k == w.intervals);
            assert_eq!(x + 0.25 * sec.chord, 0.0, "quarter chord off x = 0");
            assert_eq!(z, 0.0);
            assert_eq!(sec.ainc_deg, 0.0);
        }
        assert_eq!(s.sections[0].chord, c0);
        assert_eq!(s.sections[w.intervals].chord, 0.0);
        assert_eq!(s.sections[w.intervals].xle[1], 0.5 * w.span);
    }
}

/// The writer gives the same file back: write, parse, write again is the
/// same text, and the parsed models agree.
#[test]
fn writer_round_trip() {
    for w in wings() {
        let f = parse(&w);
        let text = write_avl(&f).unwrap();
        let g = parse_avl(&text).unwrap();
        assert_eq!(write_avl(&g).unwrap(), text, "{w:?}");
        assert_eq!(g.header, f.header);
        let (a, b) = (&f.surfaces[0].sections, &g.surfaces[0].sections);
        for (p, q) in a.iter().zip(b) {
            assert_eq!((p.xle, p.chord, p.ainc_deg), (q.xle, q.chord, q.ainc_deg));
        }
    }
}

/// The strips cover the half span exactly and, with equal spacing in each
/// interval, give the polygon's area exactly (T407: the midpoint rule is
/// exact for a linear chord; cosine spacing is too, by symmetry).
#[test]
fn strips_give_the_span_and_the_polygon_area_exactly() {
    for w in wings() {
        let f = parse(&w);
        let st = surface_strips(&f.surfaces[0]).unwrap();
        assert_eq!(st.len(), w.intervals * w.n_span as usize);
        let width: f64 = st.iter().map(|s| s.width).sum();
        let area: f64 = st.iter().map(|s| s.width * s.chord).sum();
        assert!(rel(width, 0.5 * w.span) <= 1e-13, "{w:?}: {width}");
        let poly = w.polygon_half_area();
        if w.s_space == 0.0 || w.s_space.abs() == 1.0 {
            assert!(rel(area, poly) <= 1e-10, "{w:?}: {area} vs {poly}");
        }
        // Always inside the ellipse and close to it.
        assert!(area < 0.5 * w.area());
        if w.intervals >= 12 {
            assert!(rel(area, 0.5 * w.area()) < 0.01, "{w:?}");
        }
    }
}

/// The ellipse is the affine image of a circle, and sections evenly
/// spaced in angle make the polygon a fan of N equal triangles from the
/// root's mid-chord in those coordinates. So the polygon's share of the
/// ellipse is exactly `(2N/π) sin(π/(2N))`, which misses 1 by
/// `π² / (24 N²)`: doubling N divides the gap by 4.
#[test]
fn polygon_area_is_the_inscribed_fan_and_converges_as_one_over_n_squared() {
    let share = |n: usize| {
        let w = EllipticWing {
            intervals: n,
            ..Default::default()
        };
        2.0 * w.polygon_half_area() / w.area()
    };
    for n in [1, 2, 3, 4, 7, 12, 16, 32, 100, 256] {
        let x = PI / (2.0 * n as f64);
        let exact = x.sin() / x;
        assert!(
            (share(n) - exact).abs() <= 1e-14,
            "n {n}: {} vs {exact}",
            share(n)
        );
        let gap = 1.0 - exact;
        let lead = PI * PI / (24.0 * (n * n) as f64);
        if n >= 12 {
            assert!((gap / lead - 1.0).abs() < 2e-3, "n {n}");
        }
    }
    let mut prev = 1.0 - share(8);
    for n in [16, 32, 64, 128] {
        let g = 1.0 - share(n);
        assert!((prev / g - 4.0).abs() < 0.02, "n {n}: ratio {}", prev / g);
        prev = g;
    }
}
