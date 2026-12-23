//! T661: thin-plate solids for surfaces with no thickness.
//!
//! - Generated surfaces: a rectangular flat wing encloses ratio c^2 b, a
//!   tapered swept one ratio b (cr^2 + cr ct + ct^2)/3, a zero-thickness
//!   cambered NACA wing ratio c^2 b too (the plate is sheared, not
//!   thinned), all to 1e-12; a fin is thick in y and a wing in z by exactly
//!   ratio x chord; errors for bad settings and for sections with no span.
//! - Every sample: with plates no surface is skipped any more; every solid
//!   is closed and outward (watertight check) at 2 and 9 chord points; the
//!   other solids are unchanged; flat, untwisted, planar plates enclose
//!   ratio sum L (c0^2 + c0 c1 + c1^2) / 3 to 1e-12.

use std::path::Path;
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::loft::{IndexedMesh, place_point, wing_mesh};
use volar_geom::placement::surface_intervals;
use volar_geom::plate::{PlateError, camber_points, plate_mesh};
use volar_geom::section::{SectionKind, section_shape};
use volar_geom::solids::{SolidKind, case_solids};
use volar_geom::watertight::check;
use volar_io::avl::{Surface, parse_avl_in};
use volar_testdata::runs_dir;

fn wing(sections: &str) -> Surface {
    let text = format!(
        "Test\n0.0\n0 0 0.0\n10.0 2.0 5.0\n0.0 0.0 0.0\nSURFACE\nWing\n8 1.0 10 1.0\n{sections}"
    );
    parse_avl_in(&text, Path::new("."))
        .unwrap()
        .surfaces
        .remove(0)
}

fn closed(m: &IndexedMesh) -> f64 {
    let w = check(&m.stl_triangles()).unwrap();
    assert!(w.volume > 0.0);
    w.volume
}

fn extent(m: &IndexedMesh, axis: usize) -> f64 {
    let v = m.vertices.iter().map(|p| p.to_array()[axis]);
    v.clone().fold(f64::MIN, f64::max) - v.fold(f64::MAX, f64::min)
}

#[test]
fn rectangular_tapered_and_cambered() {
    let dir = Path::new(".");
    let rect = wing("SECTION\n0 0 0 2 0\nSECTION\n0 5 0 2 0\n");
    for (ratio, n) in [(0.02, 2), (0.02, 9), (0.125, 33), (1e-6, 5)] {
        let m = plate_mesh(&rect, dir, ratio, n).unwrap();
        let v = closed(&m);
        let want = ratio * 2.0 * 2.0 * 5.0;
        assert!((v - want).abs() <= 1e-12 * want, "{ratio} {n}: {v} {want}");
        assert!((m.volume() - want).abs() <= 1e-12 * want);
        assert_eq!(extent(&m, 2), ratio * 2.0, "thick in z");
        assert_eq!(extent(&m, 1), 5.0);
        // 2 rings of 2n points, every point its own vertex (blunt edges).
        assert_eq!(m.vertices.len(), 4 * n);
    }
    // Tapered and swept, root chord 3, tip 1, tip LE 4 aft.
    let taper = wing("SECTION\n0 0 0 3 0\nSECTION\n4 6 0 1 0\n");
    let m = plate_mesh(&taper, dir, 0.05, 9).unwrap();
    let want = 0.05 * 6.0 * (9.0 + 3.0 + 1.0) / 3.0;
    assert!((closed(&m) - want).abs() <= 1e-12 * want);
    // A zero-thickness cambered NACA section: sheared, same volume.
    let cam = wing("SECTION\n0 0 0 2 0\nNACA\n4400\nSECTION\n0 5 0 2 0\nNACA\n4400\n");
    assert!(wing_mesh(&cam, dir).is_err());
    let m = plate_mesh(&cam, dir, 0.02, 17).unwrap();
    let want = 0.02 * 2.0 * 2.0 * 5.0;
    assert!((closed(&m) - want).abs() <= 1e-12 * want, "{}", m.volume());
    // Its camber line is NACA 4400's mean line: max 4 % chord at 40 %.
    let shape = section_shape(&cam.sections[0], dir).unwrap();
    let (x, z) = camber_points(&shape, 51);
    let (imax, zmax) = z
        .iter()
        .enumerate()
        .fold((0, f64::MIN), |a, (i, &z)| if z > a.1 { (i, z) } else { a });
    assert!((zmax - 0.04).abs() < 1e-3, "{zmax}");
    assert!((x[imax] - 0.4).abs() < 0.05, "{}", x[imax]);
    assert_eq!((x[0], z[0]), (0.0, 0.0));
}

