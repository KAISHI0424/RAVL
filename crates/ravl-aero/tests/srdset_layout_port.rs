//! T210: SRDSET with image bodies. Probe `srdset_input` runs AVL 3.52's own
//! INPUT and then its SRDSET on 14 files (the samples with bodies, the BFILE
//! scenarios with YDUPLICATE images, a body without a shape, two bodies) at
//! Mach 0 with the file's IYSYM and at Mach 0.5 with IYSYM = 1. RAVL builds
//! the same bodies (`build_bodies`, T209) and sets the strengths with
//! `srdset_layout`, which reads each body's BLEN from AVL's node slot after it
//! (an image's stray node included). Every strength of every node slot must
//! match: bit for bit on Linux, to 1e-12 relative elsewhere.

use proptest::prelude::*;
use ravl_aero::{BodyLine, srdset, srdset_layout};
use ravl_geom::Vec3;
use ravl_geom::airfoil::{Camber, body_thread_line};
use ravl_geom::body::{BodyLayout, BodySpec, build_bodies};
use ravl_geom::mesh::{Body, BodyNode};
use ravl_io::avl::{BodyShape, parse_avl_in, read_body_shapes};
use ravl_testdata::{probe_text, workspace_root};

struct Run {
    label: String,
    name: String,
    nbody: usize,
    nlnode: usize,
    iysym: i32,
    betm: f64,
    xyzref: Vec3,
    /// (l, iu) -> SRC_U, DBL_U(1:3), 1-based keys in order.
    srd: Vec<(usize, usize, [f64; 4])>,
}

fn runs() -> Vec<Run> {
    let text = probe_text("srdset_input").unwrap();
    let mut out: Vec<Run> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        match f.first() {
            Some(&"FILE") => {
                let (label, name) = f[1].split_once('/').unwrap();
                assert_eq!(f[3], "0", "{line}: AVL refused it");
                let num = |i: usize| f[i].parse::<f64>().unwrap();
                out.push(Run {
                    label: label.to_string(),
                    name: name.to_string(),
                    nbody: f[4].parse().unwrap(),
                    nlnode: f[5].parse().unwrap(),
                    iysym: f[6].parse().unwrap(),
                    betm: num(7),
                    xyzref: Vec3::new(num(8), num(9), num(10)),
                    srd: Vec::new(),
                });
            }
            Some(&"SRD") => {
                let v = [f[3], f[4], f[5], f[6]].map(|s| s.parse::<f64>().unwrap());
                let r = out.last_mut().unwrap();
                r.srd
                    .push((f[1].parse().unwrap(), f[2].parse().unwrap(), v));
            }
            _ => {}
        }
    }
    out
}

fn layout(label: &str, name: &str) -> BodyLayout {
    let dir = match label {
        "runs" => workspace_root().join("reference/avl-3.52/runs"),
        l => workspace_root().join("tests/data/avl-quirks").join(l),
    };
    let src = std::fs::read_to_string(dir.join(name))
        .unwrap()
        .replace("\r\n", "\n");
    let file = parse_avl_in(&src, &dir).unwrap();
    let threads: Vec<Option<Camber>> = read_body_shapes(&file, &dir)
        .iter()
        .map(|s| match s {
            BodyShape::Shape(c) => {
                let (x, y): (Vec<f64>, Vec<f64>) = c.points.iter().map(|p| (p[0], p[1])).unzip();
                Some(body_thread_line(&x, &y).unwrap())
            }
            _ => None,
        })
        .collect();
    let specs: Vec<BodySpec> = file
        .bodies
        .iter()
        .zip(&threads)
        .map(|(b, t)| BodySpec {
            name: &b.name,
            n_body: usize::try_from(b.n_body).unwrap(),
            b_space: b.b_space,
            scale: b.scale,
            translate: b.translate,
            y_duplicate: b.y_duplicate,
            thread: t.as_ref(),
        })
        .collect();
    build_bodies(&specs)
}

