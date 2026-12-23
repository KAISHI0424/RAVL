//! T604: the sample wing meshes (T603) through the watertight checker
//! (T129) and the STL writer and readers (T126). Every mesh passes the
//! check with the mesh's own counts, volume and area; ASCII STL round
//! trips exactly; binary STL (f32) round trips to the f32 corners and the
//! rounded mesh stays watertight.

use volar_geom::loft::{IndexedMesh, wing_mesh};
use volar_geom::watertight::check;
use volar_io::avl::parse_avl_in;
use volar_io::stl::{Solid, Triangle, read_ascii, read_binary, write_ascii, write_binary};
use volar_testdata::workspace_root;

/// Every sample surface that meshes, with a label.
fn sample_meshes() -> Vec<(String, IndexedMesh)> {
    let dir = workspace_root().join("reference/avl-3.52/runs");
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    let mut out = Vec::new();
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let src = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
        let file = parse_avl_in(&src, &dir).unwrap();
        for s in &file.surfaces {
            if let Ok(m) = wing_mesh(s, &dir) {
                out.push((format!("{name} {}", s.name), m));
            }
        }
    }
    out
}

#[test]
fn every_sample_wing_mesh_is_watertight() {
    let meshes = sample_meshes();
    assert_eq!(meshes.len(), 29);
    for (label, m) in &meshes {
        let w = check(&m.stl_triangles()).unwrap_or_else(|e| panic!("{label}: {e}"));
        assert_eq!(w.triangles, m.triangles.len(), "{label}");
        // No two mesh vertices share coordinates, so the checker (which
        // matches corners by value) sees the same vertices.
        assert_eq!(w.vertices, m.vertices.len(), "{label}");
        assert_eq!(w.euler(), 2, "{label}");
        let v = m.volume();
        assert!(
            (w.volume - v).abs() <= 1e-12 * v,
            "{label}: {} vs {v}",
            w.volume
        );
        assert!((w.area - m.area()).abs() <= 1e-12 * m.area(), "{label}");
    }
}

fn solid_name(label: &str) -> String {
    label
        .chars()
        .map(|c| if c.is_ascii_graphic() { c } else { '_' })
        .collect()
}

#[test]
fn ascii_stl_round_trips_exactly() {
    let meshes = sample_meshes();
    let solids: Vec<Solid> = meshes
        .iter()
        .map(|(label, m)| Solid::new(solid_name(label), m.stl_triangles()))
        .collect();
    let text = write_ascii(&solids).unwrap();
    let back = read_ascii(&text).unwrap();
    assert_eq!(back.len(), solids.len());
    for (s, r) in solids.iter().zip(&back) {
        assert_eq!(r.name, s.name);
        let tris: Vec<Triangle> = r.facets.iter().map(|f| f.triangle).collect();
        assert_eq!(tris, s.triangles, "{}", s.name);
        for f in &r.facets {
            assert_eq!(f.normal, f.triangle.normal(), "{}", s.name);
        }
        check(&tris).unwrap();
    }
}

#[test]
fn binary_stl_round_trips_to_f32_and_stays_watertight() {
    for (label, m) in sample_meshes() {
        let solid = Solid::new(solid_name(&label), m.stl_triangles());
        let bytes = write_binary(&solid).unwrap();
        assert_eq!(bytes.len(), 84 + 50 * solid.triangles.len());
        let back = read_binary(&bytes).unwrap();
        assert_eq!(back.volar_name(), Some(solid.name.as_str()));
        let f32_tris: Vec<Triangle> = solid
            .triangles
            .iter()
            .map(|t| {
                let r = |p: [f64; 3]| p.map(|x| f64::from(x as f32));
                Triangle::new(r(t.vertices[0]), r(t.vertices[1]), r(t.vertices[2]))
            })
            .collect();
        let read: Vec<Triangle> = back.facets.iter().map(|f| f.triangle).collect();
        assert_eq!(read, f32_tris, "{label}");
        let w = check(&read).unwrap_or_else(|e| panic!("{label} (f32): {e}"));
        let v = m.volume();
        // f32 corners move by about 6e-8 of the coordinates' size.
        assert!(
            (w.volume - v).abs() <= 1e-5 * v,
            "{label}: {} vs {v}",
            w.volume
        );
    }
}
