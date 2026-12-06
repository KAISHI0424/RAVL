//! T191: `vsrd` against AVL's own VSRD (probe `vsrd`, data in
//! `tests/data/probes/vsrd.txt` from T144), for every setup without image
//! planes. The probe gives the node positions, radii, segment strengths
//! and control points, so the comparison is of VSRD alone.

use std::collections::BTreeMap;

use ravl_aero::{BodyLine, SegmentStrength, vsrd};
use ravl_geom::Vec3;
use ravl_testdata::workspace_root;

#[derive(Debug, Default)]
pub struct Setup {
    pub iysym: i32,
    pub ysym: f64,
    pub izsym: i32,
    pub zsym: f64,
    pub betm: f64,
    pub srcore: f64,
    pub nc: usize,
    pub nu: usize,
    /// (LFRST, NL) per body, 1-based like AVL.
    pub bodies: Vec<(usize, usize)>,
    /// Global node index -> (position, radius).
    pub nodes: BTreeMap<usize, (Vec3, f64)>,
    /// (node, iu) -> strength.
    pub q: BTreeMap<(usize, usize), SegmentStrength>,
    pub controls: Vec<Vec3>,
    /// (control point, iu) -> velocity, 1-based keys.
    pub w: BTreeMap<(usize, usize), [f64; 3]>,
}

fn num(s: &str) -> f64 {
    s.parse().unwrap()
}

pub fn setups() -> BTreeMap<usize, Setup> {
    let text = std::fs::read_to_string(workspace_root().join("tests/data/probes/vsrd.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut out: BTreeMap<usize, Setup> = BTreeMap::new();
    for row in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = row.split_whitespace().collect();
        let e = out.entry(f[1].parse().unwrap()).or_default();
        match f[0] {
            "S" => {
                e.iysym = f[3].parse().unwrap();
                e.ysym = num(f[4]);
                e.izsym = f[5].parse().unwrap();
                e.zsym = num(f[6]);
                e.betm = num(f[7]);
                e.srcore = num(f[8]);
                e.nc = f[9].parse().unwrap();
                e.nu = f[10].parse().unwrap();
            }
            "B" => e
                .bodies
                .push((f[3].parse().unwrap(), f[4].parse().unwrap())),
            "N" => {
                let v = Vec3::new(num(f[3]), num(f[4]), num(f[5]));
                e.nodes.insert(f[2].parse().unwrap(), (v, num(f[6])));
            }
            "Q" => {
                let s = SegmentStrength {
                    source: num(f[4]),
                    doublet: [num(f[5]), num(f[6]), num(f[7])],
                };
                e.q.insert((f[2].parse().unwrap(), f[3].parse().unwrap()), s);
            }
            "C" => e.controls.push(Vec3::new(num(f[3]), num(f[4]), num(f[5]))),
            "W" => {
                let key = (f[2].parse().unwrap(), f[3].parse().unwrap());
                e.w.insert(key, [num(f[4]), num(f[5]), num(f[6])]);
            }
            _ => panic!("{row}"),
        }
    }
    out
}

/// RAVL's body lines for a setup.
pub fn body_lines(s: &Setup) -> Vec<BodyLine> {
    s.bodies
        .iter()
        .map(|&(first, n)| {
            let ids: Vec<usize> = (first..first + n).collect();
            BodyLine {
                nodes: ids.iter().map(|l| s.nodes[l].0).collect(),
                radii: ids.iter().map(|l| s.nodes[l].1).collect(),
                strengths: ids
                    .iter()
                    .map(|&l| (1..=s.nu).map(|iu| s.q[&(l, iu)]).collect())
                    .collect(),
            }
        })
        .collect()
}

#[test]
fn matches_every_setup_without_images_bit_for_bit() {
    let setups = setups();
    assert_eq!(setups.len(), 30);
    let mut checked = Vec::new();
    let mut values = 0;
    for (&n, s) in &setups {
        if s.iysym != 0 || s.izsym != 0 {
            continue;
        }
        assert_eq!(s.controls.len(), s.nc);
        let w = vsrd(s.betm, s.srcore, &body_lines(s), &s.controls, s.nu);
        assert_eq!(w.len(), s.nc * s.nu);
        assert_eq!(s.w.len(), w.len(), "setup {n}");
        for i in 0..s.nc {
            for iu in 0..s.nu {
                let ours = w[i * s.nu + iu];
                let avl = s.w[&(i + 1, iu + 1)];
                for (k, (o, a)) in [ours.x, ours.y, ours.z].iter().zip(avl).enumerate() {
                    assert_eq!(
                        o.to_bits(),
                        a.to_bits(),
                        "setup {n}, point {}, iu {}, component {k}: RAVL {o:e}, AVL {a:e}",
                        i + 1,
                        iu + 1
                    );
                    values += 1;
                }
            }
        }
        checked.push(n);
    }
    // Both geometries at both Mach numbers, and the SRCORE = 0 case.
    assert_eq!(checked, [1, 8, 15, 22, 29]);
    assert_eq!(values, 5 * 4 * 6 * 3);
}

#[test]
fn no_bodies_or_single_nodes_give_zero() {
    let p = [Vec3::new(1.0, 2.0, 3.0), Vec3::new(-1.0, 0.5, 0.0)];
    assert_eq!(vsrd(1.0, 0.25, &[], &p, 6), vec![Vec3::ZERO; 12]);
    let single = BodyLine {
        nodes: vec![Vec3::new(0.0, 0.0, 0.0)],
        radii: vec![0.1],
        strengths: vec![vec![SegmentStrength::default(); 6]],
    };
    assert_eq!(
        vsrd(0.6, 0.25, &[single.clone(), single], &p, 6),
        vec![Vec3::ZERO; 12]
    );
    assert!(vsrd(1.0, 0.25, &[], &[], 6).is_empty());
}

/// The velocity is linear in the strengths: scaling every strength scales
/// every velocity, and the sum of two bodies is the sum of their velocities.
#[test]
fn linear_in_strengths_and_bodies() {
    let setups = setups();
    let s = &setups[&15];
    let lines = body_lines(s);
    assert_eq!(lines.len(), 2);
    let both = vsrd(s.betm, s.srcore, &lines, &s.controls, s.nu);
    let a = vsrd(s.betm, s.srcore, &lines[..1], &s.controls, s.nu);
    let b = vsrd(s.betm, s.srcore, &lines[1..], &s.controls, s.nu);
    let mut doubled = lines.clone();
    for line in &mut doubled {
        for seg in &mut line.strengths {
            for st in seg.iter_mut() {
                st.source *= 2.0;
                st.doublet = st.doublet.map(|d| d * 2.0);
            }
        }
    }
    let twice = vsrd(s.betm, s.srcore, &doubled, &s.controls, s.nu);
    for i in 0..both.len() {
        let sum = a[i] + b[i];
        for (x, y) in [(both[i].x, sum.x), (both[i].y, sum.y), (both[i].z, sum.z)] {
            assert!((x - y).abs() <= 1e-13 * x.abs().max(1e-3), "{x} vs {y}");
        }
        // Doubling is exact in binary.
        assert_eq!(twice[i], both[i] * 2.0);
    }
}
