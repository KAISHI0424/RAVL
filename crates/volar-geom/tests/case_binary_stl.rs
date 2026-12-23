//! T648: a whole case as one binary STL solid.
//!
//! - The header name lists the STL names as far as they fit (exact text,
//!   edge cases at the 63-byte room).
//! - Every sample: the file is `84 + 50 n` bytes; read back, every corner
//!   equals the `f32`-rounded corner, every normal the `f32` of the `f64`
//!   unit normal, attributes are 0; no triangle collapses in `f32` and every
//!   rounded solid is still watertight with the same counts. The header of
//!   every sample is pinned in `tests/data/case-binary-headers.txt`
//!   (regenerate with `VOLAR_UPDATE_SNAPSHOTS=1`).
//! - Collapsing triangles are reported; an out-of-`f32` corner is refused.

use volar_geom::input::load_avl_bytes;
use volar_geom::solids::{
    BINARY_NAME_ROOM, CaseSolids, NamedSolid, SolidKind, binary_header_name, case_solids,
};
use volar_geom::watertight::check;
use volar_io::stl::{BINARY_HEADER_PREFIX, StlError, Triangle, read_binary};
use volar_testdata::{runs_dir, workspace_root};

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn header_names() {
    assert_eq!(BINARY_NAME_ROOM, 62);
    assert_eq!(binary_header_name(&[]), "none");
    assert_eq!(binary_header_name(&s(&["Wing"])), "Wing");
    assert_eq!(
        binary_header_name(&s(&["Wing", "Wing_YDUP", "Fuse"])),
        "Wing,Wing_YDUP,Fuse"
    );
    // Exactly 62 bytes fits; 63 does not.
    let a = "a".repeat(31);
    let b = "b".repeat(30);
    assert_eq!(
        binary_header_name(&[a.clone(), b.clone()]),
        format!("{a},{b}")
    );
    let b31 = "b".repeat(31);
    assert_eq!(
        binary_header_name(&[a.clone(), b31.clone()]),
        format!("{a},+1")
    );
    // The tail's count grows with the names left out, and counts digits.
    let ten: Vec<String> = (0..12).map(|i| format!("name{i:02}")).collect();
    // "name00,...,name07" is 8*6+7 = 55 bytes, ",+4" makes 58; one more
    // name would make 62 + ",+3" = 65.
    assert_eq!(
        binary_header_name(&ten),
        "name00,name01,name02,name03,name04,name05,name06,name07,+4"
    );
    // A first name too long for the tail leaves `+K` alone.
    let long = "x".repeat(62);
    assert_eq!(binary_header_name(&[long.clone(), "y".into()]), "+2");
    assert_eq!(binary_header_name(std::slice::from_ref(&long)), long);
    let too_long = "x".repeat(63);
    assert_eq!(binary_header_name(&[too_long]), "+1");
    // Every result fits.
    for n in 0..200 {
        let names: Vec<String> = (0..n).map(|i| "w".repeat(1 + i % 40)).collect();
        let h = binary_header_name(&names);
        assert!(h.len() <= BINARY_NAME_ROOM, "{n}: {h}");
    }
}

