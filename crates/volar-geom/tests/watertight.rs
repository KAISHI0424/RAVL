//! Watertight-mesh checker (task T129): closed meshes pass with the right
//! counts and volume; each defect fails with its exact reason.

use proptest::prelude::*;
use std::f64::consts::PI;
use volar_geom::watertight::{WatertightError, check};
use volar_io::stl::Triangle;

/// Unit cube [0,1]^3, 12 outward triangles.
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

/// UV sphere of radius `r`: `nlat` bands, `nlon` segments, single pole
/// points. Each vertex is computed once, so shared corners are bit-equal.
fn sphere(r: f64, nlat: usize, nlon: usize) -> Vec<Triangle> {
    let south = [0.0, 0.0, -r];
    let north = [0.0, 0.0, r];
    let ring: Vec<Vec<[f64; 3]>> = (1..nlat)
        .map(|i| {
            let th = PI * i as f64 / nlat as f64 - PI / 2.0;
            (0..nlon)
                .map(|j| {
                    let ph = 2.0 * PI * j as f64 / nlon as f64;
                    [
                        r * th.cos() * ph.cos(),
                        r * th.cos() * ph.sin(),
                        r * th.sin(),
                    ]
                })
                .collect()
        })
        .collect();
    let mut t = Vec::new();
    for j in 0..nlon {
        let k = (j + 1) % nlon;
        t.push(Triangle::new(south, ring[0][k], ring[0][j]));
        for i in 0..nlat - 2 {
            let (a, b) = (ring[i][j], ring[i][k]);
            let (c, d) = (ring[i + 1][j], ring[i + 1][k]);
            t.push(Triangle::new(a, b, d));
            t.push(Triangle::new(a, d, c));
        }
        let top = &ring[nlat - 2];
        t.push(Triangle::new(north, top[j], top[k]));
    }
    t
}

/// Torus (major radius 2, minor 0.5), outward.
fn torus(n: usize, m: usize) -> Vec<Triangle> {
    let p = |i: usize, j: usize| {
        let u = 2.0 * PI * (i % n) as f64 / n as f64;
        let v = 2.0 * PI * (j % m) as f64 / m as f64;
        let rr = 2.0 + 0.5 * v.cos();
        [rr * u.cos(), rr * u.sin(), 0.5 * v.sin()]
    };
    let mut t = Vec::new();
    for i in 0..n {
        for j in 0..m {
            let (a, b, c, d) = (p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1));
            t.push(Triangle::new(a, b, c));
            t.push(Triangle::new(a, c, d));
        }
    }
    t
}

fn flip(t: &Triangle) -> Triangle {
    let [a, b, c] = t.vertices;
    Triangle::new(a, c, b)
}

#[test]
fn closed_cube_passes() {
    let w = check(&cube()).unwrap();
    assert_eq!((w.triangles, w.vertices, w.edges), (12, 8, 18));
    assert_eq!(w.euler(), 2);
    assert_eq!(w.volume, 1.0);
    assert_eq!(w.area, 6.0);
}

#[test]
fn sphere_passes_and_volume_converges() {
    let mut last_err = f64::INFINITY;
    for n in [4, 8, 16, 32, 64] {
        let w = check(&sphere(1.5, n, 2 * n)).unwrap();
        assert_eq!(w.triangles, 2 * n * 2 * (n - 1));
        assert_eq!(w.vertices, 2 + (n - 1) * 2 * n);
        assert_eq!(w.euler(), 2);
        let exact = 4.0 / 3.0 * PI * 1.5f64.powi(3);
        assert!(w.volume < exact, "inscribed polyhedron is smaller");
        let err = (exact - w.volume) / exact;
        assert!(err < last_err / 3.0, "n {n}: {err} vs {last_err}");
        last_err = err;
        let area_err = (4.0 * PI * 2.25 - w.area) / (4.0 * PI * 2.25);
        assert!(area_err > 0.0 && area_err < 2.0 * err + 1e-3, "n {n}");
    }
    assert!(last_err < 2e-3);
}

