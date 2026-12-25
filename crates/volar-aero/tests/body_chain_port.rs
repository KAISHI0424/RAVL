//! T216: the whole body chain from a file. Probe `body_chain` runs AVL 3.52's
//! own INPUT on the 14 files with bodies (the samples, the BFILE scenarios
//! with YDUPLICATE images, a body without a shape, two bodies), builds field
//! points from AVL's own nodes (every node on the axis, every second node off
//! it, a point ahead of each nose and behind each tail), and then runs SRDSET
//! and VSRD at those points for 7 variants: the file's own symmetry and core,
//! Mach 0 and 0.8 with IYSYM 0 and 1, and two with ground or free-surface
//! images and negative or large core factors.
//!
//! VOLAR builds the same bodies from the file (`parse_avl_in`, `body_layout`),
//! sets the strengths with `srdset_layout` and computes the velocities with
//! `vsrd` and `vsrd_par`. Every velocity must match: bit for bit on Linux,
//! to 1e-12 relative elsewhere. AVL's NaN (a body without BFILE has all its
//! nodes at one point, so its segments have zero length and no core) must be
//! NaN in VOLAR at the same places.

use volar_aero::{ImagePlanes, srdset_layout, vsrd, vsrd_par};
use volar_geom::Vec3;
use volar_geom::body::BodyLayout;
use volar_geom::input::body_layout;
use volar_io::avl::{AvlFile, parse_avl_in, read_body_shapes};
use volar_testdata::{probe_text, workspace_root};

struct Variant {
    id: usize,
    betm: f64,
    iysym: i32,
    izsym: i32,
    zsym: f64,
    srcore: f64,
    /// `w[i * 6 + iu]` = WC_U(1:3, i, iu).
    w: Vec<[f64; 3]>,
}

struct Run {
    label: String,
    name: String,
    nbody: usize,
    nlnode: usize,
    iysym: i32,
    izsym: i32,
    zsym: f64,
    srcore: f64,
    xyzref: Vec3,
    points: Vec<Vec3>,
    variants: Vec<Variant>,
}

fn num(s: &str) -> f64 {
    s.parse::<f64>()
        .unwrap_or_else(|_| panic!("bad number {s}"))
}

fn runs() -> Vec<Run> {
    let text = probe_text("body_chain").unwrap();
    let mut out: Vec<Run> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        match f.first() {
            Some(&"FILE") => {
                let (label, name) = f[1].split_once('/').unwrap();
                assert_eq!(f[2], "0", "{line}: AVL refused it");
                out.push(Run {
                    label: label.to_string(),
                    name: name.to_string(),
                    nbody: f[3].parse().unwrap(),
                    nlnode: f[4].parse().unwrap(),
                    iysym: f[6].parse().unwrap(),
                    izsym: f[7].parse().unwrap(),
                    zsym: num(f[8]),
                    srcore: num(f[9]),
                    xyzref: Vec3::new(num(f[10]), num(f[11]), num(f[12])),
                    points: Vec::with_capacity(f[5].parse().unwrap()),
                    variants: Vec::new(),
                });
            }
            Some(&"PT") => {
                let r = out.last_mut().unwrap();
                assert_eq!(f[1].parse::<usize>().unwrap(), r.points.len() + 1);
                r.points.push(Vec3::new(num(f[2]), num(f[3]), num(f[4])));
            }
            Some(&"VAR") => {
                let r = out.last_mut().unwrap();
                r.variants.push(Variant {
                    id: f[1].parse().unwrap(),
                    betm: num(f[2]),
                    iysym: f[3].parse().unwrap(),
                    izsym: f[4].parse().unwrap(),
                    zsym: num(f[5]),
                    srcore: num(f[6]),
                    w: Vec::new(),
                });
            }
            Some(&"W") => {
                let v = out.last_mut().unwrap().variants.last_mut().unwrap();
                let (i, iu): (usize, usize) = (f[1].parse().unwrap(), f[2].parse().unwrap());
                assert_eq!((i - 1) * 6 + iu - 1, v.w.len(), "{line}");
                v.w.push([num(f[3]), num(f[4]), num(f[5])]);
            }
            _ => {}
        }
    }
    out
}

fn load(label: &str, name: &str) -> (AvlFile, BodyLayout) {
    let dir = match label {
        "runs" => workspace_root().join("reference/avl-3.52/runs"),
        l => workspace_root().join("tests/data/avl-quirks").join(l),
    };
    let src = std::fs::read_to_string(dir.join(name))
        .unwrap()
        .replace("\r\n", "\n");
    let file = parse_avl_in(&src, &dir).unwrap();
    let layout = body_layout(&file, &read_body_shapes(&file, &dir)).unwrap();
    (file, layout)
}

fn same(a: f64, b: f64, scale: f64) -> bool {
    if a.is_nan() || b.is_nan() {
        return a.is_nan() && b.is_nan();
    }
    if volar_testdata::GLIBC_MATH {
        a.to_bits() == b.to_bits()
    } else {
        (a - b).abs() <= 1e-12 * scale.max(1e-300)
    }
}

