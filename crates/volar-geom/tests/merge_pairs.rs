//! T645: a touching surface and image merged into one closed solid.
//!
//! On every touching sample pair (T644): the merged solid passes the
//! watertight checker with Euler characteristic 2; its triangle count is
//! the two solids' less both caps; its volume is the sum of the two (1e-12)
//! and its area the sum less the two caps (1e-12). The merged case keeps
//! every other solid as it was, reads back from ASCII STL, and has one
//! solid fewer per pair.

use volar_geom::input::load_avl_bytes;
use volar_geom::solids::{SolidKind, case_solids, merge_pair, solid_info, touching_pairs};
use volar_geom::watertight::check;
use volar_io::stl::Triangle;
use volar_testdata::runs_dir;

fn cap(t: &[Triangle], y: f64) -> Vec<Triangle> {
    t.iter()
        .filter(|t| t.vertices.iter().all(|p| p[1] == y))
        .copied()
        .collect()
}

#[test]
fn every_touching_sample_pair() {
    let dir = runs_dir();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    let mut merged = 0;
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let Ok(file) = load_avl_bytes(&bytes, &dir) else {
            continue;
        };
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let c = case_solids(&file, &dir, latin1, 16).unwrap();
        let pairs = touching_pairs(&c, &file);
        for p in &pairs {
            let yd = file.surfaces[p.surface].y_duplicate.unwrap();
            let (s, im) = (&c.solids[p.parent], &c.solids[p.image]);
            let m = merge_pair(&c, p, yd);
            assert_eq!(
                (m.name.as_str(), m.kind),
                (s.name.as_str(), SolidKind::Surface { index: p.surface })
            );
            assert_eq!(
                m.triangles.len(),
                s.triangles.len() + im.triangles.len() - 2 * p.cap_triangles,
                "{name}"
            );
            let w = check(&m.triangles).unwrap_or_else(|e| panic!("{name} {}: {e}", s.name));
            assert_eq!(w.euler(), 2, "{name}");
            let (ip, ii) = (solid_info(&s.triangles), solid_info(&im.triangles));
            let caps =
                solid_info(&cap(&s.triangles, yd)).area + solid_info(&cap(&im.triangles, yd)).area;
            let v = ip.volume + ii.volume;
            assert!(
                (w.volume - v).abs() <= 1e-12 * v,
                "{name}: {} vs {v}",
                w.volume
            );
            let a = ip.area + ii.area - caps;
            assert!((w.area - a).abs() <= 1e-12 * a, "{name}");
            // No corner of the merged solid is left only on a cap.
            assert_eq!(
                w.vertices,
                check(&s.triangles).unwrap().vertices * 2 - p.shared,
                "{name}"
            );
            merged += 1;
        }
        let mc = c.with_touching_pairs_merged(&file);
        assert_eq!(mc.solids.len(), c.solids.len() - pairs.len(), "{name}");
        assert_eq!(mc.skipped, c.skipped);
        let mut k = 0;
        for (i, s) in c.solids.iter().enumerate() {
            if pairs.iter().any(|p| p.image == i) {
                continue;
            }
            if let Some(p) = pairs.iter().find(|p| p.parent == i) {
                let yd = file.surfaces[p.surface].y_duplicate.unwrap();
                assert_eq!(mc.solids[k], merge_pair(&c, p, yd), "{name}");
            } else {
                assert_eq!(&mc.solids[k], s, "{name}");
            }
            k += 1;
        }
        for s in &mc.solids {
            assert_eq!(check(&s.triangles).unwrap().euler(), 2, "{name} {}", s.name);
        }
        if !mc.solids.is_empty() {
            let back = volar_io::stl::read_ascii(&mc.ascii_stl().unwrap()).unwrap();
            assert_eq!(back.len(), mc.solids.len(), "{name}");
        }
    }
    assert_eq!(merged, 19);
}

#[test]
fn a_pair_off_y_zero_merges_too() {
    let src = "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nWing\n4 1.0 6 1.0\nYDUPLICATE\n1.5\n\
               SECTION\n0.25 1.5 0.1 1 2\nNACA\n2412\nSECTION\n0.5 3.5 0.3 0.5 -1\nNACA\n4415\n";
    let file = volar_io::avl::parse_avl(src).unwrap();
    let c = case_solids(&file, std::path::Path::new("."), false, 8).unwrap();
    let pairs = touching_pairs(&c, &file);
    assert_eq!(pairs.len(), 1);
    let m = merge_pair(&c, &pairs[0], 1.5);
    let w = check(&m.triangles).unwrap();
    assert_eq!(w.euler(), 2);
    let v = solid_info(&c.solids[0].triangles).volume * 2.0;
    assert!((w.volume - v).abs() <= 1e-12 * v);
}