/// RAVL's strengths in AVL's node-slot layout: [slot][iu] = SRC, DBL(1:3).
fn slots(layout: &BodyLayout, lines: &[BodyLine]) -> Vec<[[f64; 4]; 6]> {
    let mut out = vec![[[0.0; 4]; 6]; layout.nodes.len()];
    for (b, line) in layout.bodies.iter().zip(lines) {
        for (l, seg) in line.strengths.iter().enumerate() {
            for (iu, s) in seg.iter().enumerate() {
                out[b.first_node + l][iu] = [s.source, s.doublet[0], s.doublet[1], s.doublet[2]];
            }
        }
    }
    out
}

fn same(a: f64, b: f64, scale: f64) -> bool {
    if cfg!(target_os = "linux") {
        a.to_bits() == b.to_bits()
    } else {
        (a - b).abs() <= 1e-12 * scale.max(1e-300)
    }
}

#[test]
fn matches_avl_srdset_after_input() {
    let runs = runs();
    assert_eq!(runs.len(), 28);
    let (mut values, mut old_rule_differs) = (0, Vec::new());
    for r in &runs {
        let what = format!("{}/{} betm {} iysym {}", r.label, r.name, r.betm, r.iysym);
        let lay = layout(&r.label, &r.name);
        assert_eq!(
            (lay.bodies.len(), lay.nodes.len()),
            (r.nbody, r.nlnode),
            "{what}"
        );
        assert_eq!(r.srd.len(), r.nlnode * 6, "{what}");
        let lines = srdset_layout(r.betm, r.xyzref, r.iysym, &lay);
        let got = slots(&lay, &lines);
        let scale = r
            .srd
            .iter()
            .flat_map(|(_, _, v)| v.iter())
            .fold(0.0f64, |m, v| m.max(v.abs()));
        for (k, (l, iu, w)) in r.srd.iter().enumerate() {
            assert_eq!((*l, *iu), (k / 6 + 1, k % 6 + 1));
            for (c, (g, v)) in got[l - 1][iu - 1].iter().zip(w).enumerate() {
                assert!(
                    same(*g, *v, scale),
                    "{what}: node {l} iu {iu} [{c}] {g:e} vs AVL {v:e}"
                );
                values += 1;
            }
        }
        // The plain `srdset` takes the next body's first node (or 0) instead
        // of the stray node after an image body.
        let mut plain = lines.clone();
        srdset(r.betm, r.xyzref, r.iysym, &mut plain);
        if plain != lines {
            old_rule_differs.push(format!("{}/{} {}", r.label, r.name, r.iysym));
        }
    }
    assert_eq!(values, runs.iter().map(|r| r.nlnode * 24).sum::<usize>());
    // In none of the 28 runs does the stray node change AVL's result: the
    // halving test only depends on BLEN for a body whose first node has
    // 0 < y, and there the stray node and the next body's first node give the
    // same answer. `stray_node_sets_blen` below shows a case where they don't.
    assert!(old_rule_differs.is_empty(), "{old_rule_differs:?}");
}

fn node(x: f64, y: f64, r: f64) -> BodyNode {
    BodyNode {
        point: Vec3 { x, y, z: 0.0 },
        radius: r,
    }
}

fn body(name: &str, first_node: usize, n_nodes: usize) -> Body {
    Body {
        name: name.to_string(),
        first_node,
        n_nodes,
        length: 1.0,
        surface_area: 0.0,
        volume: 0.0,
    }
}

