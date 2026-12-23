//! T283: closed triangle meshes of bodies for STL: watertight (T129's
//! checker), volume and area of an analytic cylinder-cone body, the exact
//! polygon factor against AVL's cone sums, and bd's fuselage against the
//! volume AVL prints.

use proptest::prelude::*;
use std::f64::consts::PI;
use volar_geom::Vec3;
use volar_geom::body::body_size;
use volar_geom::body_mesh::{BodyMeshError, body_mesh, polygon_factor};
use volar_geom::input::body_layout;
use volar_geom::mesh::BodyNode;
use volar_geom::watertight::check;
use volar_io::avl::{body_shapes, parse_avl_reading};
use volar_testdata::{AVL_VERSION, workspace_root};

fn node(x: f64, y: f64, z: f64, r: f64) -> BodyNode {
    BodyNode {
        point: Vec3::new(x, y, z),
        radius: r,
    }
}

/// Cylinder of radius 1 from x = 0 to 2 (flat nose), then a cone to a point
/// at x = 3.
fn cylinder_cone() -> Vec<BodyNode> {
    vec![
        node(0.0, 0.0, 0.0, 1.0),
        node(2.0, 0.0, 0.0, 1.0),
        node(3.0, 0.0, 0.0, 0.0),
    ]
}

#[test]
fn cylinder_cone_matches_the_analytic_body() {
    let vol = PI * 2.0 + PI / 3.0;
    let area = PI + 2.0 * PI * 2.0 + PI * 2f64.sqrt();
    for n in [256, 512, 1024] {
        let w = check(&body_mesh(&cylinder_cone(), n).unwrap()).unwrap();
        assert_eq!(w.euler(), 2);
        assert_eq!(w.triangles, n + 2 * n + n);
        assert!(((w.volume - vol) / vol).abs() < 1e-3, "n {n}: {}", w.volume);
        assert!(((w.area - area) / area).abs() < 1e-3, "n {n}: {}", w.area);
        // Exact polygon factor.
        assert!((w.volume - polygon_factor(n) * vol).abs() < 1e-12 * vol);
    }
}

#[test]
fn pointed_ends_and_flat_ends() {
    // Both ends pointed (spindle), one pointed, none pointed.
    let shapes = [
        vec![
            node(0.0, 0.0, 0.0, 0.0),
            node(1.0, 0.0, 0.0, 0.5),
            node(2.0, 0.0, 0.0, 0.0),
        ],
        vec![node(0.0, 0.0, 0.0, 0.0), node(1.0, 0.0, 0.0, 0.5)],
        vec![node(0.0, 0.0, 0.0, 0.3), node(1.0, 0.0, 0.0, 0.5)],
    ];
    for nodes in shapes {
        let w = check(&body_mesh(&nodes, 16).unwrap()).unwrap();
        assert_eq!(w.euler(), 2);
        let avl = body_size(&nodes).volume;
        assert!((w.volume - polygon_factor(16) * avl).abs() < 1e-14 * avl.max(1.0));
    }
}

#[test]
fn bd_fuselage_volume_matches_avl() {
    let runs = workspace_root().join(format!("reference/avl-{AVL_VERSION}/runs"));
    let read = |name: &str| std::fs::read_to_string(runs.join(name)).map_err(|e| e.to_string());
    let src = read("bd.avl").unwrap();
    let file = parse_avl_reading(&src, read).unwrap();
    let shapes = body_shapes(&file, read);
    let layout = body_layout(&file, &shapes).unwrap();
    let body = &layout.bodies[0];
    assert_eq!(body.name.trim_end(), "Fuse pod");
    let nodes = &layout.nodes[body.first_node..body.first_node + body.n_nodes];
    // AVL 3.52, bd.avl, OPER > X > FB: "Vol 63.920303" (Length 24.168728,
    // Asurf 135.596150).
    let avl_printed = 63.920303;
    assert!((body.volume - avl_printed).abs() < 5e-7);
    let w = check(&body_mesh(nodes, 128).unwrap()).unwrap();
    assert_eq!(w.euler(), 2);
    assert!(
        ((w.volume - avl_printed) / avl_printed).abs() < 1e-3,
        "{} vs {avl_printed}",
        w.volume
    );
    assert!((w.volume - polygon_factor(128) * body.volume).abs() < 1e-12 * body.volume);
}

#[test]
fn errors() {
    let ok = node(0.0, 0.0, 0.0, 1.0);
    assert_eq!(body_mesh(&[ok], 8), Err(BodyMeshError::TooFewNodes(1)));
    assert_eq!(
        body_mesh(&cylinder_cone(), 2),
        Err(BodyMeshError::TooFewAround(2))
    );
    let mut n = cylinder_cone();
    n[1].radius = 0.0;
    assert_eq!(
        body_mesh(&n, 8),
        Err(BodyMeshError::InteriorPinch { node: 1 })
    );
    n[1].radius = -1.0;
    assert!(matches!(
        body_mesh(&n, 8),
        Err(BodyMeshError::BadRadius { node: 1, .. })
    ));
    n[1].radius = f64::NAN;
    assert!(matches!(
        body_mesh(&n, 8),
        Err(BodyMeshError::BadRadius { node: 1, .. })
    ));
    let mut n = cylinder_cone();
    n[1].point.x = 0.0;
    assert_eq!(
        body_mesh(&n, 8),
        Err(BodyMeshError::NotIncreasing { node: 1 })
    );
    assert_eq!(
        body_mesh(&[node(0.0, 0.0, 0.0, 0.0), node(1.0, 0.0, 0.0, 0.0)], 8),
        Err(BodyMeshError::Flat)
    );
    assert_eq!(
        BodyMeshError::InteriorPinch { node: 1 }.to_string(),
        "node 1 has radius 0 between the body's ends"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// Any body with positive radii (pointed or flat ends, thread line off
    /// the axis) is watertight, outward and has exactly the polygon factor
    /// times AVL's cone-sum volume.
    #[test]
    fn any_body_is_watertight(
        steps in prop::collection::vec((0.01f64..3.0, 0.01f64..2.0, -1.0f64..1.0), 2..12),
        pointed in (any::<bool>(), any::<bool>()),
        n_around in 3usize..40,
        y in -5.0f64..5.0,
    ) {
        let mut x = -1.0;
        let mut nodes = Vec::new();
        for (dx, r, z) in &steps {
            nodes.push(node(x, y, *z, *r));
            x += dx;
        }
        nodes.push(node(x, y, 0.0, 0.5));
        if pointed.0 { nodes[0].radius = 0.0; }
        if pointed.1 { nodes.last_mut().unwrap().radius = 0.0; }
        let tris = body_mesh(&nodes, n_around).unwrap();
        let w = check(&tris).unwrap();
        prop_assert_eq!(w.euler(), 2);
        let avl = body_size(&nodes).volume;
        prop_assert!((w.volume - polygon_factor(n_around) * avl).abs() < 1e-11 * avl.max(1.0),
            "{} vs {}", w.volume, polygon_factor(n_around) * avl);
    }
}
