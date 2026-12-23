//! T213: invariants of `build_bodies` (T209) on random bodies: every image
//! is its body mirrored about `YDUPLICATE`, sizes are copied, and the node
//! slots are laid out contiguously with one stray node after each image.
//! All checked exactly (bit for bit), NaN radii included.

use proptest::prelude::*;
use volar_geom::Vec3;
use volar_geom::airfoil::{Camber, body_thread_line};
use volar_geom::body::{
    BODY_NODE_LIMIT, BodyLayout, BodySpec, bdupl, body_nodes, body_size, build_bodies,
};
use volar_geom::mesh::BodyNode;

/// A closed pod outline: n points round from the tail over the top to the
/// nose and back underneath, length `len`, half-thickness `t`, offset `c`.
fn pod(len: f64, t: f64, c: f64, n: usize) -> Camber {
    let (mut x, mut y) = (Vec::new(), Vec::new());
    for i in 0..n {
        let th = std::f64::consts::PI * i as f64 / (n - 1) as f64;
        x.push(len * 0.5 * (1.0 + th.cos()));
        y.push(c + t * th.sin());
    }
    for i in 1..n {
        let th = std::f64::consts::PI * (1.0 - i as f64 / (n - 1) as f64);
        x.push(len * 0.5 * (1.0 + th.cos()));
        y.push(c - t * th.sin());
    }
    body_thread_line(&x, &y).unwrap()
}

#[derive(Debug, Clone)]
struct Spec {
    name: String,
    n_body: i32,
    b_space: f64,
    scale: [f64; 3],
    translate: [f64; 3],
    y_duplicate: Option<f64>,
    /// (length, half-thickness, offset, points), or no shape.
    shape: Option<(f64, f64, f64, usize)>,
}

fn spec() -> impl Strategy<Value = Spec> {
    let scale = prop_oneof![
        3 => (0.1f64..3.0, 0.1f64..3.0, 0.1f64..3.0),
        1 => (-2.0f64..2.0, -2.0f64..2.0, -2.0f64..2.0),
        1 => Just((1.0, 1.0, 1.0)),
    ];
    let translate = (
        -5.0f64..5.0,
        prop_oneof![Just(0.0), -3.0f64..3.0],
        -2.0f64..2.0,
    );
    let ydup = prop_oneof![
        2 => Just(None),
        1 => Just(Some(0.0)),
        2 => (-3.0f64..3.0).prop_map(Some),
    ];
    let shape = prop_oneof![
        5 => (0.5f64..10.0, 0.05f64..1.0, -0.2f64..0.2, 9usize..25).prop_map(Some),
        1 => Just(None),
    ];
    (
        "[a-zA-Z ]{0,45}",
        prop_oneof![
            Just(-5i32),
            Just(-1),
            Just(0),
            Just(1),
            Just(101),
            Just(102),
            2i32..130
        ],
        -3.0f64..3.0,
        scale,
        translate,
        ydup,
        shape,
    )
        .prop_map(|(name, n_body, b_space, s, t, y_duplicate, shape)| Spec {
            name,
            n_body,
            b_space,
            scale: [s.0, s.1, s.2],
            translate: [t.0, t.1, t.2],
            y_duplicate,
            shape,
        })
}

fn same_node(a: &BodyNode, b: &BodyNode) -> bool {
    a.point.x.to_bits() == b.point.x.to_bits()
        && a.point.y.to_bits() == b.point.y.to_bits()
        && a.point.z.to_bits() == b.point.z.to_bits()
        && a.radius.to_bits() == b.radius.to_bits()
}

fn bits3(v: [f64; 3]) -> [u64; 3] {
    v.map(f64::to_bits)
}

