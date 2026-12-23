//! T074: `srdset` against AVL's own SRDSET (probe `srdset`, data in
//! `tests/data/probes/srdset.txt`): 6 body-line geometries (one to three
//! bodies, a zero-length segment, zero end radii, bodies on, near and off
//! the y-symmetry plane, including two where AVL's BLEN rule decides) at
//! Mach 0 and 0.8 with IYSYM 0, 1 and -1.

use std::collections::BTreeMap;

use volar_aero::{BodyLine, UNIT_COMPONENTS, srdset};
use volar_geom::Vec3;
use volar_testdata::workspace_root;

#[derive(Debug, Default)]
struct Setup {
    iysym: i32,
    betm: f64,
    xyzref: Vec3,
    bodies: Vec<(usize, usize)>,
    nodes: BTreeMap<usize, (Vec3, f64)>,
    q: BTreeMap<(usize, usize), [f64; 4]>,
}

fn num(s: &str) -> f64 {
    s.parse().unwrap()
}

fn setups() -> BTreeMap<usize, Setup> {
    let text = std::fs::read_to_string(workspace_root().join("tests/data/probes/srdset.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut out: BTreeMap<usize, Setup> = BTreeMap::new();
    for row in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = row.split_whitespace().collect();
        let e = out.entry(f[1].parse().unwrap()).or_default();
        match f[0] {
            "S" => {
                e.iysym = f[3].parse().unwrap();
                e.betm = num(f[4]);
                e.xyzref = Vec3::new(num(f[5]), num(f[6]), num(f[7]));
            }
            "B" => e
                .bodies
                .push((f[3].parse().unwrap(), f[4].parse().unwrap())),
            "N" => {
                let v = Vec3::new(num(f[3]), num(f[4]), num(f[5]));
                e.nodes.insert(f[2].parse().unwrap(), (v, num(f[6])));
            }
            "Q" => {
                let key = (f[2].parse().unwrap(), f[3].parse().unwrap());
                let v = [num(f[4]), num(f[5]), num(f[6]), num(f[7])];
                assert!(e.q.insert(key, v).is_none(), "{row}");
            }
            _ => panic!("{row}"),
        }
    }
    out
}

fn lines(s: &Setup) -> Vec<BodyLine> {
    s.bodies
        .iter()
        .map(|&(first, n)| BodyLine {
            nodes: (first..first + n).map(|l| s.nodes[&l].0).collect(),
            radii: (first..first + n).map(|l| s.nodes[&l].1).collect(),
            strengths: Vec::new(),
        })
        .collect()
}

#[test]
fn matches_every_setup_bit_for_bit() {
    let setups = setups();
    assert_eq!(setups.len(), 36);
    let mut values = 0;
    for (&n, s) in &setups {
        // The probe's unused node after the last body is at x = 0, as VOLAR assumes.
        let (first, count) = *s.bodies.last().unwrap();
        assert_eq!(s.nodes[&(first + count)].0, Vec3::ZERO, "setup {n}");

        let mut bodies = lines(s);
        srdset(s.betm, s.xyzref, s.iysym, &mut bodies);
        let mut segments = 0;
        for (b, &(first, count)) in bodies.iter().zip(&s.bodies) {
            assert_eq!(b.strengths.len(), count);
            for (i, seg) in b.strengths.iter().enumerate() {
                assert_eq!(seg.len(), UNIT_COMPONENTS);
                let l = first + i;
                for (iu, st) in seg.iter().enumerate() {
                    let ours = [st.source, st.doublet[0], st.doublet[1], st.doublet[2]];
                    match s.q.get(&(l, iu + 1)) {
                        Some(avl) => {
                            for (k, (o, a)) in ours.iter().zip(avl).enumerate() {
                                assert_eq!(
                                    o.to_bits(),
                                    a.to_bits(),
                                    "setup {n}, node {l}, iu {}, value {k}: VOLAR {o:e}, AVL {a:e}",
                                    iu + 1
                                );
                                values += 1;
                            }
                        }
                        // The last node has no segment: zero.
                        None => {
                            assert_eq!(i, count - 1, "setup {n}, node {l}");
                            assert_eq!(ours, [0.0; 4]);
                        }
                    }
                }
                segments += usize::from(i + 1 < count);
            }
        }
        assert_eq!(segments * UNIT_COMPONENTS, s.q.len(), "setup {n}");
    }
    // 6 geometries with 6, 7, 9, 3, 3 and 1 segments, 6 setups each.
    assert_eq!(values, 6 * (6 + 7 + 9 + 3 + 3 + 1) * UNIT_COMPONENTS * 4);
}

/// The half-area rule: with IYSYM = 1, a body counted as on the plane gets
/// exactly half the strengths it gets with IYSYM = 0. Geometry 2's first
/// body is on it only through BLEN reaching the second body; geometry 4's
/// body is off it because BLEN reaches back to x = 0, and geometry 5's is
/// on it.
#[test]
fn half_area_on_the_symmetry_plane() {
    let setups = setups();
    // (setup with IYSYM = 0, body index, halved?)
    let cases = [
        (1, 0, true),
        (7, 0, true),
        (7, 1, false),
        (13, 0, true),
        (13, 1, true),
        (13, 2, false),
        (19, 0, false),
        (25, 0, true),
        (31, 0, false),
    ];
    for (n0, b, halved) in cases {
        let s0 = &setups[&n0];
        let s1 = &setups[&(n0 + 1)];
        assert_eq!((s0.iysym, s1.iysym), (0, 1));
        let mut b0 = lines(s0);
        let mut b1 = lines(s1);
        srdset(s0.betm, s0.xyzref, 0, &mut b0);
        srdset(s1.betm, s1.xyzref, 1, &mut b1);
        let f = if halved { 0.5 } else { 1.0 };
        for (x, y) in b0[b]
            .strengths
            .iter()
            .flatten()
            .zip(b1[b].strengths.iter().flatten())
        {
            assert_eq!(y.source, x.source * f, "setup {n0}, body {b}");
            assert_eq!(y.doublet, x.doublet.map(|d| d * f), "setup {n0}, body {b}");
        }
    }
}

/// Source strengths add up along a body to pi (r_last^2 - r_first^2) times
/// the flow along it (a telescoping sum for a straight x-aligned body).
#[test]
fn sources_telescope_for_a_straight_body() {
    let nodes: Vec<Vec3> = (0..6)
        .map(|i| Vec3::new(0.3 * f64::from(i), 0.0, 0.0))
        .collect();
    let radii = vec![0.0, 0.1, 0.2, 0.25, 0.15, 0.05];
    let mut b = vec![BodyLine {
        nodes,
        radii: radii.clone(),
        strengths: Vec::new(),
    }];
    srdset(1.0, Vec3::ZERO, 0, &mut b);
    let total: f64 = b[0].strengths.iter().map(|s| s[0].source).sum();
    #[allow(clippy::approx_constant)] // AVL's pi in SRDSET
    let avl_pi = 3.14159265;
    let expect = avl_pi * (radii[5] * radii[5] - radii[0] * radii[0]);
    assert!((total - expect).abs() < 1e-15, "{total} vs {expect}");
    // No flow across an x-aligned body from an x freestream: no doublets.
    assert!(b[0].strengths.iter().all(|s| s[0].doublet == [0.0; 3]));
}
