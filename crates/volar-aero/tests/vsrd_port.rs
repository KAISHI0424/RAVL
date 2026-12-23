//! T191, T192: `vsrd` against AVL's own VSRD (probe `vsrd`, data in
//! `tests/data/probes/vsrd.txt` from T144), for every setup: with and
//! without y and z image planes (regular and free-surface, planes off the
//! origin), Mach 0 and 0.8, positive, zero and negative core factors. The
//! probe gives the node positions, radii, segment strengths and control
//! points, so the comparison is of VSRD alone.
//!
//! T199: `vsrd_par` gives the serial result bit for bit, on every setup and
//! on random ones.

use std::collections::BTreeMap;

use volar_aero::{BodyLine, ImagePlanes, SegmentStrength, vsrd, vsrd_par};
use volar_geom::Vec3;
use volar_testdata::workspace_root;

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

/// VOLAR's body lines for a setup.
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

/// The image planes of a setup.
pub fn planes(s: &Setup) -> ImagePlanes {
    ImagePlanes {
        iysym: s.iysym,
        ysym: s.ysym,
        izsym: s.izsym,
        zsym: s.zsym,
    }
}

const NONE: ImagePlanes = ImagePlanes {
    iysym: 0,
    ysym: 0.0,
    izsym: 0,
    zsym: 0.0,
};

#[test]
fn matches_every_setup_bit_for_bit() {
    let setups = setups();
    assert_eq!(setups.len(), 30);
    let mut checked = Vec::new();
    let mut values = 0;
    for (&n, s) in &setups {
        assert_eq!(s.controls.len(), s.nc);
        let w = vsrd(
            s.betm,
            &planes(s),
            s.srcore,
            &body_lines(s),
            &s.controls,
            s.nu,
        );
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
                        "setup {n}, point {}, iu {}, component {k}: VOLAR {o:e}, AVL {a:e}",
                        i + 1,
                        iu + 1
                    );
                    values += 1;
                }
            }
        }
        checked.push(n);
    }
    // Both geometries at both Mach numbers with all 7 symmetry-flag pairs,
    // and the two core-factor cases.
    assert_eq!(checked, (1..=30).collect::<Vec<_>>());
    assert_eq!(values, 30 * 4 * 6 * 3);
}

#[test]
fn no_bodies_or_single_nodes_give_zero() {
    let p = [Vec3::new(1.0, 2.0, 3.0), Vec3::new(-1.0, 0.5, 0.0)];
    assert_eq!(vsrd(1.0, &NONE, 0.25, &[], &p, 6), vec![Vec3::ZERO; 12]);
    let single = BodyLine {
        nodes: vec![Vec3::new(0.0, 0.0, 0.0)],
        radii: vec![0.1],
        strengths: vec![vec![SegmentStrength::default(); 6]],
    };
    assert_eq!(
        vsrd(0.6, &NONE, 0.25, &[single.clone(), single], &p, 6),
        vec![Vec3::ZERO; 12]
    );
    assert!(vsrd(1.0, &NONE, 0.25, &[], &[], 6).is_empty());
}

/// The velocity is linear in the strengths: scaling every strength scales
/// every velocity, and the sum of two bodies is the sum of their velocities.
#[test]
fn linear_in_strengths_and_bodies() {
    let setups = setups();
    let s = &setups[&15];
    let lines = body_lines(s);
    assert_eq!(lines.len(), 2);
    let both = vsrd(s.betm, &NONE, s.srcore, &lines, &s.controls, s.nu);
    let a = vsrd(s.betm, &NONE, s.srcore, &lines[..1], &s.controls, s.nu);
    let b = vsrd(s.betm, &NONE, s.srcore, &lines[1..], &s.controls, s.nu);
    let mut doubled = lines.clone();
    for line in &mut doubled {
        for seg in &mut line.strengths {
            for st in seg.iter_mut() {
                st.source *= 2.0;
                st.doublet = st.doublet.map(|d| d * 2.0);
            }
        }
    }
    let twice = vsrd(s.betm, &NONE, s.srcore, &doubled, &s.controls, s.nu);
    for i in 0..both.len() {
        let sum = a[i] + b[i];
        for (x, y) in [(both[i].x, sum.x), (both[i].y, sum.y), (both[i].z, sum.z)] {
            assert!((x - y).abs() <= 1e-13 * x.abs().max(1e-3), "{x} vs {y}");
        }
        // Doubling is exact in binary.
        assert_eq!(twice[i], both[i] * 2.0);
    }
}

