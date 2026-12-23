//! T659: mesh quality per solid (smallest corner angle, largest edge
//! ratio, and the triangles that have them).
//!
//! Exact values on a unit cube (45 degree corners, edge ratio sqrt 2) and a
//! regular tetrahedron (60 degrees, ratio 1); a sliver's tiny angle is
//! accurate (atan2, not acos); ties go to the first triangle; random
//! triangles' angles add up to pi and follow their corners. Every sample
//! solid, as `volar stl` builds it, has no angle below 1e-6 rad, and its
//! values equal `tests/data/mesh-quality.txt` (regenerate with
//! `VOLAR_UPDATE_SNAPSHOTS=1`).

use std::f64::consts::{FRAC_PI_3, FRAC_PI_4, PI};

use proptest::prelude::*;
use volar_geom::quality::{corner_angles, edge_ratio, mesh_quality};
use volar_geom::solids::{case_solids, stl_name};
use volar_io::stl::Triangle;
use volar_testdata::{runs_dir, workspace_root};

fn cube() -> Vec<Triangle> {
    let p = |i: u8| {
        [
            f64::from(i & 1),
            f64::from((i >> 1) & 1),
            f64::from((i >> 2) & 1),
        ]
    };
    let quads = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let mut tris = Vec::new();
    for [a, b, c, d] in quads {
        tris.push(Triangle::new(p(a), p(b), p(c)));
        tris.push(Triangle::new(p(a), p(c), p(d)));
    }
    tris
}

#[test]
fn cube_is_exact() {
    let q = mesh_quality(&cube()).unwrap();
    assert_eq!(q.min_angle.to_bits(), FRAC_PI_4.to_bits());
    assert_eq!(q.max_edge_ratio.to_bits(), 2f64.sqrt().to_bits());
    // Every triangle ties: the first one is named.
    assert_eq!((q.min_angle_triangle, q.max_edge_ratio_triangle), (0, 0));
    for t in cube() {
        let mut a = corner_angles(&t);
        a.sort_by(f64::total_cmp);
        assert_eq!(a[0], FRAC_PI_4);
        assert_eq!(a[1], FRAC_PI_4);
        assert_eq!(a[2], PI / 2.0);
    }
}

#[test]
fn regular_tetrahedron() {
    let v = [
        [1.0, 1.0, 1.0],
        [1.0, -1.0, -1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, -1.0, 1.0],
    ];
    let tris = [
        Triangle::new(v[0], v[1], v[2]),
        Triangle::new(v[0], v[3], v[1]),
        Triangle::new(v[0], v[2], v[3]),
        Triangle::new(v[1], v[3], v[2]),
    ];
    let q = mesh_quality(&tris).unwrap();
    assert_eq!(q.max_edge_ratio, 1.0);
    assert!(
        (q.min_angle - FRAC_PI_3).abs() <= 2.0 * f64::EPSILON,
        "{}",
        q.min_angle
    );
    for t in &tris {
        for a in corner_angles(t) {
            assert!((a - FRAC_PI_3).abs() <= 2.0 * f64::EPSILON, "{a}");
        }
    }
}

#[test]
fn a_sliver_and_the_worst_triangles() {
    let good = Triangle::new([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let sliver = Triangle::new([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.5, 1e-9, 0.0]);
    let long = Triangle::new([0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [50.0, 1.0, 0.0]);
    let q = mesh_quality(&[good, long, sliver, good]).unwrap();
    // The sliver's corners at the base are atan(1e-9 / 0.5), to the ulp.
    let want = 1e-9f64.atan2(0.5);
    assert!(
        (q.min_angle - want).abs() <= 2.0 * f64::EPSILON * want,
        "{}",
        q.min_angle
    );
    assert_eq!(q.min_angle_triangle, 2);
    // Edge ratios: sliver 1 / 0.5000..., long 100 / 50.01.
    assert_eq!(q.max_edge_ratio_triangle, 2);
    assert!((edge_ratio(&long) - 100.0 / 2501f64.sqrt()).abs() < 1e-14);
    assert!(mesh_quality(&[]).is_none());
    // A triangle with two equal corners: ratio infinite, angle 0.
    let flat = Triangle::new([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    assert_eq!(edge_ratio(&flat), f64::INFINITY);
    let q = mesh_quality(&[good, flat]).unwrap();
    assert_eq!((q.min_angle, q.min_angle_triangle), (0.0, 1));
}

fn coord() -> impl Strategy<Value = f64> {
    -100.0..100.0f64
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// Angles add up to pi, rotate with the corners, and don't change under
    /// a dyadic scaling; the ratio is at least 1.
    #[test]
    fn random_triangles(p in prop::array::uniform9(coord())) {
        let a = [p[0], p[1], p[2]];
        let b = [p[3], p[4], p[5]];
        let c = [p[6], p[7], p[8]];
        let t = Triangle::new(a, b, c);
        let n = t.normal();
        prop_assume!(n.iter().map(|x| x * x).sum::<f64>().sqrt() > 1e-3);
        let ang = corner_angles(&t);
        let sum: f64 = ang.iter().sum();
        prop_assert!((sum - PI).abs() < 1e-12, "{sum}");
        let rot = corner_angles(&Triangle::new(b, c, a));
        prop_assert_eq!(rot, [ang[1], ang[2], ang[0]]);
        let scaled = corner_angles(&Triangle::new(
            a.map(|x| x * 0.25),
            b.map(|x| x * 0.25),
            c.map(|x| x * 0.25),
        ));
        prop_assert_eq!(scaled, ang);
        let r = edge_ratio(&t);
        prop_assert!(r >= 1.0);
        let q = mesh_quality(&[t]).unwrap();
        prop_assert_eq!(q.min_angle, ang.iter().copied().fold(f64::INFINITY, f64::min));
        prop_assert_eq!(q.max_edge_ratio, r);
    }
}

#[test]
fn every_sample_solid() {
    let dir = runs_dir();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    let mut lines = Vec::new();
    let mut solids = 0;
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let Ok(file) = volar_geom::input::load_avl_bytes(&bytes, &dir) else {
            continue;
        };
        // As `volar stl` builds them: 24 points per body ring, touching
        // pairs merged.
        let c = case_solids(&file, &dir, latin1, 24)
            .unwrap()
            .with_touching_pairs_merged(&file);
        for s in &c.solids {
            let q = mesh_quality(&s.triangles).unwrap();
            assert!(
                q.min_angle > 1e-6,
                "{name} {}: angle {} rad at triangle {}",
                s.name,
                q.min_angle,
                q.min_angle_triangle
            );
            lines.push(format!(
                "{name}: {}: min angle {:.3} deg (triangle {}), max edge ratio {:.1} (triangle {})",
                stl_name(&s.name),
                q.min_angle.to_degrees(),
                q.min_angle_triangle,
                q.max_edge_ratio,
                q.max_edge_ratio_triangle
            ));
            solids += 1;
        }
    }
    assert!(solids >= 40, "{solids}");
    let text = lines.join("\n") + "\n";
    let path = workspace_root().join("tests/data/mesh-quality.txt");
    if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(text, want, "tests/data/mesh-quality.txt");
}
