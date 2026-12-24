//! T444: yaw damping and the q/r symmetry of an axisymmetric AVL body.
//! The ogive-cylinder of T443 (diameter 1, length 10, pointed ends;
//! Sref = Cref = Bref = 1) alone at alpha = beta = 0, about reference
//! points x_r = 0, 3, 5, 7, with 24, 48 and 96 nodes.
//!
//! An axisymmetric body has no preferred cross-flow plane, so turning it
//! by 90 degrees about its axis maps pitch onto yaw. In AVL's printed
//! conventions (standard axes, `DIR = -1`) that gives, exactly:
//! - `CY_r = CL_q` and `Cn_r = Cm_q` (the yaw damping equals T443's pitch
//!   damping, including AVL's factor 2 against slender-body theory);
//! - `Cn_beta = -Cm_alpha` (T442's Munk couple in yaw);
//! - no side force from sideslip and no lift from alpha (`CY_beta`,
//!   `CL_alpha` zero);
//! - no roll coupling: `Cl_p`, `Cl_beta`, `Cl_r`, `Cn_p`, `CY_p`, `Cl_q`,
//!   `Cm_r` zero (a body source line has no circulation about its axis).
//!
//! Measured: the pairs agree to the last bits (1e-15 relative) and the
//! zero terms stay below 2e-15 of the pitch values. The row first read
//! `CY_r = -CL_q`; AVL's sign conventions give `+`.

use std::path::{Path, PathBuf};

use volar_aero::{
    ForceDerivatives, MomentDerivatives, OperatingPoint, force_derivatives, moment_derivatives,
    references, solve, stability_rates, vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const LEN: f64 = 10.0;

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

fn work_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar_body_yaw_damping_{}",
        volar_testdata::test_id()
    ));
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

/// Force and moment derivatives of the body about `x_r` with `nodes`
/// nodes, at alpha = beta = 0.
fn derivatives(dir: &Path, x_r: f64, nodes: u32) -> (ForceDerivatives, MomentDerivatives) {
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
    let v = vinfab(0.0, 0.0);
    (
        force_derivatives(&s.totals, &v, &rates, refs),
        moment_derivatives(&s.totals, &v, &rates, 0.0, -1.0, refs),
    )
}

fn close(a: f64, b: f64, scale: f64) -> bool {
    (a - b).abs() <= 1e-12 * scale
}

#[test]
fn axisymmetric_body_yaw_equals_pitch() {
    let dir = work_dir();
    for nodes in [24, 48, 96] {
        for x_r in [0.0, 3.0, 5.0, 7.0] {
            let (f, m) = derivatives(&dir, x_r, nodes);
            let force = f.cl.q.abs();
            let moment = m.cm.q.abs().max(m.cm.alpha.abs());
            assert!(
                force > 20.0 && m.cm.alpha > 10.0,
                "{nodes} {x_r}: no body load"
            );
            assert!(
                close(f.cy.r, f.cl.q, force),
                "{nodes} {x_r}: CY_r {} CL_q {}",
                f.cy.r,
                f.cl.q
            );
            assert!(
                close(m.cn.r, m.cm.q, moment),
                "{nodes} {x_r}: Cn_r {} Cm_q {}",
                m.cn.r,
                m.cm.q
            );
            assert!(
                close(m.cn.beta, -m.cm.alpha, moment),
                "{nodes} {x_r}: Cn_beta {} Cm_alpha {}",
                m.cn.beta,
                m.cm.alpha
            );
            for (name, x) in [
                ("CY_beta", f.cy.beta),
                ("CL_alpha", f.cl.alpha),
                ("CY_p", f.cy.p),
            ] {
                assert!(x.abs() < 1e-12 * force, "{nodes} {x_r}: {name} {x}");
            }
            for (name, x) in [
                ("Cl_p", m.cl.p),
                ("Cl_beta", m.cl.beta),
                ("Cl_r", m.cl.r),
                ("Cl_q", m.cl.q),
                ("Cn_p", m.cn.p),
                ("Cm_r", m.cm.r),
            ] {
                assert!(x.abs() < 1e-12 * moment, "{nodes} {x_r}: {name} {x}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
