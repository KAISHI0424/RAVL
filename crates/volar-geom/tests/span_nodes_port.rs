//! T220: MAKESURF's spanwise nodes when the surface gives no Nspanwise
//! (amake.f lines 101-150), against probe `span_nodes_a`, which runs AVL's own
//! lines on 54 section layouts (14 hand-made: straight, dihedral, kinked,
//! zero-length interval, Nspan 0 and 1, fins, every Sspace class, |Sspace| >= 4,
//! negative y, 500 strips, tiny and huge spans, 12 sections, no strips; 40
//! random). Bit for bit on Linux (Rust and gfortran share glibc's cos), 1e-12
//! relative elsewhere.

use proptest::prelude::*;
use volar_geom::Vec3;
use volar_geom::span::{SpanNodes, section_arc_lengths, span_nodes_by_section};
use volar_testdata::probe_text;

#[derive(Default)]
struct Layout {
    id: usize,
    y: Vec<f64>,
    z: Vec<f64>,
    nspan: Vec<usize>,
    sspace: Vec<f64>,
    yzlen: Vec<f64>,
    ipt: Vec<usize>,
    ypt: Vec<f64>,
    ycp: Vec<f64>,
}

fn layouts() -> Vec<Layout> {
    let text = probe_text("span_nodes_a").unwrap();
    let mut out: Vec<Layout> = Vec::new();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split_whitespace().collect();
        let num = |i: usize| f[i].parse::<f64>().unwrap();
        if f[0] == "LAYOUT" {
            out.push(Layout {
                id: f[1].parse().unwrap(),
                ..Layout::default()
            });
            continue;
        }
        let l = out.last_mut().unwrap();
        let k: usize = f[1].parse().unwrap();
        match f[0] {
            "SEC" => {
                assert_eq!(k, l.y.len() + 1);
                l.y.push(num(2));
                l.z.push(num(3));
                l.nspan.push(f[4].parse().unwrap());
                l.sspace.push(num(5));
            }
            "YZLEN" => l.yzlen.push(num(2)),
            "IPT" => l.ipt.push(f[2].parse().unwrap()),
            "YPT" => {
                assert_eq!(k, l.ypt.len() + 1);
                l.ypt.push(num(2));
            }
            "YCP" => {
                assert_eq!(k, l.ycp.len() + 1);
                l.ycp.push(num(2));
            }
            other => panic!("{other}"),
        }
    }
    out
}

fn same(a: f64, b: f64, scale: f64) -> bool {
    if volar_testdata::GLIBC_MATH {
        a.to_bits() == b.to_bits()
    } else {
        (a - b).abs() <= 1e-12 * scale.max(f64::MIN_POSITIVE)
    }
}

fn run(l: &Layout) -> (Vec<f64>, SpanNodes) {
    let xyz: Vec<Vec3> =
        l.y.iter()
            .zip(&l.z)
            .map(|(&y, &z)| Vec3::new(0.0, y, z))
            .collect();
    let yzlen = section_arc_lengths(&xyz);
    let nodes = span_nodes_by_section(&yzlen, &l.nspan, &l.sspace);
    (yzlen, nodes)
}

#[test]
fn matches_avl_on_every_layout() {
    let all = layouts();
    assert_eq!(all.len(), 54);
    let mut values = 0;
    for l in &all {
        let (yzlen, nodes) = run(l);
        let scale = l.yzlen.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let id = l.id;
        assert_eq!(yzlen.len(), l.yzlen.len(), "{id}");
        for (i, (g, w)) in yzlen.iter().zip(&l.yzlen).enumerate() {
            assert!(same(*g, *w, scale), "{id}: YZLEN {i} {g:e} vs {w:e}");
        }
        let ipt: Vec<usize> = nodes.section_edge.iter().map(|i| i + 1).collect();
        assert_eq!(ipt, l.ipt, "{id}: IPTLOC");
        assert_eq!(nodes.edges.len(), l.ypt.len(), "{id}");
        assert_eq!(nodes.control_points.len(), l.ycp.len(), "{id}");
        for (i, (g, w)) in nodes.edges.iter().zip(&l.ypt).enumerate() {
            assert!(same(*g, *w, scale), "{id}: YPT {} {g:e} vs {w:e}", i + 1);
        }
        for (i, (g, w)) in nodes.control_points.iter().zip(&l.ycp).enumerate() {
            assert!(same(*g, *w, scale), "{id}: YCP {} {g:e} vs {w:e}", i + 1);
        }
        values += yzlen.len() + ipt.len() + nodes.edges.len() + nodes.control_points.len();
    }
    // Every value in the probe file was compared.
    let rows = probe_text("span_nodes_a")
        .unwrap()
        .lines()
        .filter(|l| {
            ["YZLEN", "IPT", "YPT", "YCP"]
                .iter()
                .any(|k| l.starts_with(k))
        })
        .count();
    assert_eq!(values, rows);
    // The 500-strip layout is there.
    assert_eq!(all[10].ypt.len(), 501);
}

