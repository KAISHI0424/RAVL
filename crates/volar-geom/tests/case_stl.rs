//! T642: a whole case as one ASCII STL file with a named solid per
//! surface, body and image.
//!
//! - Names: exact mapping to STL/OpenFOAM patch names, and duplicates made
//!   unique with `_2`, `_3`.
//! - Exact text of a two-solid case.
//! - Every sample: the file reads back to the same solids (names in order,
//!   every corner bit for bit, unit normals pointing out).

use volar_geom::input::load_avl_bytes;
use volar_geom::solids::{
    CaseSolids, NamedSolid, SolidKind, case_solids, stl_name, unique_stl_names,
};
use volar_io::stl::{Triangle, read_ascii};
use volar_testdata::runs_dir;

#[test]
fn names() {
    for (name, want) in [
        ("Wing", "Wing"),
        ("Wing (YDUP)", "Wing_YDUP"),
        ("Fuse pod", "Fuse_pod"),
        ("  Fuse   pod  ", "Fuse_pod"),
        ("a/b;c{d}\"e\"", "a_b_c_d_e"),
        ("H-stab.1", "H-stab.1"),
        ("__x__", "x"),
        ("Aile \u{e9}", "Aile"),
        ("\u{e9}", "solid"),
        ("", "solid"),
        ("   ", "solid"),
        ("tab\there", "tab_here"),
    ] {
        assert_eq!(stl_name(name), want, "{name:?}");
    }
    assert_eq!(
        unique_stl_names([
            "Wing",
            "Wing",
            "Wing_2",
            "Wing",
            "Wing (YDUP)",
            "Wing YDUP",
            ""
        ]),
        [
            "Wing",
            "Wing_2",
            "Wing_2_2",
            "Wing_3",
            "Wing_YDUP",
            "Wing_YDUP_2",
            "solid"
        ]
    );
}

#[test]
fn two_solids_exact_text() {
    let t = |a, b, c| Triangle::new(a, b, c);
    let c = CaseSolids {
        solids: vec![
            NamedSolid {
                name: "Wing".into(),
                kind: SolidKind::Surface { index: 0 },
                triangles: vec![t([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0])],
            },
            NamedSolid {
                name: "Wing (YDUP)".into(),
                kind: SolidKind::SurfaceImage { index: 0 },
                triangles: vec![t([0.0, 0.0, 0.0], [0.0, -1.0, 0.0], [1.0, 0.0, 0.5])],
            },
        ],
        skipped: Vec::new(),
    };
    let text = c.ascii_stl().unwrap();
    // The second normal: (0,-1,0) x (1,0,0.5) = (-0.5, 0, 1), over its
    // length sqrt(1.25).
    let n = 1.25f64.sqrt();
    let want = format!(
        "solid Wing\n  facet normal 0e0 0e0 1e0\n    outer loop\n      vertex 0e0 0e0 0e0\n      \
         vertex 1e0 0e0 0e0\n      vertex 0e0 1e0 0e0\n    endloop\n  endfacet\nendsolid Wing\n\
         solid Wing_YDUP\n  facet normal {:e} 0e0 {:e}\n    outer loop\n      vertex 0e0 0e0 0e0\n      \
         vertex 0e0 -1e0 0e0\n      vertex 1e0 0e0 5e-1\n    endloop\n  endfacet\nendsolid Wing_YDUP\n",
        -0.5 / n,
        1.0 / n
    );
    assert_eq!(text, want);
}

#[test]
fn every_sample_reads_back() {
    let dir = runs_dir();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    let (mut files, mut solids, mut renamed) = (0, 0, 0);
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let Ok(file) = load_avl_bytes(&bytes, &dir) else {
            continue;
        };
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let c = case_solids(&file, &dir, latin1, 16).unwrap();
        if c.solids.is_empty() {
            continue;
        }
        files += 1;
        let text = c.ascii_stl().unwrap();
        let back = read_ascii(&text).unwrap();
        let want_names = unique_stl_names(c.solids.iter().map(|s| s.name.as_str()));
        let got_names: Vec<&str> = back.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(got_names, want_names, "{name}");
        let mut seen = std::collections::HashSet::new();
        assert!(
            got_names.iter().all(|n| seen.insert(*n)),
            "{name}: names not unique"
        );
        for (s, r) in c.solids.iter().zip(&back) {
            renamed += usize::from(s.name != r.name);
            assert_eq!(r.facets.len(), s.triangles.len(), "{name} {}", s.name);
            for (f, t) in r.facets.iter().zip(&s.triangles) {
                for (a, b) in f
                    .triangle
                    .vertices
                    .iter()
                    .flatten()
                    .zip(t.vertices.iter().flatten())
                {
                    assert_eq!(a.to_bits(), b.to_bits(), "{name} {}", s.name);
                }
                let n = f.normal;
                let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                assert!((len - 1.0).abs() < 1e-12, "{name} {}: {n:?}", s.name);
                assert_eq!(n, t.normal(), "{name} {}", s.name);
            }
            solids += 1;
        }
    }
    println!("{files} files, {solids} solids, {renamed} renamed");
    assert_eq!(solids, 65);
    assert!(renamed >= 27, "{renamed}");
}
