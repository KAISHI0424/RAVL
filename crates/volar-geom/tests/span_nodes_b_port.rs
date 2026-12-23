//! T219: MAKESURF's spanwise nodes when the surface gives Nspanwise
//! (amake.f lines 152-226), against probe `span_nodes_b`, which runs AVL's
//! own lines on 76 layouts (16 hand-made: too few strips, negative
//! Nspanwise with 2 and 3 sections, sine spacing near the root and tip, a
//! node halfway between sections, a zero-length interval, 500 strips,
//! |Sspace| >= 4, 12 sections; 60 random), 24 of which make AVL stop.
//! Bit for bit on Linux, 1e-12 relative elsewhere; the stops exactly.

use proptest::prelude::*;
use volar_geom::Vec3;
use volar_geom::span::{SpanSpacingStop, section_arc_lengths, span_nodes_uniform};
use volar_testdata::probe_text;

#[derive(Default, Debug)]
struct Layout {
    id: usize,
    nvs: i32,
    sspace: f64,
    y: Vec<f64>,
    z: Vec<f64>,
    stop: Option<usize>,
    ipt: Vec<i64>,
    ypt: Vec<f64>,
    ycp: Vec<f64>,
}

fn layouts() -> Vec<Layout> {
    let text = probe_text("span_nodes_b").unwrap();
    let mut out: Vec<Layout> = Vec::new();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split_whitespace().collect();
        let num = |i: usize| f[i].parse::<f64>().unwrap();
        if f[0] == "LAYOUT" {
            out.push(Layout {
                id: f[1].parse().unwrap(),
                nvs: f[3].parse().unwrap(),
                sspace: num(4),
                ..Layout::default()
            });
            continue;
        }
        let l = out.last_mut().unwrap();
        match f[0] {
            "SEC" => {
                l.y.push(num(2));
                l.z.push(num(3));
            }
            "STOP" => l.stop = Some(f[1].parse().unwrap()),
            "IPT" => l.ipt.push(f[2].parse().unwrap()),
            "YPT" => l.ypt.push(num(2)),
            "YCP" => l.ycp.push(num(2)),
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

fn yzlen(l: &Layout) -> Vec<f64> {
    let xyz: Vec<Vec3> =
        l.y.iter()
            .zip(&l.z)
            .map(|(&y, &z)| Vec3::new(0.0, y, z))
            .collect();
    section_arc_lengths(&xyz)
}

#[test]
fn matches_avl_on_every_layout() {
    let all = layouts();
    assert_eq!(all.len(), 76);
    assert_eq!(all.iter().filter(|l| l.stop.is_some()).count(), 24);
    for l in &all {
        let id = l.id;
        let yz = yzlen(l);
        let got = span_nodes_uniform(&yz, l.nvs, l.sspace);
        if let Some(isec) = l.stop {
            assert_eq!(got, Err(SpanSpacingStop { section: isec }), "{id}");
            continue;
        }
        let nodes = got.unwrap_or_else(|e| panic!("{id}: {e:?}"));
        let scale = yz[yz.len() - 1].abs();
        if l.nvs < 0 {
            // AVL's IPTLOC(2) = NVS + 1 there; no strip uses it.
            assert_eq!((id, l.ipt.clone()), (7, vec![1, i64::from(l.nvs) + 1]));
            assert_eq!(nodes.section_edge, vec![0, 0]);
        } else {
            let ipt: Vec<i64> = nodes.section_edge.iter().map(|&i| i as i64 + 1).collect();
            assert_eq!(ipt, l.ipt, "{id}: IPTLOC");
        }
        assert_eq!(nodes.edges.len(), l.ypt.len(), "{id}");
        assert_eq!(nodes.control_points.len(), l.ycp.len(), "{id}");
        for (i, (g, w)) in nodes.edges.iter().zip(&l.ypt).enumerate() {
            assert!(same(*g, *w, scale), "{id}: YPT {} {g:e} vs {w:e}", i + 1);
        }
        for (i, (g, w)) in nodes.control_points.iter().zip(&l.ycp).enumerate() {
            assert!(same(*g, *w, scale), "{id}: YCP {} {g:e} vs {w:e}", i + 1);
        }
    }
    // The 500-strip layout is there and loads.
    assert_eq!(all[12].ypt.len(), 501);
}

#[test]
fn avl_message() {
    assert_eq!(
        SpanSpacingStop { section: 2 }.avl_message("Wing  "),
        "*** Cannot adjust spanwise spacing at section  2, on surface Wing\n\
         *** Insufficient number of spanwise vortices to work with"
    );
    assert_eq!(
        SpanSpacingStop { section: 11 }.avl_message("Fin"),
        "*** Cannot adjust spanwise spacing at section 11, on surface Fin\n\
         *** Insufficient number of spanwise vortices to work with"
    );
}

proptest! {
    /// When AVL does not stop: every interior section lies exactly on its
    /// edge (to rounding), the section edges are in order, there are
    /// `nvs` strips, and the ends stay where SPACER put them.
    #[test]
    fn sections_land_on_edges(
        steps in proptest::collection::vec(0.05f64..5.0, 1..8),
        nvs in 1i32..60,
        sspace in -3.0f64..3.0,
    ) {
        let mut yz = vec![0.0];
        for s in &steps {
            yz.push(yz[yz.len() - 1] + s);
        }
        match span_nodes_uniform(&yz, nvs, sspace) {
            Err(SpanSpacingStop { section }) => {
                prop_assert!(section >= 2 && section < yz.len());
            }
            Ok(n) => {
                prop_assert_eq!(n.edges.len(), nvs as usize + 1);
                prop_assert_eq!(n.control_points.len(), nvs as usize);
                prop_assert!(n.section_edge.windows(2).all(|w| w[0] < w[1]));
                prop_assert_eq!(n.section_edge[0], 0);
                prop_assert_eq!(n.section_edge[yz.len() - 1], nvs as usize);
                let tol = 1e-12 * yz[yz.len() - 1];
                for (i, &e) in n.section_edge.iter().enumerate().skip(1).take(yz.len() - 2) {
                    prop_assert!((n.edges[e] - yz[i]).abs() <= tol, "{} vs {}", n.edges[e], yz[i]);
                }
                prop_assert_eq!(n.edges[0], 0.0);
            }
        }
    }

    /// With 2 sections nothing is fudged: the nodes are SPACER's, and AVL
    /// never stops.
    #[test]
    fn two_sections_never_stop(len in 0.1f64..50.0, nvs in -5i32..80, sspace in -3.0f64..3.0) {
        let n = span_nodes_uniform(&[0.0, len], nvs, sspace).unwrap();
        prop_assert_eq!(n.control_points.len(), nvs.max(0) as usize);
    }
}
