//! T207: `bdupl` against AVL 3.52's own BDUPL (probe `bdupl`, a fixed-form
//! driver that sets bodies in AVL's common blocks and calls BDUPL): seven
//! bodies of 1 to 12 nodes, mirror planes at y = 0, off it, negative and
//! tiny, and names short, padded, blank, 33 and 39 characters long. The
//! image's nodes, radii, size and name must equal AVL's exactly, and so must
//! the extra node AVL writes after the image (`stray_node`), and the node
//! count it leaves (`NLNODE`).
//!
//! Then the YDUPLICATE scenarios of `bfile.txt`: every image body AVL
//! printed has the name and length VOLAR gives it.

use std::collections::BTreeMap;

use volar_geom::Vec3;
use volar_geom::airfoil::body_thread_line;
use volar_geom::body::{BodySize, bdupl, body_nodes, body_size};
use volar_geom::mesh::BodyNode;
use volar_io::avl::{BodyShape, parse_avl_in, read_body_shapes};
use volar_testdata::{probe_text, workspace_root};

/// The probe's inputs: (NVB, YDUPL, name).
const CASES: [(usize, f64, &str); 7] = [
    (5, 0.0, "Pod"),
    (12, 0.5, "Fuselage"),
    (1, -1.25, "Nacelle left  "),
    (2, 0.0, ""),
    (7, 3.0, "A body name of thirty-nine characters.."),
    (5, 1.0e-3, "A name of thirty-three characters"),
    (9, -0.4, "x"),
];

/// The probe's pseudo-random body nodes (Park-Miller, as in the driver).
fn body(case: usize, nvb: usize, seed: &mut u64) -> (Vec<BodyNode>, BodySize) {
    // Fortran: 4.0*REAL(ISEED)/2147483647.0 - 2.0 and 0.5*REAL(ISEED)/2147483647.0,
    // evaluated left to right.
    let mut next = |scale: f64| {
        *seed = *seed * 48271 % 2_147_483_647;
        scale * *seed as f64 / 2_147_483_647.0
    };
    let nodes = (0..nvb)
        .map(|_| {
            let p = [0, 1, 2].map(|_| next(4.0) - 2.0);
            BodyNode {
                point: Vec3::new(p[0], p[1], p[2]),
                radius: next(0.5),
            }
        })
        .collect();
    let ic = case as f64;
    let size = BodySize {
        length: 4.0 + ic,
        surface_area: 10.0 + ic,
        volume: 1.0 + 0.1 * ic,
    };
    (nodes, size)
}

#[test]
fn matches_avl_bdupl() {
    let text = probe_text("bdupl").unwrap();
    let mut rows = Vec::new();
    let mut names = Vec::new();
    let mut messages = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("NAME") {
            let (_, name) = rest.split_once('[').unwrap();
            names.push(name.strip_suffix(']').unwrap().trim_end().to_string());
        } else if let Some(m) = line.trim().strip_prefix("Building duplicate image-body: ") {
            messages.push(m.trim_end().to_string());
        } else {
            let v: Vec<f64> = line
                .split_whitespace()
                .map(|t| t.parse().unwrap())
                .collect();
            rows.push(v);
        }
    }
    assert_eq!((rows.len(), names.len(), messages.len()), (7, 7, 7));
    let mut seed = 12345u64;
    for (i, r) in rows.iter().enumerate() {
        let (nvb, ydupl, name) = CASES[i];
        let (nodes, size) = body(i + 1, nvb, &mut seed);
        let img = bdupl(name, &nodes, size, ydupl);
        let what = format!("case {}", i + 1);
        // NBODY 2; NLNODE = NVB image nodes + the stray one after the body's.
        assert_eq!(r[0] as usize, i + 1);
        assert_eq!((r[1], r[2]), (2.0, (2 * nvb + 1) as f64), "{what}");
        assert_eq!((r[3], r[4]), ((nvb + 1) as f64, nvb as f64), "{what}");
        assert_eq!(img.nodes.len(), nvb);
        let s = img.size;
        assert_eq!(
            [s.length, s.surface_area, s.volume],
            [r[5], r[6], r[7]],
            "{what}"
        );
        let stray = img.stray_node.unwrap();
        let all: Vec<&BodyNode> = img.nodes.iter().chain([&stray]).collect();
        assert_eq!(r.len(), 8 + 4 * all.len());
        for (j, n) in all.iter().enumerate() {
            let got = [n.point.x, n.point.y, n.point.z, n.radius];
            for (k, g) in got.iter().enumerate() {
                let w = r[8 + 4 * j + k];
                assert_eq!(g.to_bits(), w.to_bits(), "{what}: node {} [{k}]", j + 1);
            }
        }
        assert_eq!(img.name, names[i], "{what}");
        assert_eq!(img.name, messages[i], "{what}");
    }
}

