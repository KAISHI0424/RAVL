//! T666: closing thin blunt trailing edges into sharp ones.
//!
//! - `sharpen_trailing_edge`: gaps up to the fraction become their
//!   midpoint; wider gaps, sharp edges and fraction 0 leave the shape bit
//!   for bit.
//! - Errors for bad fractions and point counts, with exact messages.
//! - Every sample surface: fraction 0 meshes bit for bit as `wing_mesh`.
//!   At 1 % of the chord, every surface's trailing edge closes. Each solid
//!   stays closed and outward and loses exactly the trailing-edge strip
//!   (a triangle per blunt end of each interval) and one triangle per
//!   blunt tip cap. Its volume
//!   falls, by no more than the strip's quads swept over the span. Its
//!   smallest angle never falls, and it rises on every surface. The new
//!   quality report is pinned in `tests/data/mesh-quality-sharp-te.txt`
//!   (regenerate with `VOLAR_UPDATE_SNAPSHOTS=1`).

use std::path::Path;
use volar_geom::input::load_avl_bytes;
use volar_geom::loft::{
    WingMeshError, sharpen_trailing_edge, wing_mesh, wing_mesh_sharp_te, wing_mesh_with,
};
use volar_geom::placement::surface_intervals;
use volar_geom::quality::mesh_quality;
use volar_geom::section::{SectionShape, section_shape};
use volar_geom::solids::{SolidKind, case_solids, stl_name};
use volar_geom::watertight::check;
use volar_io::avl::parse_avl_in;
use volar_testdata::{runs_dir, workspace_root};

fn naca0012() -> SectionShape {
    let file = parse_avl_in(
        "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n8 1 10 1\nSECTION\n0 0 0 1 0\nNACA\n0012\nSECTION\n0 1 0 1 0\nNACA\n0012\n",
        Path::new("."),
    )
    .unwrap();
    section_shape(&file.surfaces[0].sections[0], Path::new(".")).unwrap()
}

fn te_gap(s: &SectionShape) -> f64 {
    let n = s.stations();
    (s.x_upper[n - 1] - s.x_lower[n - 1]).hypot(s.z_upper[n - 1] - s.z_lower[n - 1])
}

/// Area (chord units) of the trailing-edge strip's quad: the last two
/// upper and lower outline points.
fn te_quad(s: &SectionShape) -> f64 {
    let n = s.stations();
    let p = [
        (s.x_upper[n - 2], s.z_upper[n - 2]),
        (s.x_upper[n - 1], s.z_upper[n - 1]),
        (s.x_lower[n - 1], s.z_lower[n - 1]),
        (s.x_lower[n - 2], s.z_lower[n - 2]),
    ];
    let mut a = 0.0;
    for i in 0..4 {
        let (x0, z0) = p[i];
        let (x1, z1) = p[(i + 1) % 4];
        a += x0 * z1 - x1 * z0;
    }
    (0.5 * a).abs()
}

#[test]
fn sharpen_one_shape() {
    let s = naca0012();
    let g = te_gap(&s);
    // AVL's NACA thickness formula leaves a blunt edge of 0.252 % chord.
    assert!((g - 0.00252).abs() < 1e-5, "{g}");
    for f in [0.0, g * (1.0 - 1e-12), 1e-6] {
        assert_eq!(sharpen_trailing_edge(&s, f), s, "{f}");
    }
    for f in [g, 0.01, 1.0, f64::INFINITY] {
        let t = sharpen_trailing_edge(&s, f);
        let n = s.stations();
        assert_eq!(
            t.x_upper[n - 1],
            0.5 * (s.x_upper[n - 1] + s.x_lower[n - 1])
        );
        assert_eq!(
            t.z_upper[n - 1],
            0.5 * (s.z_upper[n - 1] + s.z_lower[n - 1])
        );
        assert_eq!(
            (t.x_lower[n - 1], t.z_lower[n - 1]),
            (t.x_upper[n - 1], t.z_upper[n - 1])
        );
        // Nothing else moves.
        let mut back = t.clone();
        for v in [
            &mut back.x_upper,
            &mut back.x_lower,
            &mut back.z_upper,
            &mut back.z_lower,
        ] {
            v.pop();
        }
        let mut orig = s.clone();
        for v in [
            &mut orig.x_upper,
            &mut orig.x_lower,
            &mut orig.z_upper,
            &mut orig.z_lower,
        ] {
            v.pop();
        }
        assert_eq!(back, orig);
        // A sharp edge stays as it is.
        assert_eq!(sharpen_trailing_edge(&t, f), t);
    }
}

