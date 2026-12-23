//! T239: symmetry properties of the body chain (`srdset_layout` then
//! `vsrd`), on random layouts and on the 14 `body_chain` probe files.
//!
//! - Images in y = 0 (`IYSYM = 1`, `YSYM = 0`) mirror the whole source and
//!   doublet system, whatever its strengths, so the velocity at the mirror
//!   point is the mirrored velocity, for every unit component:
//!   W(x, -y, z) = (Wx, -Wy, Wz). With `IYSYM = -1` the image has the
//!   opposite sign: W(x, -y, z) = (-Wx, Wy, -Wz).
//! - A body together with its `YDUPLICATE` image at `IYSYM = 0` is the body
//!   alone with an image plane: `IYSYM = 1` for the components that are
//!   symmetric in y (u, w and the pitch rate q) and `IYSYM = -1` for the
//!   others (v, roll p, yaw r), as long as SRDSET does not halve the body
//!   (it is off the plane) and the moment reference point is on the plane.
//!
//! The sums run in another order, so the checks are to 1e-12 of the
//! largest velocity of that component.

use proptest::prelude::*;
use volar_aero::{ImagePlanes, srdset_layout, vsrd};
use volar_geom::Vec3;
use volar_geom::body::BodyLayout;
use volar_geom::input::body_layout;
use volar_geom::mesh::{Body, BodyNode};
use volar_io::avl::{parse_avl_in, read_body_shapes};
use volar_testdata::{probe_text, workspace_root};

const NU: usize = 6;
/// Components symmetric in y: u, w, q.
const SYMMETRIC: [usize; 3] = [0, 2, 4];
/// Components antisymmetric in y: v, p, r.
const ANTISYMMETRIC: [usize; 3] = [1, 3, 5];

fn planes(iysym: i32) -> ImagePlanes {
    ImagePlanes {
        iysym,
        ysym: 0.0,
        izsym: 0,
        zsym: 0.0,
    }
}

fn field(
    layout: &BodyLayout,
    beta: f64,
    xyzref: Vec3,
    iysym: i32,
    srcore: f64,
    pts: &[Vec3],
) -> Vec<Vec3> {
    let lines = srdset_layout(beta, xyzref, iysym, layout);
    vsrd(beta, &planes(iysym), srcore, &lines, pts, NU)
}

fn mirror(p: Vec3) -> Vec3 {
    Vec3::new(p.x, -p.y, p.z)
}

/// The largest |component| of `w` for unit component `iu`, over all points.
fn scale(w: &[Vec3], iu: usize) -> f64 {
    w.chunks(NU).map(|r| r[iu]).fold(0.0f64, |m, v| {
        m.max(v.x.abs()).max(v.y.abs()).max(v.z.abs())
    })
}

/// Largest error of `a` against `b` (`sign` applied per axis), relative to
/// the largest velocity of each component, over the components `ius`.
fn worst(a: &[Vec3], b: &[Vec3], sign: [f64; 3], ius: &[usize]) -> f64 {
    let mut out = 0.0f64;
    for &iu in ius {
        let s = scale(b, iu).max(scale(a, iu)).max(1e-300);
        for (ra, rb) in a.chunks(NU).zip(b.chunks(NU)) {
            let (va, vb) = (ra[iu], rb[iu]);
            for (x, y) in [
                (va.x, sign[0] * vb.x),
                (va.y, sign[1] * vb.y),
                (va.z, sign[2] * vb.z),
            ] {
                out = out.max((x - y).abs() / s);
            }
        }
    }
    out
}

/// Mirror property of a layout at `points`: the error for IYSYM = 1 and -1.
fn mirror_error(layout: &BodyLayout, beta: f64, xyzref: Vec3, srcore: f64, points: &[Vec3]) -> f64 {
    let mirrored: Vec<Vec3> = points.iter().map(|&p| mirror(p)).collect();
    let all: Vec<usize> = (0..NU).collect();
    let mut e = 0.0f64;
    for (iysym, sign) in [(1, [1.0, -1.0, 1.0]), (-1, [-1.0, 1.0, -1.0])] {
        let w = field(layout, beta, xyzref, iysym, srcore, points);
        let wm = field(layout, beta, xyzref, iysym, srcore, &mirrored);
        e = e.max(worst(&wm, &w, sign, &all));
    }
    e
}

