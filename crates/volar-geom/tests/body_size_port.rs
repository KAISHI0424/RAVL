//! T206: `body_size` against AVL 3.52's MAKEBODY (probe `body_size`: the
//! same six shapes and seven node layouts as `body_nodes`), and against the
//! body rows AVL printed with FB for the BFILE scenarios: every length in
//! `bfile.txt`, and length, surface area and volume in `brange.txt`.
//!
//! On Linux every value must match the probe bit for bit (NaN where AVL has
//! NaN); elsewhere to 1e-12 relative.

use std::collections::BTreeMap;

use volar_geom::Vec3;
use volar_geom::airfoil::{Camber, body_thread_line};
use volar_geom::body::{BodySize, body_nodes, body_size};
use volar_geom::mesh::BodyNode;
use volar_io::avl::{AvlFile, BodyShape, parse_avl_in, read_body_shapes};
use volar_io::coords::read_body_shape;
use volar_testdata::{probe_text, workspace_root};

const FILES: [&str; 6] = [
    "reference/avl-3.52/runs/fuseBD.dat",
    "reference/avl-3.52/runs/fuseSupra.dat",
    "tests/data/avl-quirks/bfile/pod.dat",
    "tests/data/avl-quirks/bfile/pod2.dat",
    "tests/data/avl-quirks/bfile/p3.dat",
    "tests/data/avl-quirks/bfile/foil.dat",
];

const CASES: [(usize, f64, [f64; 3], [f64; 3]); 7] = [
    (10, 1.0, [1.0, 1.0, 1.0], [0.0, 0.0, 0.0]),
    (25, 2.0, [2.0, 0.5, 1.5], [-1.0, 0.7, 0.3]),
    (2, 0.0, [1.0, 1.0, 1.0], [0.0, 0.0, 0.0]),
    (101, -2.0, [0.8, 1.2, 0.9], [2.5, -1.5, -0.25]),
    (150, 1.5, [1.0, 1.0, 1.0], [0.0, 0.0, 0.0]),
    (1, 1.0, [1.0, 1.0, 1.0], [0.0, 0.0, 0.0]),
    (13, 3.0, [1.0, -1.0, 1.0], [0.5, 0.0, 0.0]),
];

