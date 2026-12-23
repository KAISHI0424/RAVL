//! T205: `body_nodes` against the node block of AVL 3.52's MAKEBODY (probe
//! `body_nodes`): six body shapes through READBL and GETCAM (as INPUT's BFILE
//! block), each with seven node layouts: Nbody 10, 25, 2, 101, 150 (capped to
//! 101 with AVL's message), 1 and 13; Bspace equal, cosine, sine, -sine and
//! blends; SCALE and TRANSLATE off, on, and with a negative y scale (NaN
//! radii, as in AVL).
//!
//! The nodes go through SPACER's `cos`/`sin` and GETCAM's `cos`: on Linux,
//! where Rust and gfortran share the C library, every value must match bit
//! for bit (NaN where AVL has NaN); elsewhere to 1e-12 relative to the
//! body's size.

use volar_geom::Vec3;
use volar_geom::airfoil::{Camber, body_thread_line};
use volar_geom::body::{BODY_NODE_LIMIT, body_nodes};
use volar_io::coords::read_body_shape;
use volar_testdata::{probe_text, workspace_root};

const FILES: [&str; 6] = [
    "reference/avl-3.52/runs/fuseBD.dat",
    "reference/avl-3.52/runs/fuseSupra.dat",
    "tests/data/avl-quirks/bfile/pod.dat",
    "tests/data/avl-quirks/bfile/pod2.dat",
    "tests/data/avl-quirks/bfile/p3.dat",
    "tests/data/avl-quirks/bfile/foil.dat",
];

/// The probe's cases: (Nbody, Bspace, SCALE, TRANSLATE).
const CASES: [(usize, f64, [f64; 3], [f64; 3]); 7] = [
    (10, 1.0, [1.0, 1.0, 1.0], [0.0, 0.0, 0.0]),
    (25, 2.0, [2.0, 0.5, 1.5], [-1.0, 0.7, 0.3]),
    (2, 0.0, [1.0, 1.0, 1.0], [0.0, 0.0, 0.0]),
    (101, -2.0, [0.8, 1.2, 0.9], [2.5, -1.5, -0.25]),
    (150, 1.5, [1.0, 1.0, 1.0], [0.0, 0.0, 0.0]),
    (1, 1.0, [1.0, 1.0, 1.0], [0.0, 0.0, 0.0]),
    (13, 3.0, [1.0, -1.0, 1.0], [0.5, 0.0, 0.0]),
];

const CAP_MESSAGE: &str = "* MAKEBODY: Array overflow.  Increase KLMAX to         150";

fn thread(k: usize) -> Camber {
    let text = std::fs::read_to_string(workspace_root().join(FILES[k])).unwrap();
    let f = read_body_shape(&text.replace("\r\n", "\n")).unwrap();
    let (x, y): (Vec<f64>, Vec<f64>) = f.points.iter().map(|p| (p[0], p[1])).unzip();
    body_thread_line(&x, &y).unwrap()
}

#[test]
fn matches_avl_on_every_shape_and_layout() {
    let text = probe_text("body_nodes").unwrap();
    let mut capped_next = false;
    let mut rows = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == CAP_MESSAGE {
            capped_next = true;
            continue;
        }
        let v: Vec<f64> = line
            .split_whitespace()
            .map(|t| t.parse().unwrap())
            .collect();
        rows.push((v, capped_next));
        capped_next = false;
    }
    assert_eq!(rows.len(), FILES.len() * CASES.len());
    let linux = volar_testdata::GLIBC_MATH;
    let (mut nan, mut capped) = (0, 0);
    for (i, (r, was_capped)) in rows.iter().enumerate() {
        let (k, c) = (r[0] as usize - 1, r[1] as usize - 1);
        assert_eq!((k, c), (i / CASES.len(), i % CASES.len()));
        let what = format!("{} case {}", FILES[k], c + 1);
        let (n_body, b_space, scale, translate) = CASES[c];
        let t = thread(k);
        let b = body_nodes(&t, n_body, b_space, scale, translate);
        let nvb = r[2] as usize;
        assert_eq!(b.nodes.len(), nvb, "{what}");
        assert_eq!(b.capped_from.is_some(), *was_capped, "{what}");
        if let Some(n) = b.capped_from {
            assert_eq!((n, nvb), (n_body, BODY_NODE_LIMIT));
            capped += 1;
        }
        assert_eq!(r.len(), 3 + 4 * nvb, "{what}");
        let size = t.x.iter().chain(&t.y).fold(0.0f64, |m, v| m.max(v.abs())) * 3.0;
        for (j, node) in b.nodes.iter().enumerate() {
            let got = [node.point.x, node.point.y, node.point.z, node.radius];
            for (col, g) in got.iter().enumerate() {
                let w = r[3 + col * nvb + j];
                let ok = if w.is_nan() {
                    g.is_nan()
                } else if linux {
                    g.to_bits() == w.to_bits()
                } else {
                    (g - w).abs() <= 1e-12 * size
                };
                let name = ["RL(1)", "RL(2)", "RL(3)", "RADL"][col];
                assert!(ok, "{what}: {name} node {} {g:e} vs AVL {w:e}", j + 1);
                nan += usize::from(w.is_nan());
            }
        }
    }
    assert_eq!(capped, 6);
    // The negative y scale makes every radius of case 7 NaN (13 per shape).
    assert_eq!(nan, 6 * 13);
}