#[test]
fn names() {
    let size = BodySize {
        length: 1.0,
        surface_area: 2.0,
        volume: 3.0,
    };
    let name = |n: &str| bdupl(n, &[], size, 0.0).name;
    assert_eq!(name("Pod"), "Pod (YDUP)");
    assert_eq!(name("Pod   "), "Pod (YDUP)");
    assert_eq!(name(""), " (YDUP)");
    assert_eq!(name(&"a".repeat(33)), format!("{} (YDUP)", "a".repeat(33)));
    assert_eq!(name(&"a".repeat(34)), format!("{} (YDUP", "a".repeat(34)));
    assert_eq!(name(&"a".repeat(39)), "a".repeat(39));
    assert_eq!(name(&"a".repeat(40)), "a".repeat(40));
    // A multi-byte character is not split.
    assert_eq!(
        name(&format!("{}é", "a".repeat(32))),
        format!("{}é (YDUP", "a".repeat(32))
    );
    assert!(bdupl("x", &[], size, 1.0).stray_node.is_none());
}

/// Mirroring twice in the same plane gives the nodes back (to rounding for
/// planes off y = 0, exactly on it).
#[test]
fn mirror_twice() {
    let mut seed = 99u64;
    let (nodes, size) = body(1, 20, &mut seed);
    let back = bdupl("a", &bdupl("a", &nodes, size, 0.0).nodes, size, 0.0);
    assert_eq!(back.nodes, nodes);
    let back = bdupl("a", &bdupl("a", &nodes, size, 0.7).nodes, size, 0.7);
    for (a, b) in back.nodes.iter().zip(&nodes) {
        assert!((a.point.y - b.point.y).abs() < 1e-15 && a.point.x == b.point.x);
    }
}

/// The YDUPLICATE bodies of the BFILE scenarios: AVL printed each image
/// right after its body, with the name and length VOLAR gives it.
#[test]
fn bfile_images_match_avl_fb() {
    let dir = workspace_root().join("tests/data/avl-quirks/bfile");
    let log = std::fs::read_to_string(workspace_root().join("tests/data/avl-quirks/bfile.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut avl: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for line in log.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.splitn(5, ' ').collect();
        if f[1] == "body" {
            avl.entry(f[0].to_string())
                .or_default()
                .push((f[3].to_string(), f[4].to_string()));
        }
    }
    let mut images = 0;
    for (name, rows) in &avl {
        let src = std::fs::read_to_string(dir.join(format!("{name}.avl")))
            .unwrap()
            .replace("\r\n", "\n");
        let Ok(file) = parse_avl_in(&src, &dir) else {
            continue;
        };
        for (b, shape) in file.bodies.iter().zip(read_body_shapes(&file, &dir)) {
            let (Some(y), BodyShape::Shape(c)) = (b.y_duplicate, shape) else {
                continue;
            };
            let (x, yy): (Vec<f64>, Vec<f64>) = c.points.iter().map(|p| (p[0], p[1])).unzip();
            let t = body_thread_line(&x, &yy).unwrap();
            let n = usize::try_from(b.n_body).unwrap();
            let nodes = body_nodes(&t, n, b.b_space, b.scale, b.translate).nodes;
            let img = bdupl(&b.name, &nodes, body_size(&nodes), y);
            let want = (format!("{:.6}", img.size.length), img.name.clone());
            let at = rows.iter().position(|r| r.1 == b.name).unwrap();
            assert_eq!(rows[at + 1], want, "{name}");
            images += 1;
        }
    }
    assert_eq!(images, 2);
}