fn tri(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Triangle {
    Triangle::new(a, b, c)
}

#[test]
fn a_small_case_exact_bytes() {
    let c = CaseSolids {
        solids: vec![
            NamedSolid {
                name: "Wing (YDUP)".into(),
                kind: SolidKind::SurfaceImage { index: 0 },
                triangles: vec![tri([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0])],
            },
            NamedSolid {
                name: "Fuse".into(),
                kind: SolidKind::Body { index: 0 },
                triangles: vec![tri([0.0, 0.0, 0.0], [0.0, 0.0, 0.5], [0.25, 0.0, 0.0])],
            },
        ],
        skipped: vec![],
    };
    let b = c.binary_stl().unwrap();
    assert_eq!(b.len(), 84 + 2 * 50);
    let text = b"VOLAR binary STL: Wing_YDUP,Fuse";
    assert_eq!(&b[..text.len()], text);
    assert!(b[text.len()..80].iter().all(|&x| x == 0));
    assert_eq!(&b[80..84], &2u32.to_le_bytes());
    let floats = |at: usize| -> Vec<f32> {
        (0..12)
            .map(|i| f32::from_le_bytes(b[at + 4 * i..at + 4 * i + 4].try_into().unwrap()))
            .collect()
    };
    assert_eq!(
        floats(84),
        [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
    );
    assert_eq!(&b[132..134], &[0, 0]);
    assert_eq!(
        floats(134),
        [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.25, 0.0, 0.0]
    );
    let empty = CaseSolids::default().binary_stl().unwrap();
    assert_eq!(empty.len(), 84);
    assert_eq!(read_binary(&empty).unwrap().volar_name(), Some("none"));
}

#[test]
fn collapse_and_range() {
    let base = 1.0;
    let near = 1.0 + 1e-12; // rounds to 1.0 in f32
    let c = CaseSolids {
        solids: vec![NamedSolid {
            name: "w".into(),
            kind: SolidKind::Surface { index: 0 },
            triangles: vec![
                tri([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
                tri([base, 0.0, 0.0], [near, 0.0, 0.0], [0.0, 0.0, 1.0]),
                // Collinear after rounding: the middle corner's 1e-12 over
                // z = 1 goes.
                tri([0.0, 0.0, 1.0], [0.5, 0.0, 1.0 + 1e-12], [1.0, 0.0, 1.0]),
            ],
        }],
        skipped: vec![],
    };
    assert_eq!(c.f32_collapsed(), [(0, 1), (0, 2)]);
    let r = c.f32_rounded();
    assert_eq!(r.solids[0].triangles[1].vertices[1], [1.0, 0.0, 0.0]);
    assert_eq!(r.solids[0].triangles[2].vertices[1], [0.5, 0.0, 1.0]);
    let mut far = c.clone();
    far.solids[0].triangles[0].vertices[2][1] = 1e39;
    assert_eq!(
        far.binary_stl().unwrap_err(),
        StlError::NotFinite {
            solid: "w".into(),
            triangle: 0,
            vertex: 2,
            axis: 1,
        }
    );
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
    let mut files = 0;
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let Ok(file) = load_avl_bytes(&bytes, &dir) else {
            continue;
        };
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let c = case_solids(&file, &dir, latin1, 16).unwrap();
        files += 1;
        let b = c.binary_stl().unwrap();
        let n: usize = c.solids.iter().map(|s| s.triangles.len()).sum();
        assert_eq!(b.len(), 84 + 50 * n, "{name}");
        let read = read_binary(&b).unwrap();
        let header = read.volar_name().unwrap().to_string();
        let stl_names: Vec<String> = c.stl_solids().into_iter().map(|s| s.name).collect();
        assert_eq!(header, binary_header_name(&stl_names), "{name}");
        lines.push(format!("{name}: {header}"));
        assert!(read.attributes.iter().all(|&a| a == 0));
        let rounded = c.f32_rounded();
        let originals = c.solids.iter().flat_map(|s| &s.triangles);
        let want = rounded.solids.iter().flat_map(|s| &s.triangles);
        assert_eq!(read.facets.len(), n);
        for ((f, w), o) in read.facets.iter().zip(want).zip(originals) {
            assert_eq!(f.triangle, *w, "{name}");
            let normal = o.normal().map(|x| f64::from(x as f32));
            assert_eq!(f.normal, normal, "{name}");
        }
        assert_eq!(c.f32_collapsed(), [], "{name}");
        for (s, r) in c.solids.iter().zip(&rounded.solids) {
            let w0 = check(&s.triangles).unwrap();
            let w1 = check(&r.triangles).unwrap_or_else(|e| panic!("{name} {}: {e}", s.name));
            assert_eq!(
                (w1.triangles, w1.vertices, w1.edges),
                (w0.triangles, w0.vertices, w0.edges),
                "{name} {}",
                s.name
            );
            assert!(w1.volume > 0.0);
            // f32 rounding moves the volume by about 1e-7 relative.
            assert!((w1.volume - w0.volume).abs() <= 1e-6 * w0.volume, "{name}");
        }
        // The header is the prefix and the name, cut nowhere.
        let text = format!("{BINARY_HEADER_PREFIX}{header}");
        assert!(text.len() <= 80);
        assert_eq!(&read.header[..text.len()], text.as_bytes());
    }
    assert_eq!(files, 55);
    let text = lines.join("\n") + "\n";
    let path = workspace_root().join("tests/data/case-binary-headers.txt");
    if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(text, want, "tests/data/case-binary-headers.txt");
}