fn read(path: &std::path::Path) -> String {
    std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

fn thread(points: &[[f64; 2]]) -> Camber {
    let (x, y): (Vec<f64>, Vec<f64>) = points.iter().map(|p| (p[0], p[1])).unzip();
    body_thread_line(&x, &y).unwrap()
}

#[test]
fn matches_avl_on_every_shape_and_layout() {
    // AVL's KLMAX message (case 5 of each shape) is checked in `body_nodes_port`.
    let text = probe_text("body_size").unwrap();
    let caps = text
        .lines()
        .filter(|l| l.contains("MAKEBODY: Array overflow"))
        .count();
    assert_eq!(caps, 6);
    let kept: String = text
        .lines()
        .filter(|l| !l.contains("MAKEBODY: Array overflow"))
        .map(|l| format!("{l}\n"))
        .collect();
    let rows = volar_testdata::parse_probe(&kept).unwrap();
    assert_eq!(rows.len(), FILES.len() * CASES.len());
    let linux = volar_testdata::GLIBC_MATH;
    let mut nan = 0;
    for (i, r) in rows.iter().enumerate() {
        let (k, c) = (r[0] as usize - 1, r[1] as usize - 1);
        assert_eq!((k, c), (i / CASES.len(), i % CASES.len()));
        let what = format!("{} case {}", FILES[k], c + 1);
        let f = read_body_shape(&read(&workspace_root().join(FILES[k]))).unwrap();
        let (n_body, b_space, scale, translate) = CASES[c];
        let nodes = body_nodes(&thread(&f.points), n_body, b_space, scale, translate).nodes;
        assert_eq!(nodes.len(), r[2] as usize, "{what}");
        let s = body_size(&nodes);
        for (name, g, w) in [
            ("ELBDY", s.length, r[3]),
            ("SRFBDY", s.surface_area, r[4]),
            ("VOLBDY", s.volume, r[5]),
        ] {
            let ok = if w.is_nan() {
                g.is_nan()
            } else if linux {
                g.to_bits() == w.to_bits()
            } else {
                (g - w).abs() <= 1e-12 * w.abs().max(1.0)
            };
            assert!(ok, "{what}: {name} {g:e} vs AVL {w:e}");
            nan += usize::from(w.is_nan());
        }
    }
    // The negative y scale (case 7) gives NaN area and volume for each shape.
    assert_eq!(nan, 6 * 2);
}

/// Bodies of a scenario file as VOLAR builds them, in file order (no images).
fn bodies(dir: &std::path::Path, name: &str) -> Option<(AvlFile, Vec<Option<BodySize>>)> {
    let file = parse_avl_in(&read(&dir.join(format!("{name}.avl"))), dir).ok()?;
    let sizes = file
        .bodies
        .iter()
        .zip(read_body_shapes(&file, dir))
        .map(|(b, shape)| match shape {
            BodyShape::Shape(c) => {
                let n = usize::try_from(b.n_body).unwrap();
                let nodes = body_nodes(&thread(&c.points), n, b.b_space, b.scale, b.translate);
                Some(body_size(&nodes.nodes))
            }
            _ => None,
        })
        .collect();
    Some((file, sizes))
}

/// AVL's FB rows for the `brange` scenarios: length, area and volume to its
/// 6 decimals.
#[test]
fn equals_avl_fb_on_brange() {
    let dir = workspace_root().join("tests/data/avl-quirks/brange");
    let log = read(&workspace_root().join("tests/data/avl-quirks/brange.txt"));
    let mut n = 0;
    for line in log
        .lines()
        .filter(|l| !l.starts_with('#') && l.contains(" body "))
    {
        let f: Vec<&str> = line.split(' ').collect();
        let (_, sizes) = bodies(&dir, f[0]).unwrap();
        assert_eq!(f[2], "1");
        let s = sizes[0].unwrap();
        let got = [s.length, s.surface_area, s.volume].map(|v| format!("{v:.6}"));
        assert_eq!(got, [f[3], f[4], f[5]], "{}", f[0]);
        n += 1;
    }
    assert_eq!(n, 11);
}

/// Every body length AVL printed for the `bfile` scenarios whose bodies VOLAR
/// keeps (images and the stale-point bodies VOLAR drops are left out: the
/// first are T207's, the second are checked in `volar-io`'s `bfile` test).
#[test]
fn equals_avl_fb_lengths_on_bfile() {
    let dir = workspace_root().join("tests/data/avl-quirks/bfile");
    let log = read(&workspace_root().join("tests/data/avl-quirks/bfile.txt"));
    let mut avl: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
    for line in log.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.splitn(5, ' ').collect();
        if f[1] == "body" {
            avl.entry(f[0]).or_default().push((f[3], f[4]));
        }
    }
    let mut checked = 0;
    for (name, rows) in &avl {
        let Some((file, sizes)) = bodies(&dir, name) else {
            continue;
        };
        for (body, size) in file.bodies.iter().zip(sizes) {
            let Some(size) = size else { continue };
            // AVL's row for this body: the first one with its name and
            // length (an image follows with the same values).
            let want = format!("{:.6}", size.length);
            assert!(
                rows.iter().any(|(len, n)| *n == body.name && *len == want),
                "{name}: {} length {want} not in AVL's {rows:?}",
                body.name
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 14);
}

#[test]
fn small_bodies() {
    let zero = BodySize {
        length: 0.0,
        surface_area: 0.0,
        volume: 0.0,
    };
    assert_eq!(body_size(&[]), zero);
    let one = BodyNode {
        point: Vec3::new(3.0, 1.0, 2.0),
        radius: 0.5,
    };
    assert_eq!(body_size(&[one]), zero);
}

/// A cylinder of radius r and length l: volume pi r^2 l and side area
/// 2 pi r l, however it is cut into nodes and in whichever x order.
#[test]
fn cylinder() {
    let pi = std::f64::consts::PI;
    for n in [2usize, 3, 10, 57] {
        let mut nodes: Vec<BodyNode> = (0..n)
            .map(|i| BodyNode {
                point: Vec3::new(4.0 * i as f64 / (n - 1) as f64, 0.0, 0.0),
                radius: 0.5,
            })
            .collect();
        let s = body_size(&nodes);
        assert!((s.length - 4.0).abs() < 1e-15);
        assert!((s.volume - pi * 0.25 * 4.0).abs() < 1e-13, "{}", s.volume);
        assert!((s.surface_area - 2.0 * pi * 0.5 * 4.0).abs() < 1e-13);
        nodes.reverse();
        let r = body_size(&nodes);
        assert!((r.volume - s.volume).abs() < 1e-13 && r.length == s.length);
    }
}
