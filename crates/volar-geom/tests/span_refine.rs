//! T667: spanwise ring refinement for wing meshes.
//!
//! - `refine_rings`: the step count is `ceil(L / (K w))`, capped; inserted
//!   points are the exact `p0 + (j/m)(p1 - p0)`; the original rings stay
//!   bit for bit; mismatched or zero-width rings get nothing inserted.
//! - Option errors, in `MeshOptions::check`'s order, with exact messages.
//! - A rectangular untwisted NACA wing keeps its volume to 1e-12 (planar
//!   quads).
//! - Every lofting sample surface: no refinement is bit for bit
//!   `wing_mesh`. With `DEFAULT_MAX_ASPECT`, the refined mesh is
//!   watertight, every new corner lies on an edge of the unrefined mesh
//!   (to 1e-12 of the surface size). Against the exact volume of the ruled
//!   surface (bilinear patches, integrated exactly), planar wings stay
//!   exact to round-off and the 19 twisted ones get closer (error under
//!   1e-5 relative, and smaller again at a quarter of the limit).
//! - Every sample case, as `volar stl` builds it (24-point bodies, merged
//!   pairs), with 1 % sharp trailing edges and the default refinement: every
//!   solid's smallest angle is above 0.5 deg. The report is pinned in
//!   `tests/data/mesh-quality-refined.txt` (regenerate with
//!   `VOLAR_UPDATE_SNAPSHOTS=1`).

use std::path::Path;
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::loft::section_ring;
use volar_geom::loft::{
    DEFAULT_MAX_ASPECT, IndexedMesh, MAX_INSERTED_RINGS, MeshOptions, Ring, WingMeshError,
    refine_rings, wing_mesh, wing_mesh_opts,
};
use volar_geom::placement::surface_intervals;
use volar_geom::quality::mesh_quality;
use volar_geom::section::section_shape;
use volar_geom::solids::{case_solids, stl_name};
use volar_geom::watertight::check;
use volar_io::avl::parse_avl_in;
use volar_testdata::{runs_dir, workspace_root};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A 4-station ring at span `y`: chord 1, thickness 0.1, chordwise
/// segments 1/3 long (upper and lower).
fn ring(y: f64) -> Ring {
    let xs = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0];
    Ring {
        upper: xs.iter().map(|&x| v(x, y, 0.05)).collect(),
        lower: xs.iter().map(|&x| v(x, y, -0.05)).collect(),
    }
}

#[test]
fn ring_counts_and_points() {
    let (a, b) = (ring(0.0), ring(10.0));
    // L = 10, w = 1/3: m = ceil(10 / (K / 3)) = ceil(30 / K).
    for (k, m) in [
        (1.0, 30),
        (2.0, 15),
        (7.0, 5),
        (29.0, 2),
        (30.0, 1),
        (1e9, 1),
    ] {
        let r = refine_rings(&[a.clone(), b.clone()], k);
        assert_eq!(r.len(), m + 1, "{k}");
        assert_eq!(r[0], a);
        assert_eq!(r[m], b);
        for (j, ring) in r.iter().enumerate().take(m).skip(1) {
            let t = j as f64 / m as f64;
            for (i, p) in ring.upper.iter().enumerate() {
                assert_eq!(*p, a.upper[i] + t * (b.upper[i] - a.upper[i]));
            }
            for (i, p) in ring.lower.iter().enumerate() {
                assert_eq!(*p, a.lower[i] + t * (b.lower[i] - a.lower[i]));
            }
        }
    }
    // Three rings: each interval on its own.
    let r = refine_rings(&[ring(0.0), ring(1.0), ring(11.0)], 3.0);
    // ceil(1 / 1) = 1 step, ceil(10 / 1) = 10 steps.
    assert_eq!(r.len(), 1 + 1 + 10);
    // The cap: a very long interval.
    let far = refine_rings(&[ring(0.0), ring(1e9)], 1.0);
    assert_eq!(far.len(), MAX_INSERTED_RINGS + 2);
    // Mismatched rings, and a ring with every point the same: nothing.
    let mut short = ring(5.0);
    short.upper.pop();
    short.lower.pop();
    assert_eq!(
        refine_rings(&[a.clone(), short.clone()], 0.1),
        [a.clone(), short]
    );
    let dot = Ring {
        upper: vec![v(0.0, 0.0, 0.0); 4],
        lower: vec![v(0.0, 0.0, 0.0); 4],
    };
    assert_eq!(refine_rings(&[dot.clone(), dot.clone()], 0.1).len(), 2);
    assert_eq!(refine_rings(&[], 1.0), []);
    assert_eq!(refine_rings(std::slice::from_ref(&a), 1.0), [a]);
}

