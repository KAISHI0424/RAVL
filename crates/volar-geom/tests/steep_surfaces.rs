//! T2562: a fin or another steep surface with airfoils is as thick across
//! its own plane as a level wing is in z (`volar_geom::loft::steep_normals`).

use std::path::Path;

use proptest::prelude::*;
use volar_geom::Vec3;
use volar_geom::loft::{
    MeshOptions, place_point, place_point_across, steep_normals, wing_mesh, wing_mesh_opts,
};
use volar_geom::outline::closed_outline;
use volar_geom::placement::{PlacedSection, surface_intervals};
use volar_geom::section::section_shape;
use volar_geom::solids::case_solids;
use volar_geom::watertight::check;
use volar_io::avl::{AvlFile, parse_avl_in};
use volar_testdata::runs_dir;

/// One surface through `sections` (`x y z chord ainc`), all `airfoil`.
fn file(sections: &[[f64; 5]], airfoil: &str, ydup: bool) -> AvlFile {
    let mut t = String::from("Test\n0.0\n0 0 0.0\n10.0 2.0 5.0\n0.0 0.0 0.0\nSURFACE\nS\n8 1.0\n");
    if ydup {
        t.push_str("YDUPLICATE\n0.0\n");
    }
    for [x, y, z, c, a] in sections {
        t.push_str(&format!(
            "SECTION\n{x} {y} {z} {c} {a} 6 1.0\nNACA\n{airfoil}\n"
        ));
    }
    parse_avl_in(&t, Path::new(".")).unwrap()
}

fn volume(f: &AvlFile) -> f64 {
    let m = wing_mesh(&f.surfaces[0], Path::new(".")).unwrap();
    check(&m.stl_triangles()).unwrap().volume
}

fn placed(f: &AvlFile) -> Vec<PlacedSection> {
    let i = surface_intervals(&f.surfaces[0]);
    let last = i.last().unwrap().right;
    i.iter().map(|i| i.left).chain([last]).collect()
}

proptest! {
    /// A planar, untwisted surface at any roll angle and incidence encloses
    /// `A W (c0^2 + c0 c1 + c1^2) / 3`, `A` its airfoil's area at unit
    /// chord. `W` is the whole span when it is steep, since its sections
    /// stand across it, and the span in y otherwise, since they are then
    /// parallel to the x-z plane, as before.
    #[test]
    fn volume_at_any_roll_angle(
        roll in 0.0..360.0_f64,
        span in 0.5..20.0_f64,
        sweep in -3.0..3.0_f64,
        c0 in 0.3..4.0_f64,
        c1 in 0.3..4.0_f64,
        ainc in -10.0..10.0_f64,
        airfoil in prop::sample::select(vec!["0009", "2412", "4415"]),
    ) {
        let (s, c) = roll.to_radians().sin_cos();
        prop_assume!((c.abs() - std::f64::consts::FRAC_1_SQRT_2).abs() > 1e-9);
        let f = file(
            &[[1.0, 30.0, 5.0, c0, ainc], [1.0 + sweep, 30.0 + span * c, 5.0 + span * s, c1, ainc]],
            airfoil,
            false,
        );
        let steep = c.abs() < std::f64::consts::FRAC_1_SQRT_2;
        prop_assert_eq!(steep_normals(&placed(&f), None).is_some(), steep);
        let shape = section_shape(&f.surfaces[0].sections[0], Path::new(".")).unwrap();
        let area = closed_outline(&shape).unwrap().signed_area();
        let w = if steep { span } else { span * c.abs() };
        let want = area * w * (c0 * c0 + c0 * c1 + c1 * c1) / 3.0;
        let v = volume(&f);
        prop_assert!((v - want).abs() <= 1e-10 * want, "{v} {want}");
    }

    /// Along z the general placement is the old one, to rounding.
    #[test]
    fn along_z_is_place_point(
        le in prop::array::uniform3(-9.0..9.0_f64),
        chord in prop_oneof![-3.0..-0.1_f64, 0.1..3.0_f64],
        ainc in -1.0..1.0_f64,
        x in 0.0..1.0_f64,
        z in -0.2..0.2_f64,
    ) {
        let at = PlacedSection {
            le: Vec3::from_array(le),
            chord,
            ainc,
            chsin: chord * ainc.sin(),
            chcos: chord * ainc.cos(),
        };
        let a = place_point(&at, x, z);
        let b = place_point_across(&at, x, z, Vec3::new(0.0, 0.0, 1.0));
        prop_assert!((a - b).length() <= 4.0 * f64::EPSILON * (a.length() + chord.abs()), "{a} {b}");
        prop_assert_eq!((a.x, a.y), (b.x, b.y));
    }
}

