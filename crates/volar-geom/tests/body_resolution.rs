//! T662: bodies meshed at a chosen number of stations
//! (`case_solids_with`, `body_nodes_at`).
//!
//! - `None` gives `case_solids` bit for bit on every sample.
//! - `body_nodes_at` at AVL's own fractions (SPACER, ends pinned) gives
//!   AVL's nodes bit for bit on every sample body.
//! - Resampled bodies are watertight, their mesh volume is the ring
//!   polygon factor times the cone sum of their nodes (to 1e-12), and the
//!   volume converges at second order to the 400-station value.
//! - Fewer than 2 stations skip the body with the mesher's reason.

use volar_geom::body::{body_nodes_at, body_size};
use volar_geom::body_mesh::polygon_factor;
use volar_geom::input::{body_layout, load_avl_bytes};
use volar_geom::loft::cosine_stations;
use volar_geom::solids::{CaseSolids, SolidKind, case_solids, case_solids_with, solid_info};
use volar_geom::spacing::spacer;
use volar_geom::watertight::check;
use volar_io::avl::{AvlFile, BodyShape, read_body_shapes};
use volar_testdata::runs_dir;

/// Every sample that loads and has a body with a shape.
fn samples_with_bodies() -> Vec<(String, AvlFile, bool)> {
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
        let latin1 = volar_io::text::decode(&bytes).latin1;
        if read_body_shapes(&file, &dir)
            .iter()
            .any(|s| matches!(s, BodyShape::Shape(_)))
        {
            out.push((name, file, latin1));
        }
    }
    out
}

fn bodies(c: &CaseSolids) -> Vec<&volar_geom::solids::NamedSolid> {
    c.solids
        .iter()
        .filter(|s| matches!(s.kind, SolidKind::Body { .. }))
        .collect()
}

#[test]
fn none_is_case_solids_on_every_sample() {
    let dir = runs_dir();
    let mut n = 0;
    for e in std::fs::read_dir(&dir).unwrap() {
        let name = e.unwrap().file_name().into_string().unwrap();
        if !name.ends_with(".avl") {
            continue;
        }
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let Ok(file) = load_avl_bytes(&bytes, &dir) else {
            continue;
        };
        let latin1 = volar_io::text::decode(&bytes).latin1;
        assert_eq!(
            case_solids_with(&file, &dir, latin1, 16, None).unwrap(),
            case_solids(&file, &dir, latin1, 16).unwrap(),
            "{name}"
        );
        n += 1;
    }
    assert_eq!(n, 55);
}

#[test]
fn avl_fractions_give_avl_nodes() {
    let dir = runs_dir();
    let mut checked = 0;
    for (name, file, _) in samples_with_bodies() {
        let shapes = read_body_shapes(&file, &dir);
        let layout = body_layout(&file, &shapes).unwrap();
        let mut at = 0;
        for (i, b) in file.bodies.iter().enumerate() {
            let laid = &layout.bodies[at];
            at += 1 + usize::from(b.y_duplicate.is_some());
            let BodyShape::Shape(c) = &shapes[i] else {
                continue;
            };
            let (x, y): (Vec<f64>, Vec<f64>) = c.points.iter().map(|p| (p[0], p[1])).unzip();
            let thread = volar_geom::airfoil::body_thread_line(&x, &y).unwrap();
            let n = usize::try_from(b.n_body).unwrap();
            let mut f = spacer(n, b.b_space);
            f[0] = 0.0;
            f[n - 1] = 1.0;
            let nodes = body_nodes_at(&thread, &f, b.scale, b.translate);
            assert_eq!(
                nodes,
                layout.nodes[laid.first_node..laid.first_node + laid.n_nodes],
                "{name} body {i}"
            );
            checked += 1;
        }
    }
    assert!(checked >= 8, "{checked}");
}

#[test]
fn resampled_bodies() {
    let dir = runs_dir();
    let mut checked = 0;
    for (name, file, latin1) in samples_with_bodies() {
        let shapes = read_body_shapes(&file, &dir);
        let volume = |n: usize| -> Vec<f64> {
            let c = case_solids_with(&file, &dir, latin1, 24, Some(n)).unwrap();
            bodies(&c)
                .iter()
                .map(|s| solid_info(&s.triangles).volume)
                .collect()
        };
        for n in [8, 64, 200] {
            let c = case_solids_with(&file, &dir, latin1, 24, Some(n)).unwrap();
            for s in &c.solids {
                let w =
                    check(&s.triangles).unwrap_or_else(|e| panic!("{name} {} N={n}: {e}", s.name));
                assert_eq!(w.euler(), 2, "{name} {}", s.name);
            }
            // Mesh volume = polygon factor x the cone sum of the nodes.
            let mut k = 0;
            for (i, b) in file.bodies.iter().enumerate() {
                let BodyShape::Shape(sh) = &shapes[i] else {
                    k += 1;
                    continue;
                };
                let (x, y): (Vec<f64>, Vec<f64>) = sh.points.iter().map(|p| (p[0], p[1])).unzip();
                let thread = volar_geom::airfoil::body_thread_line(&x, &y).unwrap();
                let nodes = body_nodes_at(&thread, &cosine_stations(n), b.scale, b.translate);
                let want = polygon_factor(24) * body_size(&nodes).volume;
                let got = solid_info(&bodies(&c)[k].triangles).volume;
                assert!(
                    (got - want).abs() <= 1e-12 * want,
                    "{name} body {i} N={n}: {got} vs {want}"
                );
                k += 1;
            }
        }
        let reference = volume(400);
        let errors: Vec<Vec<f64>> = [25, 50, 100, 200]
            .iter()
            .map(|&n| {
                volume(n)
                    .iter()
                    .zip(&reference)
                    .map(|(v, r)| ((v - r) / r).abs())
                    .collect()
            })
            .collect();
        for (j, _) in reference.iter().enumerate() {
            for w in errors.windows(2) {
                let ratio = w[0][j] / w[1][j];
                assert!(
                    ratio > 3.0 || w[0][j] < 1e-12,
                    "{name} body {j}: {:?}",
                    errors.iter().map(|e| e[j]).collect::<Vec<_>>()
                );
            }
        }
        checked += 1;
    }
    assert!(checked >= 5, "{checked}");
}

#[test]
fn too_few_stations_skip_the_body() {
    let dir = runs_dir();
    let (name, file, latin1) = samples_with_bodies().remove(0);
    for n in [0, 1] {
        let c = case_solids_with(&file, &dir, latin1, 24, Some(n)).unwrap();
        assert!(bodies(&c).is_empty(), "{name}");
        let reasons: Vec<&str> = c
            .skipped
            .iter()
            .filter(|s| matches!(s.kind, SolidKind::Body { .. }))
            .map(|s| s.reason.as_str())
            .collect();
        assert!(!reasons.is_empty());
        for r in reasons {
            assert_eq!(r, format!("a body needs at least 2 nodes, not {n}"));
        }
    }
}