/// A hand-made layout: a body at y = 0.01 and its image at y = 0.03 (from
/// YDUPLICATE 0.02), the image followed by a stray node at x = 50. With
/// IYSYM = 1 the image's BLEN is |50 - 0| = 50 through the stray node, so
/// 0.03 <= 0.001 * 50 halves its area; the plain rule (x = 0 past the last
/// body) gives BLEN = 0 and the full area. The first body's BLEN comes from
/// the image's first node in both rules.
#[test]
fn stray_node_sets_blen() {
    let nodes = vec![
        node(0.0, 0.01, 0.0),
        node(0.5, 0.01, 0.2),
        node(1.0, 0.01, 0.0),
        node(0.0, 0.03, 0.0),
        node(0.5, 0.03, 0.2),
        node(1.0, 0.03, 0.0),
        node(50.0, 0.03, 0.0),
    ];
    let layout = BodyLayout {
        bodies: vec![body("pod", 0, 3), body("pod (YDUP)", 3, 3)],
        nodes,
        capped: Vec::new(),
    };
    let xyzref = Vec3 {
        x: 0.25,
        y: 0.0,
        z: 0.0,
    };
    let lines = srdset_layout(1.0, xyzref, 1, &layout);
    let mut plain = lines.clone();
    srdset(1.0, xyzref, 1, &mut plain);
    // First body: same in both, full area (BLEN = 0 from the image's x = 0).
    assert_eq!(lines[0], plain[0]);
    // Image: halved through the stray node, so every strength is half.
    for (l, (a, b)) in lines[1]
        .strengths
        .iter()
        .zip(&plain[1].strengths)
        .enumerate()
    {
        for (iu, (sa, sb)) in a.iter().zip(b).enumerate() {
            assert_eq!(sa.source, 0.5 * sb.source, "node {l} iu {iu}");
            for k in 0..3 {
                assert_eq!(sa.doublet[k], 0.5 * sb.doublet[k], "node {l} iu {iu}");
            }
        }
    }
    assert_ne!(lines[1].strengths[0][0].source, 0.0);
    // With IYSYM = 0 nothing is halved and the rules agree.
    let lines0 = srdset_layout(1.0, xyzref, 0, &layout);
    let mut plain0 = lines0.clone();
    srdset(1.0, xyzref, 0, &mut plain0);
    assert_eq!(lines0, plain0);
    assert_eq!(lines0[1], plain[1]);
}

// T212: the Prandtl-Glauert property of `srdset_layout`.

/// `layout` with every x (node slots included) divided by `beta`.
fn stretched(layout: &BodyLayout, beta: f64) -> BodyLayout {
    let mut out = layout.clone();
    for n in &mut out.nodes {
        n.point.x /= beta;
    }
    out
}

/// The largest error, relative to the largest strength, of the property:
/// SRDSET at `beta` equals, segment by segment, the `beta = 1` strengths of
/// the stretched layout (`S'`) combined with SRDSET's flow vector at `beta`:
/// S(iu) = (u_x / beta) S'(x) + u_y S'(y) + u_z S'(z), where u is the unit
/// freestream (iu < 3) or the rotation flow `rlref x w` (iu >= 3) from the
/// unstretched geometry. Every strength is linear in that flow vector.
fn pg_error(layout: &BodyLayout, beta: f64, xyzref: Vec3, iysym: i32) -> f64 {
    let at_beta = srdset_layout(beta, xyzref, iysym, layout);
    let xref1 = Vec3::new(xyzref.x / beta, xyzref.y, xyzref.z);
    let at_one = srdset_layout(1.0, xref1, iysym, &stretched(layout, beta));
    let scale = at_beta
        .iter()
        .flat_map(|b| b.strengths.iter().flatten())
        .flat_map(|s| std::iter::once(s.source).chain(s.doublet))
        .fold(0.0f64, |m, v| m.max(v.abs()));
    let mut worst = 0.0f64;
    for (b, b1) in at_beta.iter().zip(&at_one) {
        for l in 0..b.nodes.len().saturating_sub(1) {
            let (n1, n2) = (b.nodes[l], b.nodes[l + 1]);
            let r = [
                0.5 * (n2.x + n1.x) - xyzref.x,
                0.5 * (n2.y + n1.y) - xyzref.y,
                0.5 * (n2.z + n1.z) - xyzref.z,
            ];
            for iu in 0..6 {
                let u = if iu < 3 {
                    let mut u = [0.0; 3];
                    u[iu] = 1.0;
                    u
                } else {
                    let mut w = [0.0; 3];
                    w[iu - 3] = 1.0;
                    [
                        r[1] * w[2] - r[2] * w[1],
                        r[2] * w[0] - r[0] * w[2],
                        r[0] * w[1] - r[1] * w[0],
                    ]
                };
                let c = [u[0] / beta, u[1], u[2]];
                let s1 = &b1.strengths[l];
                let want_src: f64 = (0..3).map(|j| c[j] * s1[j].source).sum();
                let got = &b.strengths[l][iu];
                let mut err = (got.source - want_src).abs();
                for k in 0..3 {
                    let want: f64 = (0..3).map(|j| c[j] * s1[j].doublet[k]).sum();
                    err = err.max((got.doublet[k] - want).abs());
                }
                worst = worst.max(err / scale.max(f64::MIN_POSITIVE));
            }
        }
    }
    worst
}