#[test]
fn torus_passes_with_euler_zero() {
    let w = check(&torus(24, 12)).unwrap();
    assert_eq!(w.euler(), 0);
    assert_eq!(w.edges, 3 * 24 * 12);
    // Volume 2 pi^2 R r^2 = 4.93, polyhedron a bit smaller.
    let exact = 2.0 * PI * PI * 2.0 * 0.25;
    assert!(w.volume < exact && w.volume > 0.93 * exact, "{}", w.volume);
}

#[test]
fn two_separate_cubes_pass_with_euler_four() {
    let mut t = cube();
    t.extend(cube().iter().map(|t| Triangle {
        vertices: t.vertices.map(|p| [p[0] + 3.0, p[1], p[2]]),
    }));
    let w = check(&t).unwrap();
    assert_eq!(w.euler(), 4);
    assert_eq!(w.volume, 2.0);
}

#[test]
fn empty_mesh_fails() {
    assert_eq!(check(&[]), Err(WatertightError::Empty));
    assert_eq!(WatertightError::Empty.to_string(), "mesh has no triangles");
}

#[test]
fn missing_face_is_an_open_edge() {
    let mut t = cube();
    t.drain(4..6); // the y = 0 face
    let e = check(&t).unwrap_err();
    // Triangle 0 (0,0,0)-(0,1,0)-(1,1,0): edge c->a (1,1,0)->(0,0,0) is the
    // bottom diagonal and is closed; its first open edge is in triangle 1.
    assert_eq!(
        e,
        WatertightError::OpenEdge {
            triangle: 1,
            from: [1.0, 0.0, 0.0],
            to: [0.0, 0.0, 0.0]
        }
    );
    assert_eq!(
        e.to_string(),
        "open edge (1e0 0e0 0e0) -> (0e0 0e0 0e0) of triangle 1: no triangle runs it the other way"
    );
}

#[test]
fn flipped_face_runs_edges_the_same_way() {
    let mut t = cube();
    t[4] = flip(&t[4]);
    t[5] = flip(&t[5]);
    let e = check(&t).unwrap_err();
    // Flipped y = 0 face, triangle 4 is now (0,0,0)-(1,0,1)-(1,0,0); its
    // edge (1,0,0)->(0,0,0) is also run by bottom triangle 1.
    assert_eq!(
        e,
        WatertightError::SameDirection {
            first: 1,
            second: 4,
            from: [1.0, 0.0, 0.0],
            to: [0.0, 0.0, 0.0]
        }
    );
    assert_eq!(
        e.to_string(),
        "triangles 1 and 4 both run edge (1e0 0e0 0e0) -> (0e0 0e0 0e0): a flipped face or an edge of more than two triangles"
    );
}

#[test]
fn duplicated_triangle_is_named() {
    for flipped in [false, true] {
        let mut t = cube();
        let extra = if flipped { flip(&t[5]) } else { t[5] };
        t.insert(9, extra);
        let e = check(&t).unwrap_err();
        assert_eq!(
            e,
            WatertightError::Duplicate {
                first: 5,
                second: 9
            }
        );
        assert_eq!(e.to_string(), "triangle 9 repeats triangle 5");
    }
}

#[test]
fn zero_area_triangle_is_named() {
    let mut t = cube();
    t.push(Triangle::new([0.0; 3], [0.5, 0.5, 0.5], [1.0, 1.0, 1.0]));
    let e = check(&t).unwrap_err();
    assert_eq!(e, WatertightError::ZeroArea { triangle: 12 });
    assert_eq!(e.to_string(), "triangle 12 has zero area");
    let p = [0.25, 0.5, 0.75];
    assert_eq!(
        check(&[Triangle::new(p, p, p)]),
        Err(WatertightError::ZeroArea { triangle: 0 })
    );
}

#[test]
fn inside_out_cube_fails_on_volume() {
    let t: Vec<_> = cube().iter().map(flip).collect();
    let e = check(&t).unwrap_err();
    assert_eq!(e, WatertightError::Inward { volume: -1.0 });
    assert_eq!(
        e.to_string(),
        "enclosed volume -1e0 is not positive: the normals point inward"
    );
}