const RECT: &str = "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n8 1 10 1\n\
    SECTION\n0 0 0 2 0\nNACA\n0012\nSECTION\n0 5 0 2 0\nNACA\n0012\n";

#[test]
fn option_errors_and_planar_volume() {
    let file = parse_avl_in(RECT, Path::new(".")).unwrap();
    let s = &file.surfaces[0];
    let opts = |c, t, k| MeshOptions {
        chord_points: c,
        sharp_te: t,
        max_aspect: k,
        ..MeshOptions::default()
    };
    for k in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let e = wing_mesh_opts(s, Path::new("."), &opts(None, None, Some(k))).unwrap_err();
        assert!(matches!(e, WingMeshError::MaxAspect(x) if x.to_bits() == k.to_bits()));
    }
    assert_eq!(
        WingMeshError::MaxAspect(0.0).to_string(),
        "panel aspect limit 0 must be a positive finite number"
    );
    // Checked in order: points, then fraction, then aspect.
    assert_eq!(
        opts(Some(1), Some(-1.0), Some(0.0)).check().unwrap_err(),
        WingMeshError::ChordPoints(1)
    );
    assert_eq!(
        opts(Some(2), Some(-1.0), Some(0.0)).check().unwrap_err(),
        WingMeshError::SharpTe(-1.0)
    );
    assert_eq!(MeshOptions::default().check(), Ok(()));
    let m0 = wing_mesh(s, Path::new(".")).unwrap();
    assert_eq!(
        wing_mesh_opts(s, Path::new("."), &MeshOptions::default()).unwrap(),
        m0
    );
    for k in [0.5, 2.0, 50.0] {
        let m = wing_mesh_opts(s, Path::new("."), &opts(None, None, Some(k))).unwrap();
        let w = check(&m.stl_triangles()).unwrap();
        assert!((w.volume - m0.volume()).abs() <= 1e-12 * m0.volume(), "{k}");
        assert!(m.triangles.len() >= m0.triangles.len());
    }
}

/// The exact volume inside the ruled surface `loft_rings` triangulates:
/// every quad of neighbouring rings as a bilinear patch, `V = (1/3) sum of
/// integral P . (P_s x P_t) ds dt`, exact with 2 x 2 Gauss points (the
/// integrand is quadratic in s and in t).
fn ruled_volume(surface: &volar_io::avl::Surface, dir: &Path) -> f64 {
    let intervals = surface_intervals(surface);
    let rings: Vec<Ring> = surface
        .sections
        .iter()
        .enumerate()
        .map(|(k, sec)| {
            let shape = section_shape(sec, dir).unwrap();
            let at = intervals
                .get(k)
                .map_or(intervals[intervals.len() - 1].right, |i| i.left);
            section_ring(&shape, &at)
        })
        .collect();
    let g = [0.5 - 0.5 / 3f64.sqrt(), 0.5 + 0.5 / 3f64.sqrt()];
    let patch = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| -> f64 {
        let mut v = 0.0;
        for &s in &g {
            for &t in &g {
                let p =
                    (1.0 - s) * (1.0 - t) * a + s * (1.0 - t) * b + s * t * c + (1.0 - s) * t * d;
                let ps = (1.0 - t) * (b - a) + t * (c - d);
                let pt = (1.0 - s) * (d - a) + s * (c - b);
                v += 0.25 * p.dot(ps.cross(pt));
            }
        }
        v / 3.0
    };
    let n = rings[0].upper.len();
    let mut v = 0.0;
    for w in rings.windows(2) {
        let (r0, r1) = (&w[0], &w[1]);
        for i in 0..n - 1 {
            v += patch(r0.upper[i], r0.upper[i + 1], r1.upper[i + 1], r1.upper[i]);
            v += patch(r0.lower[i], r1.lower[i], r1.lower[i + 1], r0.lower[i + 1]);
        }
        v += patch(
            r1.upper[n - 1],
            r0.upper[n - 1],
            r0.lower[n - 1],
            r1.lower[n - 1],
        );
        v += patch(r0.upper[0], r1.upper[0], r1.lower[0], r0.lower[0]);
    }
    let (f, l) = (&rings[0], &rings[rings.len() - 1]);
    for i in 0..n - 1 {
        v += patch(f.upper[i + 1], f.upper[i], f.lower[i], f.lower[i + 1]);
        v += patch(l.upper[i], l.upper[i + 1], l.lower[i + 1], l.lower[i]);
    }
    v.abs()
}