/// The property on every probe file, at several Mach numbers, with the
/// probe's reference point and both IYSYM values. AVL's symmetry-plane test
/// measures BLEN in unstretched x, so the stretched layout could halve a
/// different set of bodies; it doesn't on any of these files.
#[test]
fn prandtl_glauert_on_probe_files() {
    let mut seen = std::collections::BTreeSet::new();
    let mut checked = 0;
    for r in runs() {
        if !seen.insert((r.label.clone(), r.name.clone())) {
            continue;
        }
        let lay = layout(&r.label, &r.name);
        for mach in [0.0f64, 0.3, 0.5, 0.8, 0.95] {
            let beta = (1.0 - mach * mach).sqrt();
            for iysym in [0, 1] {
                let e = pg_error(&lay, beta, r.xyzref, iysym);
                assert!(
                    e <= 1e-12,
                    "{}/{} Mach {mach} iysym {iysym}: {e:e}",
                    r.label,
                    r.name
                );
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 14 * 5 * 2);
}

fn random_layout() -> impl Strategy<Value = BodyLayout> {
    // Each body: nodes with increasing x, one y (0, negative, or >= 1, so the
    // symmetry-plane test can't flip), random z and radii; maybe a stray
    // node after it.
    let body = (
        prop::collection::vec((0.01f64..2.0, -0.5f64..0.5, 0.0f64..0.6), 0..12),
        -3.0f64..3.0,
        prop_oneof![Just(0.0), -2.0f64..-0.01, 1.0f64..4.0],
        any::<bool>(),
        -5.0f64..5.0,
    );
    prop::collection::vec(body, 1..5).prop_map(|bodies| {
        let mut lay = BodyLayout {
            bodies: Vec::new(),
            nodes: Vec::new(),
            capped: Vec::new(),
        };
        for (i, (steps, x0, y, stray, xs)) in bodies.into_iter().enumerate() {
            let first = lay.nodes.len();
            let mut x = x0;
            for (dx, z, r) in &steps {
                lay.nodes.push(BodyNode {
                    point: Vec3::new(x, y, *z),
                    radius: *r,
                });
                x += dx;
            }
            lay.bodies.push(Body {
                name: format!("B{i}"),
                first_node: first,
                n_nodes: steps.len(),
                length: 0.0,
                surface_area: 0.0,
                volume: 0.0,
            });
            if stray {
                lay.nodes.push(BodyNode {
                    point: Vec3::new(xs, y, 0.0),
                    radius: 0.0,
                });
            }
        }
        lay
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn prandtl_glauert_on_random_layouts(
        lay in random_layout(),
        mach in 0.0f64..0.95,
        xref in (-2.0f64..2.0, -1.0f64..1.0, -1.0f64..1.0),
        iysym in 0i32..2,
    ) {
        let beta = (1.0 - mach * mach).sqrt();
        let e = pg_error(&lay, beta, Vec3::new(xref.0, xref.1, xref.2), iysym);
        prop_assert!(e <= 1e-12, "{e:e}");
    }
}
