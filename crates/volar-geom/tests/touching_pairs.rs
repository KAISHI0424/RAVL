//! T644: surface solids that touch their `YDUPLICATE` image on the plane.
//!
//! - Every sample: the exact list (file, surface, shared corners, cap
//!   triangles), committed in `tests/data/touching-pairs.txt`
//!   (regenerate with `VOLAR_UPDATE_SNAPSHOTS=1`).
//! - Each pair: the parent's and image's corners on the plane are equal
//!   bit for bit, the cap is a whole end ring of the parent (every corner
//!   on the plane belongs to a cap triangle), the two caps have equal area
//!   and opposite normals.
//! - A wing moved off the plane does not touch its image.

use volar_geom::input::load_avl_bytes;
use volar_geom::solids::{case_solids, solid_info, touching_pairs};
use volar_io::stl::Triangle;
use volar_testdata::{runs_dir, workspace_root};

fn cap(t: &[Triangle], y: f64) -> Vec<Triangle> {
    t.iter()
        .filter(|t| t.vertices.iter().all(|p| p[1] == y))
        .copied()
        .collect()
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
    let (mut pairs, mut with_images) = (0, 0);
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let Ok(file) = load_avl_bytes(&bytes, &dir) else {
            continue;
        };
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let c = case_solids(&file, &dir, latin1, 16).unwrap();
        with_images += c
            .solids
            .iter()
            .filter(|s| matches!(s.kind, volar_geom::solids::SolidKind::SurfaceImage { .. }))
            .count();
        for p in touching_pairs(&c, &file) {
            let yd = file.surfaces[p.surface].y_duplicate.unwrap();
            let (s, im) = (&c.solids[p.parent], &c.solids[p.image]);
            let (cs, ci) = (cap(&s.triangles, yd), cap(&im.triangles, yd));
            assert_eq!(cs.len(), p.cap_triangles, "{name}");
            assert_eq!(ci.len(), cs.len(), "{name}");
            // Every corner on the plane is a cap corner.
            let corners = |t: &[Triangle]| {
                let mut v: Vec<[u64; 3]> = t
                    .iter()
                    .flat_map(|t| t.vertices)
                    .filter(|q| q[1] == yd)
                    .map(|q| q.map(f64::to_bits))
                    .collect();
                v.sort();
                v.dedup();
                v
            };
            assert_eq!(corners(&s.triangles), corners(&cs), "{name}");
            assert_eq!(corners(&s.triangles), corners(&im.triangles), "{name}");
            assert_eq!(corners(&cs).len(), p.shared, "{name}");
            // Equal areas, opposite normals (the image cap faces +y where
            // the parent's faces -y, or the other way round).
            let (a, b) = (solid_info(&cs).area, solid_info(&ci).area);
            assert!((a - b).abs() <= 1e-14 * a && a > 0.0, "{name}");
            let ny = |t: &[Triangle]| t.iter().map(|t| t.normal()[1]).sum::<f64>();
            assert!(ny(&cs) * ny(&ci) < 0.0, "{name}");
            for t in cs.iter().chain(&ci) {
                let n = t.normal();
                assert!(
                    n[0] == 0.0 && n[2] == 0.0 && n[1].abs() == 1.0,
                    "{name}: {n:?}"
                );
            }
            lines.push(format!(
                "{name}: surface {} \"{}\": {} corners, {} cap triangles",
                p.surface + 1,
                s.name,
                p.shared,
                p.cap_triangles
            ));
            pairs += 1;
        }
    }
    println!("{pairs} touching pairs of {with_images} surface images");
    let text = lines.join("\n") + "\n";
    let path = workspace_root().join("tests/data/touching-pairs.txt");
    if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(text, want);
    assert!(pairs >= 1);
}

#[test]
fn off_the_plane_does_not_touch() {
    let wing = |y0: f64, ydup: f64| {
        format!(
            "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nWing\n4 1.0 6 1.0\nYDUPLICATE\n{ydup}\n\
             SECTION\n0 {y0} 0 1 0\nNACA\n2412\nSECTION\n0 {} 0 1 0\nNACA\n2412\n",
            y0 + 2.0
        )
    };
    let dir = std::path::Path::new(".");
    for (y0, ydup, touches) in [
        (0.0, 0.0, true),
        (0.5, 0.0, false),
        (1.0, 1.0, true),
        (1.0, 0.75, false),
    ] {
        let file = volar_io::avl::parse_avl(&wing(y0, ydup)).unwrap();
        let c = case_solids(&file, dir, false, 8).unwrap();
        assert_eq!(c.solids.len(), 2);
        let p = touching_pairs(&c, &file);
        assert_eq!(p.len(), usize::from(touches), "y0 {y0}, Ydup {ydup}");
        if touches {
            assert_eq!((p[0].surface, p[0].parent, p[0].image), (0, 0, 1));
        }
    }
}