/// The size the random mirror check measures against, per unit component:
/// the sum over the bodies of each body's own largest velocity, with no
/// image plane, at the points and at their mirror points (where its
/// image's velocity shows). Bodies and images can cancel in the total, so
/// a bound on the total alone fails on round-off where the total is small
/// (Windows CI hit 3.9e-12 of it). Kaishi chose this scale on 2026-12-06.
fn body_parts_scale(
    layout: &BodyLayout,
    beta: f64,
    xyzref: Vec3,
    srcore: f64,
    points: &[Vec3],
    mirrored: &[Vec3],
) -> [f64; NU] {
    let mut out = [0.0f64; NU];
    for b in &layout.bodies {
        let one = BodyLayout {
            bodies: vec![b.clone()],
            nodes: layout.nodes.clone(),
            capped: Vec::new(),
        };
        let w = field(&one, beta, xyzref, 0, srcore, points);
        let wm = field(&one, beta, xyzref, 0, srcore, mirrored);
        for (iu, o) in out.iter_mut().enumerate() {
            *o += scale(&w, iu) + scale(&wm, iu);
        }
    }
    out
}

/// [`mirror_error`] relative to [`body_parts_scale`] instead of the total.
fn mirror_error_of_parts(
    layout: &BodyLayout,
    beta: f64,
    xyzref: Vec3,
    srcore: f64,
    points: &[Vec3],
) -> f64 {
    let mirrored: Vec<Vec3> = points.iter().map(|&p| mirror(p)).collect();
    let parts = body_parts_scale(layout, beta, xyzref, srcore, points, &mirrored);
    let mut e = 0.0f64;
    for (iysym, sign) in [(1, [1.0, -1.0, 1.0]), (-1, [-1.0, 1.0, -1.0])] {
        let w = field(layout, beta, xyzref, iysym, srcore, points);
        let wm = field(layout, beta, xyzref, iysym, srcore, &mirrored);
        for (iu, &s) in parts.iter().enumerate() {
            let s = s.max(1e-300);
            for (ra, rb) in wm.chunks(NU).zip(w.chunks(NU)) {
                let (va, vb) = (ra[iu], rb[iu]);
                for (x, y) in [
                    (va.x, sign[0] * vb.x),
                    (va.y, sign[1] * vb.y),
                    (va.z, sign[2] * vb.z),
                ] {
                    e = e.max((x - y).abs() / s);
                }
            }
        }
    }
    e
}

fn node(p: Vec3, radius: f64) -> BodyNode {
    BodyNode { point: p, radius }
}

fn body(name: &str, first_node: usize, n_nodes: usize) -> Body {
    Body {
        name: name.to_string(),
        first_node,
        n_nodes,
        length: 1.0,
        surface_area: 0.0,
        volume: 0.0,
        stray_after: false,
    }
}

/// A layout of `bodies` (each a list of nodes), and the same with each
/// body followed by its mirror image in y = 0 (as BDUPL builds it).
fn layouts(bodies: &[Vec<(Vec3, f64)>]) -> (BodyLayout, BodyLayout) {
    let (mut alone, mut both) = (
        BodyLayout {
            bodies: Vec::new(),
            nodes: Vec::new(),
            capped: Vec::new(),
        },
        BodyLayout {
            bodies: Vec::new(),
            nodes: Vec::new(),
            capped: Vec::new(),
        },
    );
    for (k, b) in bodies.iter().enumerate() {
        alone
            .bodies
            .push(body(&format!("b{k}"), alone.nodes.len(), b.len()));
        alone.nodes.extend(b.iter().map(|&(p, r)| node(p, r)));
        both.bodies
            .push(body(&format!("b{k}"), both.nodes.len(), b.len()));
        both.nodes.extend(b.iter().map(|&(p, r)| node(p, r)));
        both.bodies
            .push(body(&format!("b{k} (YDUP)"), both.nodes.len(), b.len()));
        both.nodes
            .extend(b.iter().map(|&(p, r)| node(mirror(p), r)));
    }
    (alone, both)
}