#[test]
fn errors() {
    let file = parse_avl_in(
        "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n8 1 10 1\nSECTION\n0 0 0 1 0\nNACA\n0012\nSECTION\n0 1 0 1 0\nNACA\n0012\n",
        Path::new("."),
    )
    .unwrap();
    let s = &file.surfaces[0];
    for f in [-1e-9, f64::NAN, f64::INFINITY] {
        let e = wing_mesh_sharp_te(s, Path::new("."), None, f).unwrap_err();
        assert!(matches!(e, WingMeshError::SharpTe(x) if x.to_bits() == f.to_bits()));
    }
    assert_eq!(
        WingMeshError::SharpTe(-0.5).to_string(),
        "sharp trailing edge fraction -0.5 must be a finite number from 0 up"
    );
    assert_eq!(
        wing_mesh_sharp_te(s, Path::new("."), Some(1), 0.01).unwrap_err(),
        WingMeshError::ChordPoints(1)
    );
    // With chord points, the resampled outline's edge is closed.
    let m = wing_mesh_sharp_te(s, Path::new("."), Some(20), 0.01).unwrap();
    let m0 = wing_mesh_with(s, Path::new("."), 20).unwrap();
    assert_eq!(m.triangles.len(), m0.triangles.len() - 2 - 2);
    check(&m.stl_triangles()).unwrap();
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
    let mut lines = Vec::new();
    let (mut surfaces, mut worst_ratio) = (0, 0.0f64);
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let Ok(file) = load_avl_bytes(&bytes, &dir) else {
            continue;
        };
        for s in &file.surfaces {
            let Ok(m0) = wing_mesh(s, &dir) else {
                continue;
            };
            surfaces += 1;
            assert_eq!(
                wing_mesh_sharp_te(s, &dir, None, 0.0).unwrap(),
                m0,
                "{name}"
            );
            let m1 = wing_mesh_sharp_te(s, &dir, None, 0.01).unwrap();
            let shapes: Vec<SectionShape> = s
                .sections
                .iter()
                .map(|sec| section_shape(sec, &dir).unwrap())
                .collect();
            // d81's first section is already sharp (gap 5e-17, closed by the
            // loft's own tolerance): count the blunt ones.
            let tol = volar_geom::loft::EDGE_TOLERANCE;
            let blunt: Vec<bool> = shapes.iter().map(|sh| te_gap(sh) > tol).collect();
            assert!(shapes.iter().all(|sh| te_gap(sh) <= 0.01), "{name}");
            let r = shapes.len();
            // An interval's strip has a triangle per blunt end (the other
            // collapses where an end is already sharp).
            let strip: usize = (0..r - 1)
                .map(|k| usize::from(blunt[k]) + usize::from(blunt[k + 1]))
                .sum();
            let caps = usize::from(blunt[0]) + usize::from(blunt[r - 1]);
            assert_eq!(
                m1.triangles.len(),
                m0.triangles.len() - strip - caps,
                "{name} {}",
                s.name
            );
            let w0 = check(&m0.stl_triangles()).unwrap();
            let w1 = check(&m1.stl_triangles()).unwrap();
            assert!(w1.volume < w0.volume, "{name}");
            let bound: f64 = surface_intervals(s)
                .iter()
                .zip(shapes.windows(2))
                .map(|(i, w)| {
                    let dy = (i.right.le.y - i.left.le.y).abs();
                    let a = te_quad(&w[0]) * i.left.chord * i.left.chord;
                    let b = te_quad(&w[1]) * i.right.chord * i.right.chord;
                    dy * a.max(b)
                })
                .sum();
            let ratio = (w0.volume - w1.volume) / bound;
            assert!(ratio <= 1.0, "{name} {}: {ratio}", s.name);
            worst_ratio = worst_ratio.max(ratio);
            let q0 = mesh_quality(&m0.stl_triangles()).unwrap();
            let q1 = mesh_quality(&m1.stl_triangles()).unwrap();
            assert!(q1.min_angle > q0.min_angle, "{name} {}", s.name);
        }
        // The case as `volar stl` builds it, edges closed.
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let c = case_solids(&file, &dir, latin1, 24).unwrap();
        let sharp = c.with_sharp_trailing_edges(&file, &dir, 0.01).unwrap();
        assert_eq!(sharp.skipped, c.skipped);
        assert_eq!(c.with_sharp_trailing_edges(&file, &dir, 0.0).unwrap(), c);
        assert_eq!(sharp.solids.len(), c.solids.len());
        for (s, old) in sharp.solids.iter().zip(&c.solids) {
            assert_eq!(s.kind, old.kind);
            if matches!(s.kind, SolidKind::Body { .. } | SolidKind::BodyImage { .. }) {
                assert_eq!(s.triangles, old.triangles);
            }
        }
        let sharp = sharp.with_touching_pairs_merged(&file);
        for s in &sharp.solids {
            check(&s.triangles).unwrap_or_else(|e| panic!("{name} {}: {e}", s.name));
            let q = mesh_quality(&s.triangles).unwrap();
            lines.push(format!(
                "{name}: {}: min angle {:.3} deg (triangle {}), max edge ratio {:.1} (triangle {})",
                stl_name(&s.name),
                q.min_angle.to_degrees(),
                q.min_angle_triangle,
                q.max_edge_ratio,
                q.max_edge_ratio_triangle
            ));
        }
    }
    assert_eq!(surfaces, 29);
    // The largest share of the bound actually removed is 0.303 (b737 and
    // the thin wings are far below it).
    assert!(worst_ratio > 0.25 && worst_ratio < 0.31, "{worst_ratio}");
    let text = lines.join("\n") + "\n";
    let path = workspace_root().join("tests/data/mesh-quality-sharp-te.txt");
    if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(text, want, "tests/data/mesh-quality-sharp-te.txt");
}
