//! T2576: an airfoil file with a closed trailing edge gives a closed
//! outline and a solid, whichever way the last bits of AVL's camber-line
//! extraction fall.

use std::path::Path;

use volar_geom::loft::{cosine_stations, wing_mesh};
use volar_geom::naca_shape::{TrailingEdge, surface_points};
use volar_geom::outline::{OutlineError, THICKNESS_TOLERANCE, closed_outline};
use volar_geom::section::{SectionShape, section_shape};
use volar_geom::watertight::check;
use volar_io::avl::parse_avl;

/// The closed NACA section `d` as inline coordinates, `n` points a side.
fn coordinates(d: i32, n: usize) -> String {
    let x = cosine_stations(n);
    let at = |x: f64| surface_points(d, x, TrailingEdge::Closed);
    let upper = x.iter().rev().map(|&x| at(x).0);
    let lower = x.iter().skip(1).map(|&x| at(x).1);
    upper
        .chain(lower)
        .map(|p| format!("{} {}\n", p[0], p[1]))
        .collect()
}

#[test]
fn closed_airfoils_are_solids() {
    let (mut wings, mut apart) = (0, 0);
    for camber in [0, 2400, 4400, 6300] {
        for t in (6..=24).step_by(2) {
            for n in [30, 60, 100, 140] {
                let d = camber + t;
                let shape = coordinates(d, n);
                let section = |y: i32| format!("SECTION\n0 {y} 0 1 0\nAIRFOIL\n{shape}");
                let text = format!(
                    "wing\n0.0\n0 0 0.0\n1. 1. 1.\n0. 0. 0.\nSURFACE\nWing\n4 1.0 6 1.0\n{}{}",
                    section(0),
                    section(2)
                );
                let file = parse_avl(&text).unwrap();
                let s = section_shape(&file.surfaces[0].sections[0], Path::new(".")).unwrap();
                let k = s.stations() - 1;
                let gap = (s.z_upper[k] - s.z_lower[k]).abs();
                assert!(gap < 1e-14, "NACA {d:04}, {n} points: {gap}");
                apart += usize::from(gap > 0.0);
                let o = closed_outline(&s).unwrap_or_else(|e| panic!("NACA {d:04}, {n}: {e}"));
                assert!(!o.blunt_trailing_edge);
                // One point for each edge.
                assert_eq!(o.points.len(), 2 * s.stations() - 2);
                let mesh = wing_mesh(&file.surfaces[0], Path::new(".")).unwrap();
                let w = check(&mesh.stl_triangles()).unwrap();
                assert!(
                    (w.volume - 2.0 * o.signed_area()).abs() < 1e-12,
                    "NACA {d:04}"
                );
                wings += 1;
            }
        }
    }
    assert_eq!(wings, 160);
    // The case this test is for does happen, with every math library.
    assert!(apart > 20, "{apart}");
}

/// The tolerance is a gap of rounding noise only: a real gap stays blunt.
#[test]
fn a_real_gap_stays_open() {
    let section = |gap: f64| {
        let mut s: SectionShape = volar_geom::naca::naca4(12, [0.0, 1.0]).into();
        let k = s.stations() - 1;
        s.z_upper[k] = 0.5 * gap;
        s.z_lower[k] = -0.5 * gap;
        s
    };
    let blunt = |gap: f64| closed_outline(&section(gap)).map(|o| o.blunt_trailing_edge);
    assert_eq!(blunt(0.0), Ok(false));
    assert_eq!(blunt(1e-17), Ok(false));
    assert_eq!(blunt(-1e-17), Ok(false));
    assert_eq!(blunt(0.9 * THICKNESS_TOLERANCE), Ok(false));
    assert_eq!(blunt(1.1 * THICKNESS_TOLERANCE), Ok(true));
    assert_eq!(blunt(1e-3), Ok(true));
    // Crossed by more than noise is still refused.
    assert!(matches!(
        blunt(-1e-3),
        Err(OutlineError::SelfIntersecting { .. })
    ));
}