#[test]
fn edge_cases() {
    assert!(section_arc_lengths(&[]).is_empty());
    assert_eq!(section_arc_lengths(&[Vec3::new(3.0, 1.0, 2.0)]), vec![0.0]);
    // x does not count; a 3-4-5 step in y-z does.
    let l = section_arc_lengths(&[Vec3::new(0.0, 0.0, 0.0), Vec3::new(9.0, 3.0, 4.0)]);
    assert_eq!(l, vec![0.0, 5.0]);
    let n = span_nodes_by_section(&[], &[], &[]);
    assert!(n.edges.is_empty() && n.section_edge.is_empty());
    let n = span_nodes_by_section(&[0.0, 1.0, 2.0], &[0, 0, 0], &[1.0; 3]);
    assert_eq!(
        n,
        SpanNodes {
            edges: vec![0.0],
            control_points: vec![],
            section_edge: vec![0, 0, 0]
        }
    );
    // One equal-spaced strip: control point at the middle.
    let n = span_nodes_by_section(&[0.0, 2.0], &[1, 7], &[0.0, 1.0]);
    assert_eq!(n.edges, vec![0.0, 2.0]);
    assert_eq!(n.control_points, vec![1.0]);
    assert_eq!(n.section_edge, vec![0, 1]);
}

proptest! {
    /// Counts and section indices are exact; each interval's strips span its
    /// arc length from the previous section's edge; with |Sspace| <= 3 every control point lies between
    /// its strip's edges.
    #[test]
    fn structure(
        secs in proptest::collection::vec((-50.0f64..50.0, -20.0f64..20.0, 0usize..12, -3.0f64..3.0), 1..10),
    ) {
        let xyz: Vec<Vec3> = secs.iter().map(|s| Vec3::new(1.0, s.0, s.1)).collect();
        let nspans: Vec<usize> = secs.iter().map(|s| s.2).collect();
        let sspaces: Vec<f64> = secs.iter().map(|s| s.3).collect();
        let yzlen = section_arc_lengths(&xyz);
        prop_assert!(yzlen.windows(2).all(|w| w[1] >= w[0]));
        let n = span_nodes_by_section(&yzlen, &nspans, &sspaces);
        let strips: usize = nspans[..nspans.len() - 1].iter().sum();
        prop_assert_eq!(n.control_points.len(), strips);
        prop_assert_eq!(n.edges.len(), strips + 1);
        let mut at = 0;
        for (i, &e) in n.section_edge.iter().enumerate() {
            prop_assert_eq!(e, at);
            // Each interval with strips spans its own arc length, starting
            // from the previous section's edge (to 1e-10: with a positive
            // sine part, Sspace in (1, 3], SPACER's last point is
            // 1 - cos(PI/2) = 1 - 4.5e-11 * PSIN with AVL's truncated pi). An
            // interval with no strips adds nothing, so later strips move in.
            if i == 0 {
                prop_assert_eq!(n.edges[e], 0.0);
            } else if nspans[i - 1] > 0 {
                let want = n.edges[n.section_edge[i - 1]] + (yzlen[i] - yzlen[i - 1]);
                let tol = 1e-10 * yzlen[yzlen.len() - 1].max(1.0);
                prop_assert!((n.edges[e] - want).abs() <= tol, "{} vs {}", n.edges[e], want);
            } else {
                prop_assert_eq!(e, n.section_edge[i - 1]);
            }
            if i < nspans.len() - 1 {
                at += nspans[i];
            }
        }
        for (k, &c) in n.control_points.iter().enumerate() {
            let (a, b) = (n.edges[k], n.edges[k + 1]);
            prop_assert!(a.min(b) - 1e-12 <= c && c <= a.max(b) + 1e-12);
        }
    }
}
