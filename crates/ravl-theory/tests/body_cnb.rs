//! T2015: the sample bodies' own side force and yawing moment in
//! sideslip against slender-body theory.
//!
//! Theory (Munk, NACA Report 184; Ashley and Landahl, *Aerodynamics of
//! Wings and Bodies*, chapter 6): a slender body whose radius ends at a
//! base of area `S_b` at `x_b` (zero at the nose) carries, per radian of
//! sideslip in AVL's standard axes, about the reference point `x_ref`,
//!
//! ```text
//! CY_β = −2 S_b / Sref
//! Cn_β = −2 [Vol − S_b (x_b − x_ref)] / (Sref Bref)
//! ```
//!
//! For a closed body (`S_b = 0`) this is Munk's unstable couple alone
//! (T442 found it exact on spheroids). The bodies' forces are AVL's
//! BDFORC (`Solution.bodies`) at α = 0 and β = ±2° by central difference,
//! with AVL's own body volume. AVL's body forces see only the free
//! stream, so the surfaces do not change them.
//!
//! Findings:
//! - With the base term, slender-body theory matches AVL within 0.5% in
//!   Cn_β and 0.1% in CY_β on bd, supra and supra-big, and the closed sub
//!   body within 0.12%. bd2, bdc, supra0, suprad and supraf share these
//!   bodies.
//! - Munk's couple alone is 6% (bd) and 14% (supra) too unstable: both
//!   pods end in an open base far behind the reference point, whose side
//!   force there gives back some of the moment.

use std::f64::consts::PI;

use ravl_aero::{OperatingPoint, solve};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::avl::parse_avl;

struct Derivs {
    /// AVL's body Cn_β and CY_β, per radian.
    cn: f64,
    cy: f64,
    /// Munk's couple alone, and slender-body theory with the base.
    munk: f64,
    cn_sbt: f64,
    cy_sbt: f64,
}

fn body_derivs(case: &str) -> Derivs {
    let path = ravl_testdata::sample_path(&format!("{case}.avl"));
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, path.parent().unwrap(), false).unwrap();
    assert!(!mesh.bodies.is_empty(), "{case}");
    let at = |beta: f64| {
        let op = OperatingPoint {
            alpha: 0.0,
            beta,
            wrot: Vec3::ZERO,
            delcon: vec![0.0; mesh.n_controls],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        let s = solve(&f, &mesh, &op, &vec![0.0; mesh.n_designs]).unwrap();
        // Standard-axis yaw is −cm.z (cm is in geometry axes).
        let cn: f64 = s.bodies.iter().map(|b| -b.cm.z).sum();
        let cy: f64 = s.bodies.iter().map(|b| b.cy).sum();
        (cn, cy)
    };
    let h = 2f64.to_radians();
    let (p, m) = (at(h), at(-h));
    let (sref, bref) = (f.header.sref_used(), f.header.bref);
    let vol: f64 = mesh.bodies.iter().map(|b| b.volume).sum();
    let (mut moment, mut base) = (vol, 0.0);
    for b in &mesh.bodies {
        let nose = mesh.body_nodes[b.first_node];
        let tail = mesh.body_nodes[b.first_node + b.n_nodes - 1];
        let sb = PI * (tail.radius.powi(2) - nose.radius.powi(2));
        base += sb;
        moment -= sb * (tail.point.x - f.header.xyz_ref[0]);
    }
    Derivs {
        cn: (p.0 - m.0) / (2.0 * h),
        cy: (p.1 - m.1) / (2.0 * h),
        munk: -2.0 * vol / (sref * bref),
        cn_sbt: -2.0 * moment / (sref * bref),
        cy_sbt: -2.0 * base / sref,
    }
}

fn check(case: &str, cn_tol: f64, cy_tol: f64, munk: [f64; 2]) {
    let d = body_derivs(case);
    let (rn, rm) = (d.cn / d.cn_sbt, d.cn / d.munk);
    println!(
        "{case}: Cn_b {:.5e} (theory {:.5e}, ratio {rn:.5}; Munk alone {:.5e}, ratio {rm:.4}), \
         CY_b {:.5e} (theory {:.5e})",
        d.cn, d.cn_sbt, d.munk, d.cy, d.cy_sbt
    );
    assert!(d.cn < 0.0, "{case}: Munk's sign");
    assert!((rn - 1.0).abs() < cn_tol, "{case}: {rn}");
    if d.cy_sbt.abs() < 1e-12 {
        assert!(d.cy.abs() < 1e-8 * d.cn.abs().max(1.0), "{case}: {}", d.cy);
    } else {
        let r = d.cy / d.cy_sbt;
        assert!((r - 1.0).abs() < cy_tol, "{case}: {r}");
    }
    assert!((munk[0]..munk[1]).contains(&rm), "{case}: {rm}");
}

#[test]
fn bd() {
    check("bd", 0.006, 0.001, [0.94, 0.95]);
}

#[test]
fn supra() {
    check("supra", 0.003, 0.001, [0.87, 0.88]);
    check("supra-big", 0.003, 0.001, [0.87, 0.88]);
}

#[test]
fn sub_closed_body() {
    check("sub", 0.0015, 0.0, [1.0005, 1.0015]);
}