fn dist_to_segment(p: Vec3, a: Vec3, b: Vec3) -> f64 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.dot(d)).clamp(0.0, 1.0);
    (p - (a + t * d)).length()
}

fn on_some_edge(p: Vec3, m: &IndexedMesh, tol: f64) -> bool {
    m.triangles.iter().any(|t| {
        (0..3).any(|i| {
            let (a, b) = (m.vertices[t[i]], m.vertices[t[(i + 1) % 3]]);
            dist_to_segment(p, a, b) <= tol
        })
    })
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
    let refined = MeshOptions {
        max_aspect: Some(DEFAULT_MAX_ASPECT),
        ..Default::default()
    };
    let case = MeshOptions {
        sharp_te: Some(0.01),
        ..refined
    };
    let (mut surfaces, mut grew, mut twisted, mut worst) = (0, 0, 0, f64::MAX);
    let mut lines = Vec::new();
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let Ok(file) = load_avl_bytes(&bytes, &dir) else {
            continue;
        };
        for s in &file.surfaces {
            let Ok(m0) = wing_mesh(s, &dir) else {
                continue;
            };
            surfaces += 1;
            let m = wing_mesh_opts(s, &dir, &refined).unwrap();
            let w = check(&m.stl_triangles()).unwrap();
            let v0 = m0.volume();
            let vx = ruled_volume(s, &dir);
            let (e0, e1) = ((v0 - vx).abs(), (w.volume - vx).abs());
            // Against the exact ruled volume: planar quads are exact to
            // round-off either way; where twist or dihedral bends them, the
            // refined triangulation is closer, and closer still with a
            // quarter of the aspect limit.
            if e0 <= 1e-12 * vx {
                assert!(e1 <= 1e-13 * vx, "{name} {}: {e0} {e1}", s.name);
            } else {
                twisted += 1;
                assert!(e1 < e0 && e1 < 1e-5 * vx, "{name} {}: {e0} {e1}", s.name);
                let finer = MeshOptions {
                    max_aspect: Some(DEFAULT_MAX_ASPECT / 4.0),
                    ..Default::default()
                };
                let e2 = (wing_mesh_opts(s, &dir, &finer).unwrap().volume() - vx).abs();
                assert!(e2 < e1, "{name} {}: {e1} {e2}", s.name);
            }
            if m.vertices.len() > m0.vertices.len() {
                grew += 1;
            }
            let size = m0
                .vertices
                .iter()
                .map(|p| (*p - m0.vertices[0]).length())
                .fold(0.0, f64::max);
            let old: std::collections::HashSet<[u64; 3]> = m0
                .vertices
                .iter()
                .map(|p| p.to_array().map(f64::to_bits))
                .collect();
            for p in &m.vertices {
                if !old.contains(&p.to_array().map(f64::to_bits)) {
                    assert!(
                        on_some_edge(*p, &m0, 1e-12 * size),
                        "{name} {}: {p}",
                        s.name
                    );
                }
            }
        }
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let c = case_solids(&file, &dir, latin1, 24).unwrap();
        let c = c
            .with_wing_options(&file, &dir, &case)
            .unwrap()
            .with_touching_pairs_merged(&file);
        for s in &c.solids {
            check(&s.triangles).unwrap_or_else(|e| panic!("{name} {}: {e}", s.name));
            let q = mesh_quality(&s.triangles).unwrap();
            assert!(
                q.min_angle.to_degrees() > 0.5,
                "{name} {}: {} deg",
                s.name,
                q.min_angle.to_degrees()
            );
            worst = worst.min(q.min_angle.to_degrees());
            lines.push(format!(
                "{name}: {}: {} triangles, min angle {:.3} deg (triangle {}), max edge ratio {:.1} (triangle {})",
                stl_name(&s.name),
                s.triangles.len(),
                q.min_angle.to_degrees(),
                q.min_angle_triangle,
                q.max_edge_ratio,
                q.max_edge_ratio_triangle
            ));
        }
    }
    assert_eq!(surfaces, 29);
    assert_eq!(grew, 29, "every sample surface has long panels");
    assert_eq!(twisted, 19);
    assert!((worst - 0.540).abs() < 5e-4, "{worst}");
    let text = lines.join("\n") + "\n";
    let path = workspace_root().join("tests/data/mesh-quality-refined.txt");
    if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(text, want, "tests/data/mesh-quality-refined.txt");
}
