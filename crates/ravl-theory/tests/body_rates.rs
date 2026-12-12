//! T2018: the sample bodies' own rate derivatives (bd, supra, sub)
//! against slender-body theory, and against the closed form of AVL's
//! body force.
//!
//! T443 found AVL's body force (BDFORC) is the Lagally force on the
//! source line, `ρ U S'(x) w(x)` per length: half of slender-body
//! theory's `ρ U d(S w)/dx`. In pitch rate `w = q (x − x_r)`, so with
//! `q̂ = q c / 2U`, a body whose radius runs from zero at the nose to a
//! base `S_b` at `x_b` has (per AVL segment of area change `ΔS` at
//! midpoint `x_m`, AVL's own discretisation):
//!
//! ```text
//! AVL (Lagally):  CL_q = 4 Σ ΔS (x_m − x_r) / (Sref c)        → 4 [S_b (x_b − x_r) − Vol] / (Sref c)
//!                 Cm_q = −4 Σ ΔS (x_m − x_r)² / (Sref c²)     → −4 [S_b (x_b − x_r)² − 2 Vol (x_c − x_r)] / (Sref c²)
//! slender body:   CL_q = 4 S_b (x_b − x_r) / (Sref c)
//!                 Cm_q = −4 [S_b (x_b − x_r)² − Vol (x_c − x_r)] / (Sref c²)
//! ```
//!
//! Yaw rate is the same with `c → b` (`Cn_r b² = Cm_q c²`, `CY_r b =
//! CL_q c`). The derivatives are the bodies' unit-rate sensitivities
//! (`BodyForce.u`, AVL's `CMBDY_U`), at α = β = 0.
//!
//! Findings:
//! - The closed form of AVL's Lagally force matches RAVL's BDFORC port in
//!   yaw (Cn_r, CY_r) to 1e-6 on all three. In pitch it matches to 7e-5
//!   (bd) and 2e-4 (supra): their body axes bend in z (by 0.003 and
//!   0.06), which the closed form leaves out and yaw does not see.
//! - Against slender-body theory, AVL's body pitch and yaw damping is 1.9
//!   (bd), 1.35 (supra) and 2.01 (sub, closed) times larger, and its
//!   CL_q has the other sign where the body ends in an open base: slender
//!   theory's base force is positive, AVL's Lagally force negative
//!   (−4 Vol dominates). Logged as AVL behaviour (T443's finding, now on
//!   the samples).

use std::f64::consts::PI;

use ravl_aero::{OperatingPoint, solve};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::avl::parse_avl;

struct Rates {
    /// RAVL's (AVL's) body CL_q, Cm_q, Cn_r and CY_r.
    clq: f64,
    cmq: f64,
    cnr: f64,
    cyr: f64,
    /// The Lagally closed form and slender-body theory.
    clq_lagally: f64,
    cmq_lagally: f64,
    clq_slender: f64,
    cmq_slender: f64,
    /// Bref over Cref.
    b_over_c: f64,
}

fn rates(case: &str) -> Rates {
    let path = ravl_testdata::sample_path(&format!("{case}.avl"));
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, path.parent().unwrap(), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0; mesh.n_controls],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &vec![0.0; mesh.n_designs]).unwrap();
    let (sref, c, b) = (f.header.sref_used(), f.header.cref, f.header.bref);
    let xr = f.header.xyz_ref[0];
    // Unit rotations are per unit length at unit speed: q = 2 q̂ / c in
    // geometry axes (pitch agrees with standard axes), r_std = −w_z.
    let sum = |g: &dyn Fn(&ravl_aero::BodyForce) -> f64| s.bodies.iter().map(g).sum::<f64>();
    let clq = sum(&|x| x.u[4].cl) * 2.0 / c;
    let cmq = sum(&|x| x.u[4].cm.y) * 2.0 / c;
    let cnr = sum(&|x| x.u[5].cm.z) * 2.0 / b;
    let cyr = sum(&|x| -x.u[5].cy) * 2.0 / b;
    let (mut l1, mut l2, mut sb_arm, mut sb_arm2, mut vol, mut vx) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for body in &mesh.bodies {
        let nodes = &mesh.body_nodes[body.first_node..body.first_node + body.n_nodes];
        for w in nodes.windows(2) {
            let ds = PI * (w[1].radius.powi(2) - w[0].radius.powi(2));
            let xm = 0.5 * (w[0].point.x + w[1].point.x);
            l1 += ds * (xm - xr);
            l2 += ds * (xm - xr).powi(2);
            let a = PI
                * 0.5
                * (w[1].radius.powi(2) + w[0].radius.powi(2))
                * (w[1].point.x - w[0].point.x);
            vol += a;
            vx += a * xm;
        }
        let (nose, tail) = (nodes[0], nodes[nodes.len() - 1]);
        let sb = PI * (tail.radius.powi(2) - nose.radius.powi(2));
        sb_arm += sb * (tail.point.x - xr);
        sb_arm2 += sb * (tail.point.x - xr).powi(2);
    }
    let xc = vx / vol;
    Rates {
        clq,
        cmq,
        cnr,
        cyr,
        clq_lagally: 4.0 * l1 / (sref * c),
        cmq_lagally: -4.0 * l2 / (sref * c * c),
        clq_slender: 4.0 * sb_arm / (sref * c),
        cmq_slender: -4.0 * (sb_arm2 - vol * (xc - xr)) / (sref * c * c),
        b_over_c: b / c,
    }
}

fn check(case: &str, lagally_tol: f64, slender: [f64; 2]) {
    let r = rates(case);
    let rel = |a: f64, b: f64| (a / b - 1.0).abs();
    let ratio = r.cmq / r.cmq_slender;
    println!(
        "{case}: CL_q {:.5e} (Lagally {:.5e}, slender {:.5e}); Cm_q {:.5e} (Lagally {:.5e}, \
         slender {:.5e}, ratio {ratio:.4}); Cn_r b²/c² {:.5e}, CY_r b/c {:.5e}",
        r.clq,
        r.clq_lagally,
        r.clq_slender,
        r.cmq,
        r.cmq_lagally,
        r.cmq_slender,
        r.cnr * r.b_over_c.powi(2),
        r.cyr * r.b_over_c
    );
    assert!(rel(r.clq, r.clq_lagally) < lagally_tol, "{case}: CL_q");
    assert!(rel(r.cmq, r.cmq_lagally) < lagally_tol, "{case}: Cm_q");
    // Yaw is pitch with b for c (the yaw sees the straight-axis body).
    assert!(
        rel(r.cnr * r.b_over_c.powi(2), r.cmq_lagally) < 1e-6,
        "{case}: Cn_r"
    );
    assert!(
        rel(r.cyr * r.b_over_c, r.clq_lagally) < 1e-6,
        "{case}: CY_r"
    );
    assert!(r.cmq < 0.0 && r.cnr < 0.0, "{case}: damping");
    assert!((slender[0]..slender[1]).contains(&ratio), "{case}: {ratio}");
    if r.clq_slender.abs() > 1e-12 {
        assert!(r.clq * r.clq_slender < 0.0, "{case}: CL_q sign");
    }
}

#[test]
fn bd() {
    check("bd", 1e-4, [1.89, 1.91]);
}

#[test]
fn supra() {
    check("supra", 3e-4, [1.34, 1.36]);
}

#[test]
fn sub_closed_body() {
    check("sub", 1e-6, [2.00, 2.02]);
}
