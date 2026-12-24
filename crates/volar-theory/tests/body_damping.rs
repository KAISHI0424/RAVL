//! T443: pitch damping of an AVL body. A symmetric ogive-cylinder body
//! alone (diameter 1, length 10, pointed ends, centroid x_c = 5; Sref = Cref = Bref = 1) in
//! steady pitch rate about reference points at x_r = 0, 3, 5, 7, against
//! slender-body theory.
//!
//! In slender-body theory the local cross flow is `w(x) = U α + q (x −
//! x_r)` and the normal force per length `ρ U d(S w)/dx`, so a closed body
//! has no `CL_q`, and `Cm_q = 4 Vol (x_c − x_r)/(Sref Cref²)` per
//! `q̂ = q c/2U`, zero about the centroid.
//!
//! AVL's BDFORC force on each segment is `U_n × SRC`, the Lagally force
//! on the source line: the `S' w` half of `d(S w)/dx`. For uniform cross
//! flow (α, β) the other half `S w'` vanishes, so AVL is exact there (the
//! Munk moment of T442). In pitch rate it does not, so:
//!
//! Findings (24, 48, 96 nodes):
//! - `Cm_q` is zero about the centroid, as in slender theory, to the
//!   node discretisation (2e-7..8e-7 of `4 Vol L`, shrinking with nodes).
//! - `CL_q = −4 Vol/(Sref Cref) = −2 Cm_α`, where slender theory has 0
//!   (to 1e-12 at every node count; 0.3% to 0.02% short of the exact
//!   volume like `Cm_α`).
//! - `Cm_q` about other points is twice slender theory's, `8 Vol (x_c −
//!   x_r)`: the row's 5% fails by design of AVL's body force; logged as
//!   AVL behaviour.
//! - The reference-point rule holds exactly (1e-10): `Cm_q(x_r) =
//!   Cm_q(x_c) − (x_r − x_c)(2 Cm_α − CL_q)/Cref`.

use std::f64::consts::PI;
use std::path::{Path, PathBuf};

use volar_aero::{
    OperatingPoint, force_derivatives, moment_derivatives, references, solve, stability_rates,
    vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const LEN: f64 = 10.0;
const CENTROID: f64 = 5.0;

/// Symmetric ogive-cylinder of radius 0.5 with pointed ends 2.5 long.
fn radius(x: f64) -> f64 {
    let nose = 2.5;
    let t = if x < nose {
        x / nose
    } else if x > LEN - nose {
        (LEN - x) / nose
    } else {
        1.0
    };
    0.5 * (1.0 - (1.0 - t).powi(2))
}

/// Volume by the midpoint rule.
fn volume() -> f64 {
    let n = 100_000;
    let h = LEN / f64::from(n);
    (0..n)
        .map(|k| PI * radius((f64::from(k) + 0.5) * h).powi(2) * h)
        .sum()
}

fn work_dir() -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("volar_body_damping_{}", volar_testdata::test_id()));
    std::fs::create_dir_all(&dir).unwrap();
    let n = 400;
    let outline: Vec<(f64, f64)> = (0..=n)
        .map(|k| {
            let x = LEN * f64::from(k) / f64::from(n);
            (x, radius(x))
        })
        .collect();
    let mut s = String::from("ogive cylinder\n");
    for (x, z) in outline.iter().rev() {
        s += &format!("{x} {z}\n");
    }
    for (x, z) in outline.iter().skip(1) {
        s += &format!("{x} {}\n", -z);
    }
    std::fs::write(dir.join("body.dat"), s).unwrap();
    dir
}

/// `(CL_q, Cm_q, Cm_α)` of the body about `x_r` with `nodes` nodes.
fn derivatives(dir: &Path, x_r: f64, nodes: u32) -> (f64, f64, f64) {
    let text = format!(
        "B\n0.0\n0 0 0.0\n1.0 1.0 1.0\n{x_r} 0.0 0.0\nBODY\nHull\n{nodes} 1.0\nBFIL\nbody.dat\n"
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, dir, false).unwrap();
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, 0.0, -1.0);
    let refs = references(&f.header);
    let fd = force_derivatives(&s.totals, &vinfab(0.0, 0.0), &rates, refs);
    let md = moment_derivatives(&s.totals, &vinfab(0.0, 0.0), &rates, 0.0, -1.0, refs);
    (fd.cl.q, md.cm.q, md.cm.alpha)
}

#[test]
fn body_pitch_damping_against_slender_body_theory() {
    let dir = work_dir();
    let vol = volume();
    let mut last_gap = f64::INFINITY;
    for nodes in [24, 48, 96] {
        let (clq_c, cmq_c, cma) = derivatives(&dir, CENTROID, nodes);
        // Zero about the centroid, to the node discretisation (measured
        // 8.3e-7, 3.1e-7, 2.3e-7 of 4 Vol L, shrinking with the nodes).
        let scale = 4.0 * vol * LEN;
        let gap = cmq_c.abs() / scale;
        assert!(
            gap < 1e-6 && gap < last_gap,
            "{nodes}: Cm_q at centroid {cmq_c}"
        );
        last_gap = gap;
        assert!(
            (clq_c + 2.0 * cma).abs() < 1e-12 * cma,
            "{nodes}: {clq_c} {cma}"
        );
        let short = 1.0 + clq_c / (4.0 * vol);
        assert!(short > 0.0 && short < 4e-3, "{nodes}: CL_q {clq_c}");
        for x_r in [0.0, 3.0, 7.0] {
            let (clq, cmq, cma_r) = derivatives(&dir, x_r, nodes);
            // CL_q and Cm_α do not depend on the reference point.
            assert!((clq - clq_c).abs() < 1e-12 * cma && (cma_r - cma).abs() < 1e-12 * cma);
            // The reference-point rule.
            let rule = cmq_c - (x_r - CENTROID) * (2.0 * cma - clq_c);
            assert!(
                (cmq - rule).abs() < 1e-10 * cmq.abs(),
                "{x_r}: {cmq} {rule}"
            );
            // Twice slender-body theory.
            let slender = 4.0 * vol * (CENTROID - x_r);
            let r = cmq / slender;
            assert!(
                (r - 2.0).abs() < 8e-3,
                "{nodes} {x_r}: {cmq} against {slender}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
