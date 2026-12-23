//! T2571: the solids VOLAR exports have the published NACA 4-digit shape.
//! AVL's own camber height (kept in `section_shape`, checked against AVL)
//! is wrong ahead of the maximum camber.

use std::path::Path;

use volar_geom::loft::wing_mesh;
use volar_geom::naca::{NACA_STATIONS, naca4, naca4_published};
use volar_geom::naca_shape::{TrailingEdge, surface_points};
use volar_geom::outline::closed_outline;
use volar_geom::section::{SectionShape, section_shape, solid_shape};
use volar_geom::solids::solid_info;
use volar_geom::watertight::check;
use volar_io::avl::{Surface, parse_avl};

/// Every NACA 4-digit section with thickness 1 to 40 %: no camber, or
/// 1 to 9 % at 10 to 90 % of the chord.
fn designations() -> impl Iterator<Item = i32> {
    let cambers = std::iter::once(0).chain((1..=9).flat_map(|m| (1..=9).map(move |p| 10 * m + p)));
    cambers.flat_map(|mp| (1..=40).map(move |t| 100 * mp + t))
}

/// The published mean line, written as two parabolas with their top `c` at `p`.
fn parabola(c: f64, p: f64, x: f64) -> f64 {
    let far = if x < p { p } else { 1.0 - p };
    c * (1.0 - ((x - p) / far).powi(2))
}

#[test]
fn every_section_is_the_published_one() {
    let mut seen = 0;
    for d in designations() {
        for range in [[0.0, 1.0], [0.05, 0.9]] {
            let (avl, real) = (naca4(d, range), naca4_published(d, range));
            // Only the surface z is VOLAR's own.
            assert_eq!(real.x, avl.x);
            assert_eq!(real.slope, avl.slope);
            assert_eq!(real.thickness, avl.thickness);
            assert_eq!(real.x_lower, avl.x_lower);
            assert_eq!(real.x_upper, avl.x_upper);
            if d < 1000 {
                assert_eq!(real, avl, "NACA {d:04} has no camber");
            }
            let (c, p) = (f64::from(d / 1000) / 100.0, f64::from(d / 100 % 10) / 10.0);
            for i in 0..NACA_STATIONS {
                let x = range[0] + (range[1] - range[0]) * i as f64 / 49.0;
                let mid = 0.5 * (real.z_upper[i] + real.z_lower[i]);
                assert!(
                    (mid - parabola(c, p, x)).abs() < 1e-15,
                    "NACA {d:04} at {x}: {mid}"
                );
                // The section `naca_shape` has, which is checked against the
                // ordinates of NACA Report 824.
                let (u, l) = surface_points(d, x, TrailingEdge::Open);
                for (a, b) in [
                    (real.x_upper[i], u[0]),
                    (real.z_upper[i], u[1]),
                    (real.x_lower[i], l[0]),
                    (real.z_lower[i], l[1]),
                ] {
                    assert!((a - b).abs() < 1e-15, "NACA {d:04} at {x}: {a} {b}");
                }
                seen += 1;
            }
            // Behind the maximum camber AVL's height is the published one.
            for i in (0..NACA_STATIONS).filter(|&i| real.slope[i] < 0.0) {
                assert!((real.z_upper[i] - avl.z_upper[i]).abs() < 1e-15);
                assert!((real.z_lower[i] - avl.z_lower[i]).abs() < 1e-15);
            }
        }
    }
    assert_eq!(seen, 82 * 40 * 2 * 50);
}

/// What the export had before: a NACA 4412's nose under the chord line.
#[test]
fn avl_height_is_wrong_ahead_of_the_camber() {
    let mid = |s: &volar_geom::naca::NacaSection, i: usize| 0.5 * (s.z_upper[i] + s.z_lower[i]);
    let (avl, real) = (naca4(4412, [0.0, 1.0]), naca4_published(4412, [0.0, 1.0]));
    // x = 19/49 = 0.388, just ahead of the maximum camber at 0.4.
    assert!((mid(&avl, 19) - -0.0669).abs() < 1e-4, "{}", mid(&avl, 19));
    assert!(
        (mid(&real, 19) - 0.03996).abs() < 1e-5,
        "{}",
        mid(&real, 19)
    );
}

fn wing(shape: &str) -> Surface {
    let section = |y: i32| format!("SECTION\n0 {y} 0 1 0\n{shape}");
    let text = format!(
        "wing\n0.0\n0 0 0.0\n1. 1. 1.\n0. 0. 0.\nSURFACE\nWing\n4 1.0 6 1.0\n{}{}",
        section(0),
        section(2)
    );
    parse_avl(&text).unwrap().surfaces.remove(0)
}

/// Only a `NACA` line changes the solid's shape from AVL's.
#[test]
fn other_sections_are_avl_s() {
    let dir = Path::new(".");
    let points = "AIRFOIL\n1 0\n0.5 0.1\n0 0\n0.5 -0.02\n1 0\n";
    for shape in [
        "",
        "NACA\n0012\n",
        "NACA 0.1 0.9\n0009\n",
        points,
        "AFILE\nnone.dat\n",
    ] {
        let s = wing(shape);
        let sec = &s.sections[0];
        assert_eq!(
            solid_shape(sec, dir).unwrap(),
            section_shape(sec, dir).unwrap()
        );
    }
    let s = wing("NACA 0.1 0.9\n2412\n");
    let want: SectionShape = naca4_published(2412, [0.1, 0.9]).into();
    assert_eq!(solid_shape(&s.sections[0], dir).unwrap(), want);
    assert_ne!(section_shape(&s.sections[0], dir).unwrap(), want);
}

/// The solid is the published outline times the span, with its middle
/// above the chord line.
#[test]
fn a_wing_is_the_published_section_times_its_span() {
    for d in [2412, 4412, 4500, 4520, 6409, 9102] {
        let s = wing(&format!("NACA\n{d}\n"));
        let mesh = wing_mesh(&s, Path::new("."));
        if d == 4500 {
            assert!(mesh.is_err(), "no thickness");
            continue;
        }
        let triangles = mesh.unwrap().stl_triangles();
        check(&triangles).unwrap();
        let outline = closed_outline(&naca4_published(d, [0.0, 1.0]).into()).unwrap();
        let (volume, area) = (solid_info(&triangles).volume, outline.signed_area());
        assert!(
            (volume - 2.0 * area).abs() < 1e-12 * volume,
            "{d}: {volume} {area}"
        );
        let bounds = solid_info(&triangles).bounds.unwrap();
        let (top, bottom) = (bounds[1][2], -bounds[0][2]);
        assert!(top > bottom, "{d}: {bounds:?}");
    }
}
