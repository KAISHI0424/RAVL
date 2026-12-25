//! T2976: `loft::thinnest_section`, the thinnest section of a surface.
//!
//! - A tapered wing drawn by hand: which section, its thickness against the
//!   NACA share times the chord, `SCALE`, a negative one too; a flat section
//!   counts as 0, or with `flat_thickness`; the first of equal ones.
//! - A straight NACA wing without incidence: equal to the height of its mesh
//!   at the thinnest section (a chordwise station stands at 30 %).
//! - Every surface of every sample: the least of its sections' largest
//!   thickness times the file's chord and x scale, bit for bit.
//! - A surface that can't be placed or has one section has none.

use std::path::Path;

use volar_geom::input::load_avl_bytes;
use volar_geom::loft::{thinnest_section, wing_mesh};
use volar_geom::section::solid_shape;
use volar_io::avl::AvlFile;
use volar_testdata::runs_dir;

/// A wing with a section per `(y, chord, airfoil keyword lines)`.
fn wing(scale: f64, sections: &[(f64, f64, &str)]) -> AvlFile {
    let mut text = format!(
        "Wing\n0.0\n0 0 0.0\n1.0 1.0 1.0\n0.0 0.0 0.0\nSURFACE\nWing\n4 1.0 8 1.0\n\
         SCALE\n{scale} 1.0 1.0\n"
    );
    for (y, chord, airfoil) in sections {
        text += &format!("SECTION\n0.0 {y} 0.0 {chord} 0.0\n{airfoil}");
    }
    load_avl_bytes(text.as_bytes(), Path::new("")).unwrap()
}

fn close(got: Option<(usize, f64)>, section: usize, thickness: f64) {
    let (k, t) = got.unwrap();
    assert_eq!(k, section);
    assert!(
        (t - thickness).abs() <= 1e-3 * thickness,
        "{t} is not {thickness}"
    );
}

#[test]
fn a_tapered_wing_by_hand() {
    let here = Path::new("");
    let sections = [
        (0.0, 2.0, "NACA\n0012\n"),
        (3.0, 1.0, "NACA\n0015\n"),
        (5.0, 1.5, "NACA\n0009\n"),
    ];
    // 0.24, 0.15 and 0.135.
    let f = wing(1.0, &sections);
    close(thinnest_section(&f.surfaces[0], here, None), 2, 0.135);
    let f = wing(1.0, &sections[..2]);
    close(thinnest_section(&f.surfaces[0], here, None), 1, 0.15);
    for scale in [2.0, -2.0] {
        let f = wing(scale, &sections);
        close(thinnest_section(&f.surfaces[0], here, None), 2, 0.27);
    }

    // A flat tip: no thickness, or the one it is given.
    let flat = [sections[0], (3.0, 1.0, ""), sections[2]];
    let f = wing(1.0, &flat);
    assert_eq!(thinnest_section(&f.surfaces[0], here, None), Some((1, 0.0)));
    assert_eq!(
        thinnest_section(&f.surfaces[0], here, Some(0.1)),
        Some((1, 0.1))
    );
    close(thinnest_section(&f.surfaces[0], here, Some(0.14)), 2, 0.135);

    // Equal sections: the first.
    let f = wing(1.0, &[sections[1], (4.0, 1.0, "NACA\n0015\n")]);
    close(thinnest_section(&f.surfaces[0], here, None), 0, 0.15);

    // One section left makes no wing.
    let mut one = f.surfaces[0].clone();
    one.sections.truncate(1);
    assert_eq!(thinnest_section(&one, here, None), None);
}

#[test]
fn as_high_as_the_mesh() {
    let f = wing(
        1.0,
        &[(0.0, 1.0, "NACA\n0012\n"), (4.0, 0.5, "NACA\n0010\n")],
    );
    let (k, t) = thinnest_section(&f.surfaces[0], Path::new(""), None).unwrap();
    assert_eq!(k, 1);
    let mesh = wing_mesh(&f.surfaces[0], Path::new("")).unwrap();
    let tip = mesh.vertices.iter().filter(|v| v.y == 4.0).map(|v| v.z);
    let (lo, hi) = tip.fold((0.0f64, 0.0f64), |(lo, hi), z| (lo.min(z), hi.max(z)));
    assert!((t - (hi - lo)).abs() <= 1e-3 * t, "{t} and {}", hi - lo);
}

#[test]
fn every_sample_is_its_sections() {
    let mut names: Vec<_> = std::fs::read_dir(runs_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "avl"))
        .collect();
    names.sort();
    let (mut surfaces, mut flat) = (0, 0);
    for path in names {
        let bytes = std::fs::read(&path).unwrap();
        let file = load_avl_bytes(&bytes, &runs_dir()).unwrap();
        for s in &file.surfaces {
            for given in [None, Some(0.02)] {
                let size = |k: usize| {
                    let shape = solid_shape(&s.sections[k], &runs_dir()).unwrap();
                    let share = shape.largest_thickness().map(|[_, t]| t);
                    share.or(given).unwrap_or(0.0) * (s.scale[0] * s.sections[k].chord).abs()
                };
                let sizes: Vec<f64> = (0..s.sections.len()).map(size).collect();
                let least = sizes.iter().copied().fold(f64::INFINITY, f64::min);
                let k = sizes.iter().position(|t| *t == least).unwrap();
                let got = thinnest_section(s, &runs_dir(), given);
                assert_eq!(got, Some((k, least)), "{} {}", path.display(), s.name);
                surfaces += 1;
                flat += usize::from(least == 0.0);
            }
        }
    }
    assert_eq!((surfaces, flat), (242, 92));
}