/// Without SCALE or TRANSLATE the nodes run from the thread line's nose to
/// its tail on y = 0, and a symmetric pod has its nodes on z = 0.
#[test]
fn plain_nodes_follow_the_thread_line() {
    let t = thread(2);
    for (n, bspace) in [(2, 0.0), (10, 1.0), (40, -1.5), (101, 2.0)] {
        let b = body_nodes(&t, n, bspace, [1.0; 3], [0.0; 3]);
        assert_eq!(b.nodes.len(), n);
        assert_eq!(b.nodes[0].point, Vec3::new(t.x[0], 0.0, t.y[0]));
        assert_eq!(b.nodes[n - 1].point.x, t.x[49]);
        assert!(b.nodes.windows(2).all(|w| w[1].point.x >= w[0].point.x));
        assert!(
            b.nodes
                .iter()
                .all(|p| p.point.y == 0.0 && p.point.z.abs() < 1e-6)
        );
        assert!(b.nodes.iter().all(|p| p.radius >= -1e-9 && p.radius < 0.31));
    }
}

#[test]
fn node_count_edges() {
    let t = thread(0);
    assert!(body_nodes(&t, 0, 1.0, [1.0; 3], [0.0; 3]).nodes.is_empty());
    // One node: at the tail.
    let one = body_nodes(&t, 1, 1.0, [1.0; 3], [0.0; 3]);
    assert_eq!(one.nodes.len(), 1);
    assert_eq!(one.nodes[0].point.x, t.x[49]);
    assert_eq!(
        body_nodes(&t, 101, 1.0, [1.0; 3], [0.0; 3]).capped_from,
        None
    );
    let big = body_nodes(&t, 1000, 1.0, [1.0; 3], [0.0; 3]);
    assert_eq!((big.nodes.len(), big.capped_from), (101, Some(1000)));
}

/// SCALE and TRANSLATE act exactly as written: x and z scaled then shifted,
/// y only shifted, the radius scaled by sqrt(scale.y * scale.z).
#[test]
fn scale_and_translate() {
    let t = thread(3);
    let base = body_nodes(&t, 20, 1.0, [1.0; 3], [0.0; 3]);
    let s = [2.0, 4.0, 0.25];
    let d = [1.0, -2.0, 3.0];
    let moved = body_nodes(&t, 20, 1.0, s, d);
    for (a, b) in base.nodes.iter().zip(&moved.nodes) {
        assert_eq!(b.point.x, d[0] + s[0] * a.point.x);
        assert_eq!(b.point.y, d[1]);
        assert_eq!(b.point.z, d[2] + s[2] * a.point.z);
        // sqrt(4 * 0.25) = 1: the radius is unchanged.
        assert_eq!(b.radius, a.radius);
    }
}

/// T211: the parser's node-limit warning uses the same limit as MAKEBODY.
#[test]
fn parser_limit_is_makebody_limit() {
    assert_eq!(
        volar_io::avl::BODY_NODE_LIMIT,
        i32::try_from(volar_geom::body::BODY_NODE_LIMIT).unwrap()
    );
}