/// A fin is the wing with the same sections turned a quarter turn about the
/// x axis, corner by corner: camber, twist, taper and sweep included.
#[test]
fn a_fin_is_a_wing_turned_up() {
    let s = [
        [0.0, 0.0, 0.0, 2.0, 3.0],
        [0.4, 1.5, 0.0, 1.5, 0.0],
        [1.0, 4.0, 0.0, 0.8, -2.0],
    ];
    let up = s.map(|[x, y, _, c, a]| [x, 0.0, y, c, a]);
    for options in [
        MeshOptions::default(),
        MeshOptions {
            chord_points: Some(11),
            sharp_te: Some(0.01),
            max_aspect: Some(5.0),
            ..MeshOptions::default()
        },
    ] {
        let mesh = |f: &AvlFile| {
            wing_mesh_opts(&f.surfaces[0], Path::new("."), &options)
                .unwrap()
                .stl_triangles()
        };
        let wing = mesh(&file(&s, "2412", false));
        let fin = mesh(&file(&up, "2412", false));
        assert_eq!(wing.len(), fin.len());
        for (w, f) in wing.iter().zip(&fin) {
            for (p, q) in w.vertices.iter().zip(&f.vertices) {
                let want = [p[0], -p[2], p[1]];
                for k in 0..3 {
                    assert!((q[k] - want[k]).abs() <= 1e-15 * 4.0, "{q:?} {want:?}");
                }
            }
        }
    }
}

/// A V-tail at 60 degrees whose root is on the mirror plane meets its
/// image there, so the pair is one closed solid; so does a wing with an
/// upright winglet. A fin standing on that plane stays thick across it.
#[test]
fn mirrored_steep_surfaces() {
    let vtail = [[0.0, 0.0, 0.0, 1.0, 0.0], [0.5, 1.0, 1.7320508, 0.6, 0.0]];
    let winglet = [
        [0.0, 0.0, 0.0, 2.0, 1.0],
        [0.2, 5.0, 0.2, 1.5, 0.0],
        [0.8, 5.3, 1.5, 0.7, 0.0],
    ];
    let dir = Path::new(".");
    for s in [&vtail[..], &winglet[..]] {
        let f = file(s, "2412", true);
        let n = steep_normals(&placed(&f), Some(0.0)).unwrap();
        assert_eq!(n[0], Vec3::new(0.0, 0.0, 1.0));
        for n in &n[1..] {
            assert!(
                n.y < 0.0 && n.z > 0.0 && (n.length() - 1.0).abs() < 1e-15,
                "{n}"
            );
        }
        let c = case_solids(&f, dir, false, 16).unwrap();
        let m = c.with_touching_pairs_merged(&f);
        assert_eq!((c.solids.len(), m.solids.len()), (2, 1));
        let v = check(&m.solids[0].triangles).unwrap().volume;
        let one = check(&c.solids[0].triangles).unwrap().volume;
        assert!(one > 0.0 && (v - 2.0 * one).abs() <= 1e-12 * v, "{v} {one}");
    }
    let fin = file(
        &[[0.0, 0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 2.0, 1.0, 0.0]],
        "0009",
        true,
    );
    let n = steep_normals(&placed(&fin), Some(0.0)).unwrap();
    assert!(n.iter().all(|n| *n == Vec3::new(0.0, -1.0, 0.0)), "{n:?}");
    assert!(volume(&fin) > 0.0);
}

/// No span in the y-z plane: no normal, and the old placement.
#[test]
fn sections_in_line_have_no_normal() {
    let f = file(
        &[[0.0, 1.0, 1.0, 1.0, 0.0], [2.0, 1.0, 1.0, 1.0, 0.0]],
        "0009",
        false,
    );
    assert_eq!(steep_normals(&placed(&f), None), None);
    assert_eq!(steep_normals(&[], None), None);
}

/// No sample has a steep surface with airfoils: the ones that are steep are
/// flat, so no sample's default solids moved.
#[test]
fn steep_samples_are_flat() {
    let dir = runs_dir();
    let (mut steep, mut surfaces) = (0, 0);
    for e in std::fs::read_dir(&dir).unwrap() {
        let path = e.unwrap().path();
        if path.extension().is_none_or(|x| x != "avl") {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        let Ok(f) = volar_geom::input::load_avl_bytes(&bytes, &dir) else {
            continue;
        };
        for s in &f.surfaces {
            surfaces += 1;
            let i = surface_intervals(s);
            let placed: Vec<_> = i
                .iter()
                .map(|i| i.left)
                .chain(i.last().map(|i| i.right))
                .collect();
            if steep_normals(&placed, s.y_duplicate).is_some() {
                steep += 1;
                assert!(wing_mesh(s, &dir).is_err(), "{} {}", path.display(), s.name);
            }
        }
    }
    assert_eq!((steep, surfaces), (29, 121));
}