/// The probe's field points, rebuilt from VOLAR's layout the way the probe
/// builds them from AVL's nodes, must be the probe's points bit for bit
/// (so the comparison below starts from the same points on every system
/// where the layout matches).
fn rebuilt_points(layout: &BodyLayout) -> Vec<Vec3> {
    let mut out = Vec::new();
    for b in &layout.bodies {
        let nodes = &layout.nodes[b.first_node..b.first_node + b.n_nodes];
        let (first, last) = (nodes[0].point, nodes[nodes.len() - 1].point);
        let mut blen =
            ((last.x - first.x).powi(2) + (last.y - first.y).powi(2) + (last.z - first.z).powi(2))
                .sqrt();
        if blen == 0.0 {
            blen = 1.0;
        }
        let xd = 0.25 * blen;
        out.push(Vec3::new(first.x - xd, first.y, first.z));
        for (k, n) in nodes.iter().enumerate() {
            let p = n.point;
            out.push(p);
            if k % 2 == 0 {
                out.push(Vec3::new(
                    p.x + 0.03 * blen,
                    p.y + 0.7 * n.radius + 0.05 * blen,
                    p.z - 0.4 * n.radius - 0.02 * blen,
                ));
            }
        }
        out.push(Vec3::new(last.x + xd, last.y, last.z));
    }
    out
}

#[test]
fn matches_avl_body_chain() {
    let runs = runs();
    assert_eq!(runs.len(), 14);
    let (mut values, mut nans, mut nan_files) = (0usize, 0usize, Vec::new());
    for r in &runs {
        let (file, lay) = load(&r.label, &r.name);
        let what = format!("{}/{}", r.label, r.name);
        assert_eq!(
            (lay.bodies.len(), lay.nodes.len()),
            (r.nbody, r.nlnode),
            "{what}"
        );
        // The file's own symmetry and core, as AVL's INPUT leaves them.
        assert_eq!(file.header.y_symmetry().flag(), r.iysym, "{what}");
        assert_eq!(file.header.z_symmetry().flag(), r.izsym, "{what}");
        assert_eq!(file.header.zsym, r.zsym, "{what}");
        assert_eq!(file.header.core_used().source_factor, r.srcore, "{what}");
        assert_eq!(
            file.header.xyz_ref,
            [r.xyzref.x, r.xyzref.y, r.xyzref.z],
            "{what}"
        );

        let rebuilt = rebuilt_points(&lay);
        assert_eq!(rebuilt.len(), r.points.len(), "{what}");
        // Off glibc: 1e-12 of the points' largest coordinate, the rule for
        // every exact-match test (Kaishi, 2026-12-07). A node at the origin
        // has a coordinate that cancels to 5e-11, where one unit in the last
        // place of the body's size shows (Intel Macs' math library, T2904).
        let size = r
            .points
            .iter()
            .flat_map(|p| [p.x, p.y, p.z])
            .fold(0.0f64, |m, x| m.max(x.abs()));
        for (i, (a, b)) in rebuilt.iter().zip(&r.points).enumerate() {
            for (c, (x, y)) in [a.x, a.y, a.z].iter().zip([b.x, b.y, b.z]).enumerate() {
                assert!(
                    same(*x, y, size),
                    "{what}: point {} [{c}] {x:e} vs AVL {y:e}",
                    i + 1
                );
            }
        }

        assert_eq!(r.variants.len(), 7, "{what}");
        for (k, v) in r.variants.iter().enumerate() {
            assert_eq!(v.id, k + 1);
            assert_eq!(v.w.len(), r.points.len() * 6, "{what} variant {}", v.id);
            if v.id == 1 {
                assert_eq!(
                    (v.iysym, v.izsym, v.zsym, v.srcore, v.betm),
                    (r.iysym, r.izsym, r.zsym, r.srcore, 1.0),
                    "{what}"
                );
            }
            let lines = srdset_layout(v.betm, r.xyzref, v.iysym, &lay);
            let planes = ImagePlanes {
                iysym: v.iysym,
                ysym: 0.0,
                izsym: v.izsym,
                zsym: v.zsym,
            };
            let got = vsrd(v.betm, &planes, v.srcore, &lines, &r.points, 6);
            let par = vsrd_par(v.betm, &planes, v.srcore, &lines, &r.points, 6);
            assert_eq!(got.len(), v.w.len());
            let scale =
                v.w.iter()
                    .flatten()
                    .filter(|x| x.is_finite())
                    .fold(0.0f64, |m, x| m.max(x.abs()));
            let mut file_nans = 0;
            for (j, (g, w)) in got.iter().zip(&v.w).enumerate() {
                let p = par[j];
                for (c, (gv, wv)) in [g.x, g.y, g.z].iter().zip(w).enumerate() {
                    assert!(
                        same(*gv, *wv, scale),
                        "{what} variant {}: point {} iu {} [{c}] {gv:e} vs AVL {wv:e}",
                        v.id,
                        j / 6 + 1,
                        j % 6 + 1
                    );
                    if wv.is_nan() {
                        file_nans += 1;
                    }
                    values += 1;
                }
                // Serial and parallel agree bit for bit, NaN included.
                for (a, b) in [g.x, g.y, g.z].iter().zip([p.x, p.y, p.z]) {
                    assert_eq!(
                        a.to_bits(),
                        b.to_bits(),
                        "{what} variant {}: vsrd_par",
                        v.id
                    );
                }
            }
            if file_nans > 0 {
                nans += file_nans;
                nan_files.push(format!("{what} {}", v.id));
            }
        }
    }
    let points: usize = runs.iter().map(|r| r.points.len()).sum();
    assert_eq!(values, points * 7 * 6 * 3);
    // Only b24 gives NaN, in every variant and at every one of its 34 points:
    // its second body has no BFILE, so all its nodes sit at one point (zero
    // length, zero radius). Each of its segments then has zero length and no
    // core, SRDVELC divides by zero, and the NaN reaches every point, even
    // where the segment strength is 0. (AVL 3.52's whole solution for this
    // file is NaN: OPER, A A 5, X prints CLtot = NaN.)
    assert_eq!(nans, 7 * 34 * 6 * 3, "{nan_files:?}");
    assert!(
        nan_files
            .iter()
            .all(|s| s.starts_with("bfile/b24_no_bfile_after_good_body.avl")),
        "{nan_files:?}"
    );
}
