//! T643: the wing loft at a chosen chordwise resolution.
//!
//! For every sample surface that lofts (sections with thickness):
//! - the triangle count equals the formula in N (4 (R - 1)(N - 1) between
//!   R rings, 2 (N - 1) per tip cap, and the edge strips, less one triangle
//!   per sharp edge of a cap or of a ring pair);
//! - the mesh is closed and outward for N = 8, 16, 64, 200;
//! - the volume converges to the N = 400 value at second order;
//! - the first and last stations are the airfoil's own, bit for bit.

use std::collections::HashMap;
use std::path::PathBuf;

use volar_geom::input::load_avl_bytes;
use volar_geom::loft::{
    EDGE_TOLERANCE, IndexedMesh, WingMeshError, cosine_stations, resample_shape, wing_mesh,
    wing_mesh_with,
};
use volar_geom::section::{SectionShape, section_shape};
use volar_io::avl::Surface;
use volar_testdata::runs_dir;

/// A placed ring: (upper points, lower points).
type PlacedRing = (Vec<[f64; 3]>, Vec<[f64; 3]>);

fn closed(m: &IndexedMesh) -> Result<(), String> {
    let mut edges: HashMap<(usize, usize), usize> = HashMap::new();
    for &[a, b, c] in &m.triangles {
        if a == b || b == c || a == c {
            return Err("degenerate triangle".into());
        }
        for e in [(a, b), (b, c), (c, a)] {
            *edges.entry(e).or_insert(0) += 1;
        }
    }
    for (&(p, q), &n) in &edges {
        if n != 1 || edges.get(&(q, p)) != Some(&1) {
            return Err(format!("edge {p}->{q}"));
        }
    }
    if m.volume() <= 0.0 {
        return Err("volume not positive".into());
    }
    Ok(())
}

/// Every sample surface that lofts at its own resolution, with its folder
/// and a label.
fn lofting_surfaces() -> Vec<(String, Surface, PathBuf)> {
    let dir = runs_dir();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    let mut out = Vec::new();
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let Ok(file) = load_avl_bytes(&bytes, &dir) else {
            continue;
        };
        for (k, s) in file.surfaces.iter().enumerate() {
            if wing_mesh(s, &dir).is_ok() {
                out.push((format!("{name} surface {}", k + 1), s.clone(), dir.clone()));
            }
        }
    }
    out
}

/// For each placed ring: whether its leading and trailing edges are sharp
/// (upper and lower points within EDGE_TOLERANCE of the chord, one vertex
/// in the loft).
fn sharp_flags(m_rings: &[PlacedRing]) -> Vec<(bool, bool)> {
    m_rings
        .iter()
        .map(|(u, l)| {
            let n = u.len();
            let d = |a: [f64; 3], b: [f64; 3]| {
                ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
            };
            let tol = EDGE_TOLERANCE * d(u[n - 1], u[0]);
            (d(l[0], u[0]) <= tol, d(l[n - 1], u[n - 1]) <= tol)
        })
        .collect()
}

fn expected_triangles(sharp: &[(bool, bool)], n: usize) -> usize {
    let r = sharp.len();
    let strip = |a: bool, b: bool| 2 - usize::from(a) - usize::from(b);
    let mut t = 4 * (r - 1) * (n - 1) + 4 * (n - 1);
    for w in sharp.windows(2) {
        t += strip(w[0].0, w[1].0) + strip(w[0].1, w[1].1);
    }
    let (f, l) = (sharp[0], sharp[r - 1]);
    t - usize::from(f.0) - usize::from(f.1) - usize::from(l.0) - usize::from(l.1)
}

/// Each section's resampled outline placed as the loft places it:
/// (upper points, lower points).
fn placed_rings(s: &Surface, dir: &std::path::Path, n: usize) -> Vec<PlacedRing> {
    let intervals = volar_geom::placement::surface_intervals(s);
    s.sections
        .iter()
        .enumerate()
        .map(|(k, sec)| {
            let shape = resample_shape(&section_shape(sec, dir).unwrap(), n);
            let at = match intervals.get(k) {
                Some(i) => i.left,
                None => intervals.last().unwrap().right,
            };
            let r = volar_geom::loft::section_ring(&shape, &at);
            let v = |p: &[volar_geom::Vec3]| p.iter().map(|q| [q.x, q.y, q.z]).collect();
            (v(&r.upper), v(&r.lower))
        })
        .collect()
}

#[test]
fn cosine_stations_are_exact_at_the_ends() {
    for n in 2..300 {
        let x = cosine_stations(n);
        assert_eq!(x.len(), n);
        assert_eq!(x[0].to_bits(), 0f64.to_bits());
        assert_eq!(x[n - 1].to_bits(), 1f64.to_bits());
        for w in x.windows(2) {
            assert!(w[1] > w[0], "n {n}");
        }
        // Symmetric about the mid-chord to rounding.
        for j in 0..n {
            assert!(
                (x[j] + x[n - 1 - j] - 1.0).abs() <= 4.0 * f64::EPSILON,
                "n {n} j {j}"
            );
        }
    }
    let x = cosine_stations(3);
    assert!((x[1] - 0.5).abs() <= f64::EPSILON);
}