/// Duplicate property: the error of (body + image, IYSYM 0) against the
/// body alone with IYSYM = 1 (u, w, q) and IYSYM = -1 (v, p, r).
fn duplicate_error(
    alone: &BodyLayout,
    both: &BodyLayout,
    beta: f64,
    xyzref: Vec3,
    srcore: f64,
    pts: &[Vec3],
) -> f64 {
    let w2 = field(both, beta, xyzref, 0, srcore, pts);
    let ws = field(alone, beta, xyzref, 1, srcore, pts);
    let wa = field(alone, beta, xyzref, -1, srcore, pts);
    worst(&w2, &ws, [1.0; 3], &SYMMETRIC).max(worst(&w2, &wa, [1.0; 3], &ANTISYMMETRIC))
}

fn vec3(r: f64) -> impl Strategy<Value = Vec3> {
    (-r..r, -r..r, -r..r).prop_map(|(x, y, z)| Vec3::new(x, y, z))
}

/// A body off the plane y = 0 (so SRDSET never halves it): 3 to 8 nodes
/// with increasing x.
fn off_plane_body() -> impl Strategy<Value = Vec<(Vec3, f64)>> {
    (
        -2.0..2.0f64,
        0.1..3.0f64,
        -1.0..1.0f64,
        prop::collection::vec(
            (0.05..1.0f64, -0.1..0.1f64, -0.1..0.1f64, 0.0..0.3f64),
            3..9,
        ),
    )
        .prop_map(|(x0, y0, z0, steps)| {
            let (mut x, mut y, mut z) = (x0, y0, z0);
            steps
                .into_iter()
                .map(|(dx, dy, dz, r)| {
                    x += dx;
                    y = (y + dy).max(0.05);
                    z += dz;
                    (Vec3::new(x, y, z), r)
                })
                .collect()
        })
}

/// Any body: off the plane or with its first node on it.
fn any_body() -> impl Strategy<Value = Vec<(Vec3, f64)>> {
    (off_plane_body(), any::<bool>()).prop_map(|(mut b, on)| {
        if on {
            for (p, _) in &mut b {
                p.y = 0.0;
            }
        }
        b
    })
}

proptest! {
    #[test]
    fn mirror_points_get_mirrored_velocities(
        bodies in prop::collection::vec(any_body(), 1..4),
        pts in prop::collection::vec(vec3(4.0), 1..12),
        mach in 0.0..0.9f64, xr in -1.0..1.0f64, zr in -1.0..1.0f64,
        srcore in prop::sample::select(vec![1.0, 0.5, 2.0, -0.5]),
    ) {
        let (alone, _) = layouts(&bodies);
        let beta = (1.0 - mach * mach).sqrt();
        // To 1e-12 of the summed bodies' own velocities, on every system
        // (Kaishi, 2026-12-06): random bodies and their images can cancel.
        let e = mirror_error_of_parts(&alone, beta, Vec3::new(xr, 0.0, zr), srcore, &pts);
        prop_assert!(e <= 1e-12, "{e:e}");
    }

    #[test]
    fn duplicate_body_is_an_image_plane(
        bodies in prop::collection::vec(off_plane_body(), 1..4),
        pts in prop::collection::vec(vec3(4.0), 1..12),
        mach in 0.0..0.9f64, xr in -1.0..1.0f64, zr in -1.0..1.0f64,
        srcore in prop::sample::select(vec![1.0, 0.5, 2.0, -0.5]),
    ) {
        let (alone, both) = layouts(&bodies);
        let beta = (1.0 - mach * mach).sqrt();
        let e = duplicate_error(&alone, &both, beta, Vec3::new(xr, 0.0, zr), srcore, &pts);
        prop_assert!(e <= 1e-12, "{e:e}");
    }
}