fn check(specs: &[Spec]) -> Result<(), TestCaseError> {
    let threads: Vec<Option<Camber>> = specs
        .iter()
        .map(|s| s.shape.map(|(l, t, c, n)| pod(l, t, c, n)))
        .collect();
    let input: Vec<BodySpec> = specs
        .iter()
        .zip(&threads)
        .map(|(s, t)| BodySpec {
            name: &s.name,
            n_body: s.n_body,
            b_space: s.b_space,
            scale: s.scale,
            translate: s.translate,
            y_duplicate: s.y_duplicate,
            thread: t.as_ref(),
        })
        .collect();
    let lay: BodyLayout = build_bodies(&input);

    let images = specs.iter().filter(|s| s.y_duplicate.is_some()).count();
    prop_assert_eq!(lay.bodies.len(), specs.len() + images);

    let (mut k, mut slot) = (0, 0);
    let mut capped = Vec::new();
    for (s, t) in specs.iter().zip(&threads) {
        let b = &lay.bodies[k];
        let asked = usize::try_from(s.n_body).unwrap_or(0);
        let n = asked.min(BODY_NODE_LIMIT);
        prop_assert_eq!(&b.name, &s.name);
        prop_assert_eq!((b.first_node, b.n_nodes), (slot, n));
        if asked > BODY_NODE_LIMIT {
            capped.push((k, asked));
        }
        let nodes = &lay.nodes[slot..slot + n];
        // The body's own nodes: MAKEBODY's, or the TRANSLATE point with
        // radius 0 for a body without a shape.
        match t {
            Some(t) => {
                let made = body_nodes(t, asked, s.b_space, s.scale, s.translate);
                prop_assert_eq!(made.nodes.len(), n);
                for (a, m) in nodes.iter().zip(&made.nodes) {
                    prop_assert!(same_node(a, m), "{a:?} vs {m:?}");
                }
            }
            None => {
                for a in nodes {
                    prop_assert_eq!(bits3([a.point.x, a.point.y, a.point.z]), bits3(s.translate));
                    // 0, or NaN when scale y * scale z < 0, as MAKEBODY's
                    // sqrt(scale y * scale z) * t / 2 gives it.
                    let r = (s.scale[1] * s.scale[2]).sqrt() * 0.0;
                    prop_assert_eq!(a.radius.to_bits(), r.to_bits());
                    prop_assert!(a.radius == 0.0 || s.scale[1] * s.scale[2] < 0.0);
                }
            }
        }
        let size = body_size(nodes);
        prop_assert_eq!(
            bits3([b.length, b.surface_area, b.volume]),
            bits3([size.length, size.surface_area, size.volume])
        );
        // Every node of a body has its TRANSLATE y.
        for a in nodes {
            prop_assert_eq!(a.point.y.to_bits(), s.translate[1].to_bits());
        }
        slot += n;
        k += 1;

        if let Some(yd) = s.y_duplicate {
            let img = &lay.bodies[k];
            prop_assert_eq!((img.first_node, img.n_nodes), (slot, n));
            prop_assert_eq!(&img.name, &bdupl(&s.name, nodes, size, yd).name);
            prop_assert_eq!(
                bits3([img.length, img.surface_area, img.volume]),
                bits3([b.length, b.surface_area, b.volume])
            );
            let mirror = |a: &BodyNode| BodyNode {
                point: Vec3::new(a.point.x, 2.0 * yd - a.point.y, a.point.z),
                radius: a.radius,
            };
            let img_nodes = &lay.nodes[slot..slot + n];
            for (a, m) in img_nodes.iter().zip(nodes) {
                prop_assert!(same_node(a, &mirror(m)), "{a:?} vs mirror of {m:?}");
            }
            slot += n;
            // The stray node: the image's first node mirrored back, when
            // the body has nodes; for Nbody 0 the empty slot mirrored in
            // place, (0, 2 ydupl, 0); none for a negative Nbody (T259).
            if n > 0 {
                prop_assert!(same_node(&lay.nodes[slot], &mirror(&img_nodes[0])));
                slot += 1;
            } else if s.n_body == 0 {
                let zero = BodyNode {
                    point: Vec3::ZERO,
                    radius: 0.0,
                };
                prop_assert!(same_node(&lay.nodes[slot], &mirror(&zero)));
                prop_assert_eq!(lay.nodes[slot].point.y.to_bits(), (2.0 * yd).to_bits());
                slot += 1;
            }
            k += 1;
        }
    }
    prop_assert_eq!(lay.nodes.len(), slot);
    prop_assert_eq!(&lay.capped, &capped);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn layout_invariants(specs in proptest::collection::vec(spec(), 0..6)) {
        check(&specs)?;
    }
}

/// Hand-picked edge cases: no bodies, a body on the mirror plane, an image
/// plane through the body, Nbody 0, 1, 101 and 102, no shape with an image.
#[test]
fn edge_cases() {
    let base = Spec {
        name: "Pod".into(),
        n_body: 20,
        b_space: 1.0,
        scale: [1.0; 3],
        translate: [0.0; 3],
        y_duplicate: None,
        shape: Some((4.0, 0.3, 0.0, 15)),
    };
    let with = |f: &dyn Fn(&mut Spec)| {
        let mut s = base.clone();
        f(&mut s);
        s
    };
    let cases = vec![
        vec![],
        vec![base.clone()],
        vec![with(&|s| s.y_duplicate = Some(0.0))],
        vec![with(&|s| {
            s.y_duplicate = Some(0.0);
            s.translate = [0.0, 1.5, 0.0];
        })],
        vec![with(&|s| {
            s.y_duplicate = Some(1.5);
            s.translate = [0.0, 1.5, 0.0];
        })],
        vec![with(&|s| {
            s.n_body = 0;
            s.y_duplicate = Some(1.0);
        })],
        vec![with(&|s| {
            s.n_body = 1;
            s.y_duplicate = Some(1.0);
        })],
        vec![
            with(&|s| {
                s.n_body = -1;
                s.y_duplicate = Some(1.0);
            }),
            with(&|s| {
                s.n_body = 0;
                s.y_duplicate = Some(0.0);
                s.shape = None;
            }),
            with(&|s| s.n_body = -7),
        ],
        vec![with(&|s| s.n_body = 101), with(&|s| s.n_body = 102)],
        vec![
            with(&|s| {
                s.shape = None;
                s.y_duplicate = Some(-2.0);
                s.translate = [1.0, 0.5, -0.5];
            }),
            base.clone(),
        ],
    ];
    for c in &cases {
        check(c).unwrap_or_else(|e| panic!("{c:?}: {e}"));
    }
    // The image of a body on its own mirror plane lies on top of it.
    let on = with(&|s| {
        s.y_duplicate = Some(1.5);
        s.translate = [0.0, 1.5, 0.0];
    });
    let t = pod(4.0, 0.3, 0.0, 15);
    let lay = build_bodies(&[BodySpec {
        name: &on.name,
        n_body: on.n_body,
        b_space: on.b_space,
        scale: on.scale,
        translate: on.translate,
        y_duplicate: on.y_duplicate,
        thread: Some(&t),
    }]);
    assert_eq!(lay.nodes[0..20], lay.nodes[20..40]);
    assert_eq!(lay.nodes.len(), 41);
    assert_eq!(lay.bodies[1].name, "Pod (YDUP)");
}