#[test]
fn fins_are_thick_in_y() {
    let dir = Path::new(".");
    let fin = wing("SECTION\n0 0 0 2 0\nSECTION\n1 0 3 1.5 0\n");
    let m = plate_mesh(&fin, dir, 0.04, 5).unwrap();
    // Root chord 2: thickness 0.08 in y at the root, 0.06 at the tip.
    assert_eq!(extent(&m, 1), 0.04 * 2.0);
    assert_eq!(extent(&m, 2), 3.0);
    let want = 0.04 * 3.0 * (4.0 + 3.0 + 2.25) / 3.0;
    assert!((closed(&m) - want).abs() <= 1e-12 * want);
    // Dihedral 30 deg: thickness along the tilted normal, volume by span
    // length.
    let (s, c) = (0.5f64, 0.75f64.sqrt());
    let dihedral = wing(&format!(
        "SECTION\n0 0 0 2 0\nSECTION\n0 {} {} 2 0\n",
        4.0 * c,
        4.0 * s
    ));
    let m = plate_mesh(&dihedral, dir, 0.02, 3).unwrap();
    let want = 0.02 * 2.0 * 2.0 * 4.0;
    assert!((closed(&m) - want).abs() <= 1e-12 * want);
    let n = Vec3::new(0.0, -s, c);
    let half = m.vertices.iter().map(|p| p.dot(n)).fold(f64::MIN, f64::max);
    assert!((half - 0.02).abs() <= 1e-15, "{half}");
}

#[test]
fn errors() {
    let dir = Path::new(".");
    let rect = wing("SECTION\n0 0 0 2 0\nSECTION\n0 5 0 2 0\n");
    for r in [0.0, -0.01, f64::NAN, f64::INFINITY] {
        let e = plate_mesh(&rect, dir, r, 4).unwrap_err();
        assert!(matches!(e, PlateError::Ratio(x) if x.to_bits() == r.to_bits()));
    }
    assert_eq!(
        PlateError::Ratio(0.0).to_string(),
        "plate thickness ratio 0 must be a positive finite number"
    );
    for n in [0, 1] {
        assert_eq!(
            plate_mesh(&rect, dir, 0.02, n).unwrap_err(),
            PlateError::ChordPoints(n)
        );
    }
    assert_eq!(
        PlateError::ChordPoints(1).to_string(),
        "1 chordwise points: a plate needs at least 2"
    );
    // Leading edges along the chord: no span direction.
    let inline = wing("SECTION\n0 0 0 2 0\nSECTION\n3 0 0 2 0\n");
    let e = plate_mesh(&inline, dir, 0.02, 4).unwrap_err();
    assert!(matches!(e, PlateError::NoSpan { section: 0, .. }), "{e:?}");
    let line = inline.sections[0].line;
    assert_eq!(
        e.to_string(),
        format!("section at line {line}: the leading edges have no span direction off the chord")
    );
    // Middle of three sections with the outer two coinciding.
    let back = wing("SECTION\n0 0 0 2 0\nSECTION\n0 2 0 2 0\nSECTION\n0 0 0 2 0\n");
    assert!(matches!(
        plate_mesh(&back, dir, 0.02, 4).unwrap_err(),
        PlateError::NoSpan { section: 1, .. }
    ));
}

/// Flat sections, one incidence, all leading edges in one plane with the
/// chord: the plate's exact volume, else None.
fn planar_volume(s: &Surface, dir: &Path, ratio: f64) -> Option<f64> {
    if s.sections
        .iter()
        .any(|sec| section_shape(sec, dir).unwrap().kind != SectionKind::Flat)
    {
        return None;
    }
    let iv = surface_intervals(s);
    let first = iv.first()?.left;
    let e = (place_point(&first, 1.0, 0.0) - place_point(&first, 0.0, 0.0)).normalize();
    // The plane of the chord and the first interval (a closed ring, such
    // as b737's nacelle, ends where it starts).
    let n = e.cross(iv[0].right.le - first.le).normalize();
    if !n.is_finite() {
        return None;
    }
    let size = iv
        .iter()
        .map(|i| (i.right.le - first.le).length())
        .fold(0.0, f64::max)
        + first.chord.abs();
    let mut v = 0.0;
    for i in &iv {
        if i.left.ainc != first.ainc || i.right.ainc != first.ainc {
            return None;
        }
        for p in [i.left.le, i.right.le] {
            if (p - first.le).dot(n).abs() > 1e-14 * size {
                return None;
            }
        }
        let d = i.right.le - i.left.le;
        let l = (d - d.dot(e) * e).length();
        let (c0, c1) = (i.left.chord.abs(), i.right.chord.abs());
        v += l * (c0 * c0 + c0 * c1 + c1 * c1) / 3.0;
    }
    Some(ratio * v)
}