/// The duplicate property fails where it should not hold, so the test can
/// tell: swapping the image planes of the two groups of components gives
/// a large error, as does a moment reference point off the plane (for q).
#[test]
fn duplicate_property_is_not_vacuous() {
    let b = vec![
        (Vec3::new(0.0, 0.5, 0.0), 0.0),
        (Vec3::new(0.5, 0.55, 0.05), 0.2),
        (Vec3::new(1.0, 0.6, 0.0), 0.0),
    ];
    let (alone, both) = layouts(&[b]);
    let pts = [Vec3::new(0.3, 0.2, 0.4), Vec3::new(0.7, -0.4, -0.2)];
    let r0 = Vec3::new(0.25, 0.0, 0.0);
    assert!(duplicate_error(&alone, &both, 1.0, r0, 1.0, &pts) <= 1e-12);
    let w2 = field(&both, 1.0, r0, 0, 1.0, &pts);
    let ws = field(&alone, 1.0, r0, 1, 1.0, &pts);
    let wa = field(&alone, 1.0, r0, -1, 1.0, &pts);
    assert!(worst(&w2, &wa, [1.0; 3], &SYMMETRIC) > 1e-3);
    assert!(worst(&w2, &ws, [1.0; 3], &ANTISYMMETRIC) > 1e-3);
    // The roll rate p's flow depends on y - Yref (q's does not).
    let r1 = Vec3::new(0.25, 0.3, 0.0);
    let w2 = field(&both, 1.0, r1, 0, 1.0, &pts);
    let wa = field(&alone, 1.0, r1, -1, 1.0, &pts);
    assert!(worst(&w2, &wa, [1.0; 3], &[3]) > 1e-3);
    assert!(worst(&w2, &wa, [1.0; 3], &[1]) <= 1e-12);
}

/// The 14 `body_chain` probe files: the mirror property at the probe's own
/// field points, for each file's layout; and for the files with
/// `YDUPLICATE` bodies off the plane, the duplicate property.
#[test]
fn probe_files_keep_the_symmetries() {
    let text = probe_text("body_chain").unwrap();
    let mut files: Vec<(String, Vec<Vec3>)> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        match f.first() {
            Some(&"FILE") => files.push((f[1].to_string(), Vec::new())),
            Some(&"PT") => {
                let v: Vec<f64> = f[2..5].iter().map(|s| s.parse().unwrap()).collect();
                files
                    .last_mut()
                    .unwrap()
                    .1
                    .push(Vec3::new(v[0], v[1], v[2]));
            }
            _ => {}
        }
    }
    assert_eq!(files.len(), 14);
    let (mut mirrored, mut duplicated) = (0, 0);
    for (what, pts) in &files {
        let (label, name) = what.split_once('/').unwrap();
        let dir = match label {
            "runs" => workspace_root().join("reference/avl-3.52/runs"),
            l => workspace_root().join("tests/data/avl-quirks").join(l),
        };
        let src = std::fs::read_to_string(dir.join(name))
            .unwrap()
            .replace("\r\n", "\n");
        let file = parse_avl_in(&src, &dir).unwrap();
        let lay = body_layout(&file, &read_body_shapes(&file, &dir)).unwrap();
        if lay.bodies.is_empty() || name.starts_with("b24") {
            // b24's shapeless body gives NaN everywhere (T216).
            continue;
        }
        let r = file.header.xyz_ref;
        let xyzref = Vec3::new(r[0], 0.0, r[2]);
        // Bodies and their images (each image follows its body). With
        // IYSYM = 1, SRDSET halves a body whose first node has y <= 0.001
        // BLEN, so an image at negative y is halved and its body is not:
        // the mirror property holds for the bodies without their images.
        // (AVL itself stops on YDUPLICATE 0 when IYSYM is not 0.)
        let images: Vec<usize> = (0..lay.bodies.len())
            .filter(|&k| lay.bodies[k].name.ends_with("(YDUP)"))
            .collect();
        let mut alone = lay.clone();
        alone.bodies.retain(|b| !b.name.ends_with("(YDUP)"));
        for beta in [1.0, (1.0f64 - 0.64).sqrt()] {
            let e = mirror_error(&alone, beta, xyzref, 1.0, pts);
            assert!(e <= 1e-12, "{what}: {e:e}");
        }
        mirrored += 1;
        if images.is_empty() {
            continue;
        }
        let off_plane = images.iter().all(|&k| {
            let b = &lay.bodies[k - 1];
            let n = &lay.nodes[b.first_node..b.first_node + b.n_nodes];
            n.iter().all(|p| p.point.y > 0.01)
        });
        if !off_plane || images.len() * 2 != lay.bodies.len() {
            continue;
        }
        let e = duplicate_error(&alone, &lay, 1.0, xyzref, 1.0, pts);
        assert!(e <= 1e-12, "{what}: {e:e}");
        // The halved image breaks the mirror property of the pair.
        assert!(mirror_error(&lay, 1.0, xyzref, 1.0, pts) > 1e-3, "{what}");
        duplicated += 1;
    }
    assert_eq!(mirrored, 12);
    assert_eq!(duplicated, 1);
}
