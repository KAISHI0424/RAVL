//! T442: the Munk moment of an AVL body. A prolate spheroid body alone
//! (diameter 1, fineness ratio 6, 10, 15) at angle of attack and in
//! sideslip, against slender-body theory: zero lift and side force, and
//! an unstable couple `Cm_α = 2 Vol/(Sref Cref)` (`Cn_β` alike over
//! Bref), and against the exact potential-flow value for the spheroid,
//! `(k2 − k1)` times that ([`spheroid_apparent_mass`]).
//!
//! Findings (Sref = Cref = Bref = 1, reference point mid-body):
//! - Lift and side force vanish (below 1e-9; the blunt ends of the
//!   spheroid leave that much); `Cn_β` equals `Cm_α` to
//!   round-off (the body is axisymmetric).
//! - `Cm_α` converges to `2 Vol` exactly, at second order in the node
//!   spacing (0.32%, 0.08%, 0.03% short at 24, 48, 96 nodes), whatever the
//!   fineness ratio: AVL's source + doublet line is pure slender-body
//!   theory.
//! - So AVL overestimates the potential-flow Munk moment of a stubby body
//!   by `1/(k2 − k1) − 1`: 15% at fineness 6, 6.4% at 10, 3.3% at 15.

use std::f64::consts::PI;
use std::path::{Path, PathBuf};

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::spheroid_apparent_mass;

const FINENESS: [f64; 3] = [6.0, 10.0, 15.0];

fn work_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volar_munk_{}", volar_testdata::test_id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes a spheroid of diameter 1 and length `len` (x from 0, outline
/// points cosine-spaced) and returns its file name.
fn spheroid_file(dir: &Path, len: f64) -> String {
    let n = 400;
    let outline: Vec<(f64, f64)> = (0..=n)
        .map(|k| {
            let t = PI * f64::from(k) / f64::from(n);
            let x = 0.5 * len * (1.0 - t.cos());
            (x, 0.5 * t.sin())
        })
        .collect();
    let mut s = String::from("spheroid\n");
    for (x, z) in outline.iter().rev() {
        s += &format!("{x} {z}\n");
    }
    for (x, z) in outline.iter().skip(1) {
        s += &format!("{x} {}\n", -z);
    }
    let name = format!("spheroid{}.dat", len.round());
    std::fs::write(dir.join(&name), s).unwrap();
    name
}

/// `(Cm_α, Cn_β, |CL|, |CY|)` of the body alone with `nodes` nodes.
fn body(dir: &Path, name: &str, len: f64, nodes: u32) -> (f64, f64, f64, f64) {
    let text = format!(
        "B\n0.0\n0 0 0.0\n1.0 1.0 1.0\n{} 0.0 0.0\nBODY\nHull\n{nodes} 1.0\nBFIL\n{name}\n",
        len / 2.0
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, dir, false).unwrap();
    let at = |alpha: f64, beta: f64| {
        let op = OperatingPoint {
            alpha,
            beta,
            wrot: Vec3::ZERO,
            delcon: vec![],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        solve(&f, &mesh, &op, &[]).unwrap().totals.loads
    };
    let (p, m) = (at(0.01, 0.0), at(-0.01, 0.0));
    let (pb, mb) = (at(0.0, 0.01), at(0.0, -0.01));
    (
        (p.cm.y - m.cm.y) / 0.02,
        (pb.cm.z - mb.cm.z) / 0.02,
        p.cl.abs().max(m.cl.abs()),
        pb.cy.abs().max(mb.cy.abs()),
    )
}

#[test]
fn munk_moment_of_a_spheroid() {
    let dir = work_dir();
    for f in FINENESS {
        let len = f;
        let name = spheroid_file(&dir, len);
        let two_vol = 2.0 * 4.0 / 3.0 * PI * 0.25 * (len / 2.0);
        let mut gaps = Vec::new();
        for nodes in [24, 48, 96] {
            let (cma, cnb, cl, cy) = body(&dir, &name, len, nodes);
            assert!(cl < 1e-8 && cy < 1e-8, "f {f}: {cl} {cy}");
            assert!((cma - cnb).abs() <= 1e-12 * cma, "f {f}: {cma} {cnb}");
            gaps.push(1.0 - cma / two_vol);
        }
        // Second order in the node spacing, towards 2 Vol from below.
        assert!(gaps.iter().all(|g| *g > 0.0), "f {f}: {gaps:?}");
        for w in gaps.windows(2) {
            let r = w[0] / w[1];
            assert!((3.0..5.5).contains(&r), "f {f}: {gaps:?}");
        }
        assert!(gaps[2] < 5e-4, "f {f}: {gaps:?}");
        // Against the potential-flow moment (k2 − k1) 2 Vol.
        let (k1, k2) = spheroid_apparent_mass(f);
        let (cma, ..) = body(&dir, &name, len, 96);
        let over = cma / ((k2 - k1) * two_vol) - 1.0;
        let expected = 1.0 / (k2 - k1) - 1.0;
        assert!((over - expected).abs() < 1e-3, "f {f}: {over} {expected}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