/// An image plane acts like an explicit mirrored copy of every body, with
/// the normal doublet component flipped and every strength times the flag.
#[test]
fn images_equal_explicit_mirrored_bodies() {
    let setups = setups();
    let s = &setups[&15];
    let lines = body_lines(s);
    let mirror = |f: &dyn Fn(Vec3) -> Vec3, sign: [f64; 3], weight: f64| -> Vec<BodyLine> {
        lines
            .iter()
            .map(|l| BodyLine {
                nodes: l.nodes.iter().map(|&n| f(n)).collect(),
                radii: l.radii.clone(),
                strengths: l
                    .strengths
                    .iter()
                    .map(|seg| {
                        seg.iter()
                            .map(|st| SegmentStrength {
                                source: st.source * weight,
                                doublet: [0, 1, 2].map(|k| st.doublet[k] * sign[k] * weight),
                            })
                            .collect()
                    })
                    .collect(),
            })
            .collect()
    };
    let (ysym, zsym) = (0.3, -0.2);
    let my = move |n: Vec3| Vec3::new(n.x, 2.0 * ysym - n.y, n.z);
    let mz = move |n: Vec3| Vec3::new(n.x, n.y, 2.0 * zsym - n.z);
    let mut cases = 0;
    for iy in [-1, 0, 1] {
        for iz in [-1, 0, 1] {
            let planes = ImagePlanes {
                iysym: iy,
                ysym,
                izsym: iz,
                zsym,
            };
            let with_images = vsrd(s.betm, &planes, s.srcore, &lines, &s.controls, s.nu);
            let mut all = lines.clone();
            let (fy, fz) = (f64::from(iy), f64::from(iz));
            if iy != 0 {
                all.extend(mirror(&my, [1.0, -1.0, 1.0], fy));
            }
            if iz != 0 {
                all.extend(mirror(&mz, [1.0, 1.0, -1.0], fz));
                if iy != 0 {
                    all.extend(mirror(&|n| my(mz(n)), [1.0, -1.0, -1.0], fy * fz));
                }
            }
            let explicit = vsrd(s.betm, &NONE, s.srcore, &all, &s.controls, s.nu);
            for (a, b) in with_images.iter().zip(&explicit) {
                for (x, y) in [(a.x, b.x), (a.y, b.y), (a.z, b.z)] {
                    assert!(
                        (x - y).abs() <= 1e-13 * x.abs().max(1e-2),
                        "{iy} {iz}: {x} vs {y}"
                    );
                }
            }
            cases += 1;
        }
    }
    assert_eq!(cases, 9);
}

fn same_bits(a: &[Vec3], b: &[Vec3]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(p, q)| {
            [p.x, p.y, p.z]
                .iter()
                .zip([q.x, q.y, q.z])
                .all(|(u, v)| u.to_bits() == v.to_bits())
        })
}

/// T199: the parallel VSRD equals the serial one (and so AVL's) bit for bit
/// on every probe setup.
#[test]
fn parallel_matches_serial_on_every_setup() {
    let setups = setups();
    assert_eq!(setups.len(), 30);
    for (&n, s) in &setups {
        let (planes, lines) = (planes(s), body_lines(s));
        let ser = vsrd(s.betm, &planes, s.srcore, &lines, &s.controls, s.nu);
        let par = vsrd_par(s.betm, &planes, s.srcore, &lines, &s.controls, s.nu);
        assert!(same_bits(&ser, &par), "setup {n}");
        for (i, w) in ser.iter().enumerate() {
            let avl = s.w[&(i / s.nu + 1, i % s.nu + 1)];
            assert_eq!([w.x, w.y, w.z], avl, "setup {n}");
        }
    }
    assert!(vsrd_par(1.0, &NONE, 0.25, &[], &[], 6).is_empty());
    let p = [Vec3::new(1.0, 2.0, 3.0)];
    assert_eq!(vsrd_par(1.0, &NONE, 0.25, &[], &p, 6), vec![Vec3::ZERO; 6]);
}

mod random {
    use super::*;
    use proptest::prelude::*;

    fn vec3() -> impl Strategy<Value = Vec3> {
        (-3.0f64..3.0, -3.0f64..3.0, -3.0f64..3.0).prop_map(|(x, y, z)| Vec3::new(x, y, z))
    }

    fn strength() -> impl Strategy<Value = SegmentStrength> {
        (-1.0f64..1.0, -1.0f64..1.0, -1.0f64..1.0, -1.0f64..1.0).prop_map(|(q, a, b, c)| {
            SegmentStrength {
                source: q,
                doublet: [a, b, c],
            }
        })
    }

    fn body() -> impl Strategy<Value = BodyLine> {
        (1usize..9).prop_flat_map(|n| {
            (
                prop::collection::vec(vec3(), n),
                prop::collection::vec(0.0f64..0.5, n),
                prop::collection::vec(prop::collection::vec(strength(), 6), n),
            )
                .prop_map(|(nodes, radii, strengths)| BodyLine {
                    nodes,
                    radii,
                    strengths,
                })
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(300))]
        /// Random bodies, points, image planes, Mach and cores: the parallel
        /// result is the serial one, bit for bit.
        #[test]
        fn parallel_equals_serial(
            bodies in prop::collection::vec(body(), 0..4),
            points in prop::collection::vec(vec3(), 0..40),
            iysym in -1i32..=1, izsym in -1i32..=1,
            ysym in -1.0f64..1.0, zsym in -1.0f64..1.0,
            beta in 0.2f64..=1.0, srcore in -0.5f64..0.5, nu in 1usize..=6,
        ) {
            let planes = ImagePlanes { iysym, ysym, izsym, zsym };
            let ser = vsrd(beta, &planes, srcore, &bodies, &points, nu);
            let par = vsrd_par(beta, &planes, srcore, &bodies, &points, nu);
            prop_assert_eq!(ser.len(), points.len() * nu);
            prop_assert!(same_bits(&ser, &par));
        }
    }
}
