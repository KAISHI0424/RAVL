//! T601: a section's surface points placed in space. The chord line lands
//! where AVL's CHCOS/CHSIN put it, the placement is a rotation scaled by
//! the chord (distances scale exactly), and every thick section of the AVL
//! samples places onto its own leading edge's y.

use proptest::prelude::*;
use volar_geom::Vec3;
use volar_geom::loft::{place_point, section_ring};
use volar_geom::naca::naca4;
use volar_geom::outline::closed_outline;
use volar_geom::placement::{PlacedSection, surface_intervals};
use volar_geom::section::{SectionShape, section_shape};
use volar_io::avl::parse_avl_in;
use volar_testdata::workspace_root;

fn placed(le: [f64; 3], chord: f64, ainc: f64) -> PlacedSection {
    PlacedSection {
        le: Vec3::from_array(le),
        chord,
        ainc,
        chsin: chord * ainc.sin(),
        chcos: chord * ainc.cos(),
    }
}

#[test]
fn hand_values() {
    let at = placed([1.0, 2.0, 3.0], 2.0, 0.0);
    assert_eq!(place_point(&at, 0.5, 0.1), Vec3::new(2.0, 2.0, 3.2));
    assert_eq!(place_point(&at, 0.0, 0.0), Vec3::new(1.0, 2.0, 3.0));
    // 90 degrees nose up: the chord points straight down, the section's
    // "up" points aft.
    let at = PlacedSection {
        le: Vec3::ZERO,
        chord: 1.0,
        ainc: std::f64::consts::FRAC_PI_2,
        chsin: 1.0,
        chcos: 0.0,
    };
    assert_eq!(place_point(&at, 1.0, 0.0), Vec3::new(0.0, 0.0, -1.0));
    assert_eq!(place_point(&at, 0.0, 0.5), Vec3::new(0.5, 0.0, 0.0));
    // A negative chord (negative x scale) turns the section half a turn,
    // z included, as AVL's thickness nodes do (amake.f: ZUPN1 = Zle +
    // ZU*CHORD1).
    let at = placed([0.0; 3], -1.0, 0.0);
    assert_eq!(place_point(&at, 1.0, 0.1), Vec3::new(-1.0, 0.0, -0.1));
}

#[test]
fn naca_0012_ring_at_zero_incidence_is_the_scaled_outline() {
    let s: SectionShape = naca4(12, [0.0, 1.0]).into();
    let at = placed([0.5, -1.0, 0.25], 3.0, 0.0);
    let r = section_ring(&s, &at);
    assert_eq!((r.upper.len(), r.lower.len()), (50, 50));
    for i in 0..50 {
        let u = Vec3::new(0.5 + s.x_upper[i] * 3.0, -1.0, 0.25 + s.z_upper[i] * 3.0);
        let l = Vec3::new(0.5 + s.x_lower[i] * 3.0, -1.0, 0.25 + s.z_lower[i] * 3.0);
        assert_eq!((r.upper[i], r.lower[i]), (u, l), "station {i}");
    }
    // Trailing edge: the blunt NACA edge, 2 x 0.00126 chords thick.
    let te = r.upper[49] - r.lower[49];
    assert!((te.z - 3.0 * 0.00252).abs() <= 1e-15);
}

#[test]
fn every_thick_sample_section_places_on_avls_chord_line() {
    let dir = workspace_root().join("reference/avl-3.52/runs");
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    let mut placed_count = 0;
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let src = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
        let file = parse_avl_in(&src, &dir).unwrap();
        for surf in &file.surfaces {
            let intervals = surface_intervals(surf);
            for (k, sec) in surf.sections.iter().enumerate() {
                let shape = section_shape(sec, &dir).unwrap();
                if closed_outline(&shape).is_err() {
                    continue;
                }
                // The section as MAKESURF places it (the left end of its
                // interval, or the right end of the last one).
                let at = if k < intervals.len() {
                    intervals[k].left
                } else {
                    intervals[k - 1].right
                };
                let r = section_ring(&shape, &at);
                let label = format!("{name} line {}", sec.line);
                let scale = at.chord.abs().max(at.le.abs().max_element()).max(1.0);
                for i in 0..shape.stations() {
                    for (p, x, z) in [
                        (r.upper[i], shape.x_upper[i], shape.z_upper[i]),
                        (r.lower[i], shape.x_lower[i], shape.z_lower[i]),
                    ] {
                        assert_eq!(p.y, at.le.y, "{label}");
                        // On the chord line at x, then z chords along the
                        // section's normal (CHSIN, CHCOS)/chord.
                        let chord_pt =
                            Vec3::new(at.le.x + x * at.chcos, at.le.y, at.le.z - x * at.chsin);
                        let normal = Vec3::new(at.chsin, 0.0, at.chcos);
                        assert!(
                            (p - (chord_pt + z * normal)).length() <= 1e-14 * scale,
                            "{label}"
                        );
                    }
                    // Upper and lower lie |chord| times their section gap apart.
                    let gap = ((shape.x_upper[i] - shape.x_lower[i]).powi(2)
                        + (shape.z_upper[i] - shape.z_lower[i]).powi(2))
                    .sqrt();
                    let d = (r.upper[i] - r.lower[i]).length();
                    assert!((d - at.chord.abs() * gap).abs() <= 1e-14 * scale, "{label}");
                }
                placed_count += 1;
            }
        }
    }
    // The 178 thick sample sections (T036/T124).
    assert_eq!(placed_count, 178);
}

proptest! {
    /// Placement is a rotation scaled by the chord: distances between any
    /// two points scale by |chord| and y never changes.
    #[test]
    fn placement_scales_distances_by_the_chord(
        le in prop::array::uniform3(-50.0f64..50.0), chord in -5.0f64..5.0, ainc in -1.5f64..1.5,
        a in prop::array::uniform2(-1.0f64..2.0), b in prop::array::uniform2(-1.0f64..2.0),
    ) {
        let at = placed(le, chord, ainc);
        let (p, q) = (place_point(&at, a[0], a[1]), place_point(&at, b[0], b[1]));
        prop_assert_eq!(p.y, le[1]);
        let d = (p - q).length();
        let want = chord.abs() * ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
        prop_assert!((d - want).abs() <= 1e-12 * (1.0 + want), "{} vs {}", d, want);
    }
}
