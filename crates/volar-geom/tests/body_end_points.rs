//! T653: an end radius within `END_POINT_TOLERANCE` (1e-12) of the body's
//! length is meshed as a point, so no ring of rounding noise reaches the
//! STL (`sub.avl`'s hull tail has a radius of about 1e-16).
//!
//! - At or under the tolerance the mesh is bit for bit the mesh with the
//!   end radius 0; just over it the end keeps its ring and flat cap.
//! - Interior radii are not touched; two tiny ends make the body flat.
//! - `sub.avl`'s hull ends in a point, and stays watertight in `f32`.

use volar_geom::Vec3;
use volar_geom::body_mesh::{BodyMeshError, END_POINT_TOLERANCE, body_mesh};
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::BodyNode;
use volar_geom::solids::{SolidKind, case_solids};
use volar_geom::watertight::check;
use volar_io::stl::Triangle;
use volar_testdata::runs_dir;

fn node(x: f64, r: f64) -> BodyNode {
    BodyNode {
        point: Vec3::new(x, 0.25, -0.5),
        radius: r,
    }
}

/// A body from x = 1.5 to 9.5 (length 8).
fn body(nose: f64, tail: f64) -> Vec<BodyNode> {
    vec![
        node(1.5, nose),
        node(4.0, 1.0),
        node(7.0, 0.75),
        node(9.5, tail),
    ]
}

#[test]
fn tolerance_value() {
    assert_eq!(END_POINT_TOLERANCE, 1e-12);
}

#[test]
fn tiny_ends_are_points() {
    let len = 8.0;
    let limit = END_POINT_TOLERANCE * len;
    for n in [3, 8, 16, 33] {
        let pointed = body_mesh(&body(0.0, 0.0), n).unwrap();
        let blunt = body_mesh(&body(0.5, 0.25), n).unwrap();
        for r in [limit, limit / 2.0, 1e-16, f64::MIN_POSITIVE, 5e-324] {
            // Tail, nose and both.
            let t = body_mesh(&body(0.5, r), n).unwrap();
            assert_eq!(t, body_mesh(&body(0.5, 0.0), n).unwrap(), "tail {r}");
            // The last side quads become a fan (n fewer) and the cap goes (n).
            assert_eq!(t.len(), blunt.len() - 2 * n, "tail {r}");
            let t = body_mesh(&body(r, 0.25), n).unwrap();
            assert_eq!(t, body_mesh(&body(0.0, 0.25), n).unwrap(), "nose {r}");
            assert_eq!(body_mesh(&body(r, r), n).unwrap(), pointed, "both {r}");
        }
        // Just over the limit: a ring and a cap.
        let over = f64::from_bits(limit.to_bits() + 1);
        let t = body_mesh(&body(0.5, over), n).unwrap();
        assert_eq!(t.len(), blunt.len(), "n {n}");
        let w = check(&t).unwrap();
        assert_eq!(w.euler(), 2);
        assert_eq!(w.vertices, 4 * n + 2);
        let w = check(&body_mesh(&body(0.5, limit), n).unwrap()).unwrap();
        assert_eq!((w.euler(), w.vertices), (2, 3 * n + 2));
    }
}

#[test]
fn the_tolerance_follows_the_length() {
    // The same tiny radius is a point on a long body and a ring on a short one.
    let r = 1e-11;
    let long = [node(0.0, 1.0), node(100.0, r)];
    let short = [node(0.0, 1.0), node(1.0, r)];
    // Cone plus nose cap; side quads plus two caps.
    assert_eq!(body_mesh(&long, 8).unwrap().len(), 2 * 8);
    assert_eq!(body_mesh(&short, 8).unwrap().len(), 4 * 8);
}

#[test]
fn interior_radii_and_flat_bodies() {
    // A tiny interior radius is meshed as it is.
    let nodes = [node(0.0, 1.0), node(1.0, 1e-16), node(2.0, 1.0)];
    let t = body_mesh(&nodes, 8).unwrap();
    assert_eq!(t.len(), 2 * 8 * 2 + 2 * 8);
    assert!(
        t.iter()
            .any(|t| t.vertices.iter().any(|p| p[1] == 0.25 + 1e-16))
    );
    // Two tiny ends and nothing between: flat.
    assert_eq!(
        body_mesh(&[node(0.0, 1e-15), node(2.0, 1e-13)], 8),
        Err(BodyMeshError::Flat)
    );
    // Errors still come first.
    assert_eq!(
        body_mesh(&[node(0.0, 1e-16), node(0.0, 1.0)], 8),
        Err(BodyMeshError::NotIncreasing { node: 1 })
    );
}

fn f32_round(t: &[Triangle]) -> Vec<Triangle> {
    t.iter()
        .map(|t| Triangle {
            vertices: t.vertices.map(|p| p.map(|x| f64::from(x as f32))),
        })
        .collect()
}

#[test]
fn sub_hull_ends_in_a_point() {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join("sub.avl")).unwrap();
    let file = load_avl_bytes(&bytes, &dir).unwrap();
    let c = case_solids(&file, &dir, false, 16).unwrap();
    let hull = &c.solids[0];
    assert_eq!(hull.name, "Hull");
    assert_eq!(hull.kind, SolidKind::Body { index: 0 });
    let max_x = hull
        .triangles
        .iter()
        .flat_map(|t| t.vertices)
        .map(|p| p[0])
        .fold(f64::MIN, f64::max);
    // Every corner at the tail x is the one apex point.
    let tail: std::collections::BTreeSet<[u64; 3]> = hull
        .triangles
        .iter()
        .flat_map(|t| t.vertices)
        .filter(|p| p[0] == max_x)
        .map(|p| p.map(f64::to_bits))
        .collect();
    assert_eq!(tail.len(), 1, "{tail:?}");
    let w = check(&hull.triangles).unwrap();
    let r = check(&f32_round(&hull.triangles)).unwrap();
    assert_eq!(w.euler(), 2);
    assert_eq!(
        (r.triangles, r.vertices, r.edges),
        (w.triangles, w.vertices, w.edges)
    );
}