#[test]
fn resampling_keeps_the_ends_and_reproduces_lines() {
    // A shape that is linear in x is reproduced exactly up to rounding.
    let m = 7;
    let x: Vec<f64> = (0..m)
        .map(|i| (i as f64 / (m - 1) as f64).powi(2))
        .collect();
    let line = |a: f64, b: f64| x.iter().map(|&t| a + b * t).collect::<Vec<_>>();
    let shape = SectionShape {
        kind: volar_geom::section::SectionKind::Airfoil,
        x: x.clone(),
        slope: line(0.1, -0.2),
        thickness: line(0.12, -0.11),
        x_lower: line(0.0, 1.0),
        z_lower: line(-0.06, 0.055),
        x_upper: line(0.0, 1.0),
        z_upper: line(0.06, -0.055),
    };
    for n in [2, 3, 8, 50] {
        let r = resample_shape(&shape, n);
        let c = cosine_stations(n);
        assert_eq!(r.x.len(), n);
        for (j, &t) in c.iter().enumerate() {
            assert!((r.x[j] - t).abs() <= f64::EPSILON);
            assert!((r.z_upper[j] - (0.06 - 0.055 * t)).abs() <= 4.0 * f64::EPSILON);
            assert!((r.z_lower[j] - (-0.06 + 0.055 * t)).abs() <= 4.0 * f64::EPSILON);
            assert!((r.slope[j] - (0.1 - 0.2 * t)).abs() <= 4.0 * f64::EPSILON);
        }
        assert_eq!(r.z_upper[0], shape.z_upper[0]);
        assert_eq!(r.z_upper[n - 1], shape.z_upper[m - 1]);
        assert_eq!(r.x_lower[n - 1], shape.x_lower[m - 1]);
        assert_eq!(r.kind, shape.kind);
    }
    // Repeated stations (a zero-length segment) give no NaN: every value
    // lies between its neighbours' values.
    let dup = SectionShape {
        x: vec![0.0, 0.5, 0.5, 1.0],
        slope: vec![0.0; 4],
        thickness: vec![0.0, 0.1, 0.2, 0.0],
        x_lower: vec![0.0, 0.5, 0.5, 1.0],
        z_lower: vec![0.0, -0.05, -0.1, 0.0],
        x_upper: vec![0.0, 0.5, 0.5, 1.0],
        z_upper: vec![0.0, 0.05, 0.1, 0.0],
        kind: volar_geom::section::SectionKind::Airfoil,
    };
    for n in 2..60 {
        let r = resample_shape(&dup, n);
        for (j, &t) in r.x.iter().enumerate() {
            let z = r.z_upper[j];
            assert!(z.is_finite() && (0.0..=0.1).contains(&z), "n {n} j {j}");
            // Before the jump the first segment's line, after it the last's.
            let want = if t < 0.5 {
                0.1 * t
            } else {
                0.1 * (2.0 - 2.0 * t)
            };
            assert!((z - want).abs() <= 4.0 * f64::EPSILON, "n {n} t {t} z {z}");
        }
    }
}

#[test]
fn too_few_chord_points() {
    let (_, s, dir) = lofting_surfaces().into_iter().next().unwrap();
    for n in [0, 1] {
        let e = wing_mesh_with(&s, &dir, n).unwrap_err();
        assert_eq!(e, WingMeshError::ChordPoints(n));
        assert_eq!(
            e.to_string(),
            format!("{n} chordwise points: a wing mesh needs at least 2")
        );
    }
}

#[test]
fn every_lofting_sample_surface() {
    let surfaces = lofting_surfaces();
    // The 29 sample surfaces whose sections all have thickness (T604).
    assert_eq!(surfaces.len(), 29);
    for (label, s, dir) in &surfaces {
        for n in [8, 16, 64, 200] {
            let m = wing_mesh_with(s, dir, n).unwrap_or_else(|e| panic!("{label} N {n}: {e}"));
            closed(&m).unwrap_or_else(|e| panic!("{label} N {n}: {e}"));
            let rings = placed_rings(s, dir, n);
            assert_eq!(
                m.triangles.len(),
                expected_triangles(&sharp_flags(&rings), n),
                "{label} N {n}"
            );
            // The mesh's vertices are the rings' points in order (shared
            // sharp-edge lower points left out).
            let first_upper = &rings[0].0;
            for (i, p) in first_upper.iter().enumerate() {
                let v = m.vertices[i];
                assert_eq!([v.x, v.y, v.z], *p, "{label} N {n} vertex {i}");
            }
        }
    }
}

#[test]
fn volume_converges_at_second_order() {
    for (label, s, dir) in lofting_surfaces() {
        let v = |n| wing_mesh_with(&s, &dir, n).unwrap().volume();
        let reference = v(400);
        // Errors against N = 400 (itself off by about (100/400)^2 of the
        // N = 100 error, which the bound allows for).
        let e: Vec<f64> = [25, 50, 100]
            .iter()
            .map(|&n| ((v(n) - reference) / reference).abs())
            .collect();
        // Second order: each doubling of N divides the error by more than
        // 2.5 (first order would divide it by 2, second order by 4; the
        // N = 400 reference and the airfoils' own kinks make it uneven), and
        // e(N) N^2 stays below 2.5 (the samples give 0.3 to 2.0).
        assert!(e[0] / e[1] > 2.5, "{label}: {e:?}");
        assert!(e[1] / e[2] > 2.5, "{label}: {e:?}");
        for (e, n) in e.iter().zip([25.0f64, 50.0, 100.0]) {
            assert!(e * n * n < 2.5, "{label}: {e} at N {n}");
        }
    }
}