#[test]
fn four_triangles_on_one_edge_fail() {
    // Two closed cubes touching along the edge (0,0,0)-(1,0,0): four
    // triangles meet there, two running it each way.
    let mut t = cube();
    t.extend(cube().iter().map(|t| Triangle {
        vertices: t.vertices.map(|p| [p[0], p[1] - 1.0, p[2] - 1.0]),
    }));
    assert!(matches!(
        check(&t),
        Err(WatertightError::SameDirection { .. })
    ));
}

#[test]
fn near_but_not_equal_corner_is_open() {
    let mut t = cube();
    let [a, b, c] = t[0].vertices;
    t[0] = Triangle::new(a, [b[0], b[1] + 1e-15, b[2]], c);
    assert!(matches!(
        check(&t),
        Err(WatertightError::OpenEdge { triangle: 0, .. })
    ));
}

#[test]
fn negative_zero_matches_zero() {
    let mut t = cube();
    t[0].vertices[0] = [-0.0, -0.0, -0.0];
    assert_eq!(check(&t).unwrap().vertices, 8);
}

#[test]
fn every_single_removed_triangle_of_a_sphere_is_found() {
    let s = sphere(1.0, 6, 9);
    for k in 0..s.len() {
        let mut t = s.clone();
        t.remove(k);
        assert!(
            matches!(check(&t), Err(WatertightError::OpenEdge { .. })),
            "removed {k}"
        );
    }
}

fn rotate(p: [f64; 3], (a, b, c): (f64, f64, f64), d: [f64; 3]) -> [f64; 3] {
    let (sa, ca) = a.sin_cos();
    let (sb, cb) = b.sin_cos();
    let (sc, cc) = c.sin_cos();
    let p = [p[0], ca * p[1] - sa * p[2], sa * p[1] + ca * p[2]];
    let p = [cb * p[0] + sb * p[2], p[1], -sb * p[0] + cb * p[2]];
    let p = [cc * p[0] - sc * p[1], sc * p[0] + cc * p[1], p[2]];
    [p[0] + d[0], p[1] + d[1], p[2] + d[2]]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    /// A rotated, moved and scaled cube stays watertight with volume s^3.
    #[test]
    fn moved_cube_passes(
        angles in (-PI..PI, -PI..PI, -PI..PI),
        d in [-100.0f64..100.0, -100.0f64..100.0, -100.0f64..100.0],
        s in 0.01f64..100.0,
    ) {
        let t: Vec<_> = cube()
            .iter()
            .map(|t| Triangle { vertices: t.vertices.map(|p| rotate(p.map(|x| x * s), angles, d)) })
            .collect();
        let w = check(&t).unwrap();
        prop_assert_eq!(w.euler(), 2);
        let tol = 1e-12 * (s + d.iter().map(|x| x.abs()).sum::<f64>()).powi(3);
        prop_assert!((w.volume - s.powi(3)).abs() < tol, "{} vs {}", w.volume, s.powi(3));
        prop_assert!((w.area - 6.0 * s * s).abs() < 1e-12 * 6.0 * s * s);
        let inside_out: Vec<_> = t.iter().map(flip).collect();
        let inward = matches!(check(&inside_out), Err(WatertightError::Inward { .. }));
        prop_assert!(inward);
    }

    /// Triangle order does not change whether a mesh passes or its numbers.
    #[test]
    fn order_does_not_matter(seed in any::<u64>()) {
        let mut t = sphere(1.0, 5, 7);
        let base = check(&t).unwrap();
        let mut x = seed | 1;
        for i in (1..t.len()).rev() {
            x ^= x << 13; x ^= x >> 7; x ^= x << 17;
            t.swap(i, (x % (i as u64 + 1)) as usize);
        }
        let w = check(&t).unwrap();
        prop_assert_eq!((w.triangles, w.vertices, w.edges), (base.triangles, base.vertices, base.edges));
        prop_assert!((w.volume - base.volume).abs() < 1e-14);
    }
}
