//! T646: `solid_info`, the per-solid summary behind `volar stl --info`.
//!
//! - A unit cube and a scaled box: exact counts, area, volume and bounds.
//! - A cylinder of revolution meshed by `body_mesh`: area and volume equal
//!   the polygon formulas to 1e-14.
//! - A prolate ellipsoid body converges to the analytic area and volume
//!   at second order (error ratio 3.5 to 4.5 per halving).
//! - Every solid of every sample: equal to the watertight checker's area
//!   and volume to 1e-12, bounds equal to the corners' extremes exactly.

use std::f64::consts::PI;

use volar_geom::Vec3;
use volar_geom::body_mesh::body_mesh;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::BodyNode;
use volar_geom::solids::{case_solids, solid_info};
use volar_geom::watertight::check;
use volar_io::stl::Triangle;
use volar_testdata::runs_dir;

/// An axis-aligned box from `lo` to `hi`, 12 outward triangles.
fn cuboid(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let p = |i: usize| {
        [
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        ]
    };
    // Faces as corner indices, counter-clockwise seen from outside.
    let quads = [
        [0, 2, 3, 1], // z = lo
        [4, 5, 7, 6], // z = hi
        [0, 1, 5, 4], // y = lo
        [2, 6, 7, 3], // y = hi
        [0, 4, 6, 2], // x = lo
        [1, 3, 7, 5], // x = hi
    ];
    quads
        .iter()
        .flat_map(|q| {
            [
                Triangle::new(p(q[0]), p(q[1]), p(q[2])),
                Triangle::new(p(q[0]), p(q[2]), p(q[3])),
            ]
        })
        .collect()
}

#[test]
fn boxes() {
    let i = solid_info(&cuboid([0.0; 3], [1.0; 3]));
    assert_eq!(i.triangles, 12);
    assert_eq!((i.area, i.volume), (6.0, 1.0));
    assert_eq!(i.bounds, Some([[0.0; 3], [1.0; 3]]));
    let i = solid_info(&cuboid([-1.0, 2.0, -0.5], [3.0, 2.5, 0.25]));
    // 4 x 0.5 x 0.75: area 2 (4*0.5 + 4*0.75 + 0.5*0.75) = 10.75.
    assert_eq!((i.area, i.volume), (10.75, 1.5));
    assert_eq!(i.bounds, Some([[-1.0, 2.0, -0.5], [3.0, 2.5, 0.25]]));
    // Inside out: the volume turns negative.
    let flipped: Vec<Triangle> = cuboid([0.0; 3], [1.0; 3])
        .iter()
        .map(|t| Triangle::new(t.vertices[0], t.vertices[2], t.vertices[1]))
        .collect();
    assert_eq!(solid_info(&flipped).volume, -1.0);
    let empty = solid_info(&[]);
    assert_eq!(
        (empty.triangles, empty.area, empty.volume, empty.bounds),
        (0, 0.0, 0.0, None)
    );
}

fn node(x: f64, r: f64) -> BodyNode {
    BodyNode {
        point: Vec3::new(x, 0.0, 0.0),
        radius: r,
    }
}

#[test]
fn cylinder_matches_the_polygon_formulas() {
    let (len, r) = (3.0, 0.5);
    for n in [3, 8, 16, 101] {
        let t = body_mesh(&[node(0.0, r), node(len, r)], n).unwrap();
        let i = solid_info(&t);
        let nf = n as f64;
        // A regular n-gon prism: side area n * 2 r sin(pi/n) * len, two
        // n-gon ends of area n r^2 sin(2 pi/n) / 2 each.
        let ngon = 0.5 * nf * r * r * (2.0 * PI / nf).sin();
        let side = nf * 2.0 * r * (PI / nf).sin() * len;
        assert!((i.volume - ngon * len).abs() <= 1e-14 * ngon * len, "{n}");
        assert!(
            (i.area - (side + 2.0 * ngon)).abs() <= 1e-14 * i.area,
            "{n}"
        );
        let [lo, hi] = i.bounds.unwrap();
        assert_eq!((lo[0], hi[0]), (0.0, len));
        assert!(hi[1] <= r && hi[2] <= r && lo[1] >= -r && lo[2] >= -r);
    }
}

/// Prolate ellipsoid x^2/a^2 + (y^2 + z^2)/b^2 = 1 from n nodes (cosine
/// spacing, radius 0 at both ends) and 2n points around.
fn ellipsoid(a: f64, b: f64, n: usize) -> Vec<Triangle> {
    let nodes: Vec<BodyNode> = (0..n)
        .map(|k| {
            let th = PI * k as f64 / (n - 1) as f64;
            let x = -a * th.cos();
            let r = if k == 0 || k == n - 1 {
                0.0
            } else {
                b * th.sin()
            };
            node(x, r)
        })
        .collect();
    body_mesh(&nodes, 2 * n).unwrap()
}

#[test]
fn ellipsoid_converges_at_second_order() {
    let (a, b) = (2.0f64, 0.5f64);
    let e = (1.0 - b * b / (a * a)).sqrt();
    let volume = 4.0 / 3.0 * PI * a * b * b;
    let area = 2.0 * PI * b * b * (1.0 + a / (b * e) * e.asin());
    let errs: Vec<(f64, f64)> = [16, 32, 64, 128]
        .iter()
        .map(|&n| {
            let i = solid_info(&ellipsoid(a, b, n));
            check(&ellipsoid(a, b, n)).unwrap();
            ((i.volume - volume).abs(), (i.area - area).abs())
        })
        .collect();
    for w in errs.windows(2) {
        let (rv, ra) = (w[0].0 / w[1].0, w[0].1 / w[1].1);
        assert!((3.5..=4.5).contains(&rv), "volume ratio {rv}: {errs:?}");
        assert!((3.5..=4.5).contains(&ra), "area ratio {ra}: {errs:?}");
    }
    assert!(
        errs[3].0 < 1e-3 * volume && errs[3].1 < 1e-3 * area,
        "{errs:?}"
    );
}

#[test]
fn every_sample_solid_agrees_with_the_checker() {
    let dir = runs_dir();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    let mut solids = 0;
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let Ok(file) = load_avl_bytes(&bytes, &dir) else {
            continue;
        };
        let latin1 = volar_io::text::decode(&bytes).latin1;
        for s in case_solids(&file, &dir, latin1, 16).unwrap().solids {
            let i = s.info();
            let w = check(&s.triangles).unwrap();
            assert_eq!(i.triangles, w.triangles, "{name} {}", s.name);
            assert!(
                (i.volume - w.volume).abs() <= 1e-12 * w.volume,
                "{name} {}",
                s.name
            );
            assert!(
                (i.area - w.area).abs() <= 1e-12 * w.area,
                "{name} {}",
                s.name
            );
            let corners = s.triangles.iter().flat_map(|t| t.vertices);
            let mut lo = [f64::INFINITY; 3];
            let mut hi = [f64::NEG_INFINITY; 3];
            for p in corners {
                for ((l, h), v) in lo.iter_mut().zip(hi.iter_mut()).zip(p) {
                    *l = l.min(v);
                    *h = h.max(v);
                }
            }
            assert_eq!(i.bounds, Some([lo, hi]), "{name} {}", s.name);
            solids += 1;
        }
    }
    assert_eq!(solids, 65);
}