#[test]
fn every_sample() {
    let dir = runs_dir();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    let (mut files, mut plated, mut exact) = (0, 0, 0);
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let Ok(file) = load_avl_bytes(&bytes, &dir) else {
            continue;
        };
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let c = case_solids(&file, &dir, latin1, 16).unwrap();
        files += 1;
        for n in [2, 9] {
            let p = c.with_plates(&file, &dir, latin1, 0.02, n).unwrap();
            assert!(
                !p.skipped
                    .iter()
                    .any(|s| matches!(s.kind, SolidKind::Surface { .. })),
                "{name}: {:?}",
                p.skipped
            );
            assert_eq!(
                p.skipped,
                c.skipped
                    .iter()
                    .filter(|s| !matches!(s.kind, SolidKind::Surface { .. }))
                    .cloned()
                    .collect::<Vec<_>>()
            );
            // The old solids, unchanged and in order, among the new ones.
            let mut old = c.solids.iter().peekable();
            for s in &p.solids {
                if old.peek() == Some(&s) {
                    old.next();
                }
            }
            assert!(old.next().is_none(), "{name}");
            // AVL's order: surfaces by index (image after its surface),
            // then bodies.
            let keys: Vec<(usize, usize, usize)> = p
                .solids
                .iter()
                .map(|s| match s.kind {
                    SolidKind::Surface { index } => (0, index, 0),
                    SolidKind::SurfaceImage { index } => (0, index, 1),
                    SolidKind::Body { index } => (1, index, 0),
                    SolidKind::BodyImage { index } => (1, index, 1),
                })
                .collect();
            assert!(keys.windows(2).all(|w| w[0] < w[1]), "{name}: {keys:?}");
            for s in &p.solids {
                let w = check(&s.triangles).unwrap_or_else(|e| panic!("{name} {}: {e}", s.name));
                assert!(w.volume > 0.0);
            }
            let new = p.solids.len() - c.solids.len();
            if n == 2 {
                plated += file
                    .surfaces
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| {
                        c.skipped
                            .iter()
                            .any(|s| s.kind == SolidKind::Surface { index: *i })
                    })
                    .count();
            }
            assert!(new >= c.skipped.len() - p.skipped.len(), "{name}");
            for s in &p.solids {
                let SolidKind::Surface { index } = s.kind else {
                    continue;
                };
                if !c.skipped.iter().any(|k| k.kind == s.kind) {
                    continue;
                }
                if let Some(want) = planar_volume(&file.surfaces[index], &dir, 0.02) {
                    let v = check(&s.triangles).unwrap().volume;
                    assert!(
                        (v - want).abs() <= 1e-12 * want,
                        "{name} {}: {v} {want}",
                        s.name
                    );
                    if n == 2 {
                        exact += 1;
                    }
                }
            }
        }
    }
    assert_eq!(files, 55);
    // 92 surfaces have no thickness; 74 of them are flat, untwisted and planar.
    assert_eq!((plated, exact), (92, 74), "plated, exact");
}

#[test]
fn case_settings_and_failed_plates() {
    let dir = Path::new(".");
    // Surface 1 is thick, surface 2 is flat but has no span, surface 3 is
    // a flat wing with an image.
    let text = "Test\n0.0\n0 0 0.0\n10.0 2.0 5.0\n0.0 0.0 0.0\n\
        SURFACE\nThick\n8 1.0 10 1.0\nSECTION\n0 0 0 2 0\nNACA\n0012\nSECTION\n0 5 0 2 0\nNACA\n0012\n\
        SURFACE\nInline\n8 1.0 10 1.0\nSECTION\n0 0 5 2 0\nSECTION\n3 0 5 2 0\n\
        SURFACE\nFlat\n8 1.0 10 1.0\nYDUPLICATE\n0.0\nSECTION\n0 1 0 1 0\nSECTION\n0 4 0 1 0\n";
    let file = parse_avl_in(text, dir).unwrap();
    let c = case_solids(&file, dir, false, 16).unwrap();
    assert_eq!(c.solids.len(), 1);
    assert_eq!(c.skipped.len(), 2);
    for r in [0.0, f64::NAN] {
        assert!(matches!(
            c.with_plates(&file, dir, false, r, 4).unwrap_err(),
            PlateError::Ratio(_)
        ));
    }
    assert_eq!(
        c.with_plates(&file, dir, false, 0.02, 1).unwrap_err(),
        PlateError::ChordPoints(1)
    );
    let p = c.with_plates(&file, dir, false, 0.02, 4).unwrap();
    let names: Vec<&str> = p.solids.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Thick", "Flat", "Flat (YDUP)"]);
    assert_eq!(p.solids[0], c.solids[0]);
    assert_eq!(p.skipped.len(), 1);
    assert_eq!(p.skipped[0].name, "Inline");
    let line = file.surfaces[1].sections[0].line;
    assert_eq!(
        p.skipped[0].reason,
        format!(
            "no plate: section at line {line}: the leading edges have no span direction off the chord"
        )
    );
    // The image is the plate mirrored: same volume.
    let v: Vec<f64> = p.solids[1..]
        .iter()
        .map(|s| check(&s.triangles).unwrap().volume)
        .collect();
    let want = 0.02 * 1.0 * 1.0 * 3.0;
    for x in v {
        assert!((x - want).abs() <= 1e-12 * want, "{x}");
    }
}
