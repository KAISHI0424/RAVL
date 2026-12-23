//! T454: the Prandtl-Glauert-Göthert rule for rate derivatives, after
//! T439 (loads). A planar wing at Mach M against its copy with every x
//! stretched by 1/β at Mach 0 (β = √(1 − M²); reference point stretched,
//! header Sref/Cref/Bref the same): a twisted, tapered wing, unswept and
//! swept (tip 0.5 aft), at M 0.5 and 0.7, α = 0 and 4°.
//!
//! The rotation's normal velocity on a planar wing is `q (x − x_r) − p y`:
//! the pitch part stretches with x, the roll part does not. So the
//! stretched wing at `q_s = β q` has the same circulation, and:
//! - `CL_q = β CL_q,s`, `Cm_q = β² Cm_q,s` (the moment arms stretch too);
//! - `Cl_p = Cl_p,s` and `CY_p = β CY_p,s`;
//!
//! all to round-off (1e-12) at α = 0. At α = 4° they hold with body-axis
//! rates, except `Cl_p` (stability-axis moment): the stability axes mix in
//! the body yaw, see below; it is within 3e-4.
//!
//! The yaw-rate derivatives break the rule: `Cl_r`, `Cn_r`, `CY_r` and
//! `Cn_p` are 0.05-21% off (`CY_r` up to 6x off, swept, M 0.7, α = 4°).
//! A yaw rate adds the in-plane velocities `u = r y` and
//! `v = −r (x − x_r)` that enter the Kutta-Joukowski force directly (on
//! swept bound legs too), not through the boundary condition, so they do
//! not transform with the stretch; and AVL's kernel divides the induced
//! u by β (T439). AVL applies Prandtl-Glauert to the perturbation field
//! only, as a compressible code should: no AVL defect, just the limit of
//! the transformation.

use std::path::Path;

use volar_aero::{
    ForceDerivatives, MomentDerivatives, OperatingPoint, force_derivatives, moment_derivatives,
    references, solve, stability_rates, vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

/// Twisted, tapered wing (span 2, root chord 0.6 at 2°, tip chord 0.25
/// at −1°, tip `sweep` aft), every x times `xs`.
fn wing(xs: f64, sweep: f64) -> String {
    format!(
        "T\n0.0\n0 0 0.0\n1.7 0.425 2.0\n{} 0.0 0.0\nSURFACE\nWing\n8 1.0 12 1.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 {} 2.0\nSECTION\n{} 1.0 0.0 {} -1.0\n",
        0.3 * xs,
        0.6 * xs,
        sweep * xs,
        0.25 * xs
    )
}

/// Derivatives with body-axis rates (`body`) or stability-axis rates,
/// moments in stability axes.
fn derivatives(
    text: &str,
    mach: f64,
    alpha: f64,
    body: bool,
) -> (ForceDerivatives, MomentDerivatives) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, if body { 0.0 } else { alpha }, -1.0);
    let refs = references(&f.header);
    let v = vinfab(alpha, 0.0);
    (
        force_derivatives(&s.totals, &v, &rates, refs),
        moment_derivatives(&s.totals, &v, &rates, alpha, -1.0, refs),
    )
}

fn close(got: f64, want: f64, tol: f64, what: &str) {
    assert!(
        (got / want - 1.0).abs() < tol,
        "{what}: {got} against {want}"
    );
}

#[test]
fn goethert_rule_for_rate_derivatives() {
    for sweep in [0.0, 0.5] {
        for mach in [0.5, 0.7] {
            let b = (1.0f64 - mach * mach).sqrt();
            for deg in [0.0f64, 4.0] {
                let a = deg.to_radians();
                let what = |name: &str| format!("sweep {sweep} M {mach} α {deg}: {name}");
                let (f, m) = derivatives(&wing(1.0, sweep), mach, a, true);
                let (fs, ms) = derivatives(&wing(1.0 / b, sweep), 0.0, a, true);
                close(f.cl.q, b * fs.cl.q, 1e-12, &what("CL_q"));
                close(m.cm.q, b * b * ms.cm.q, 1e-12, &what("Cm_q"));
                close(f.cy.p, b * fs.cy.p, 1e-12, &what("CY_p"));
                let tol = if deg == 0.0 { 1e-12 } else { 3e-4 };
                close(m.cl.p, ms.cl.p, tol, &what("Cl_p"));
                // The yaw-rate derivatives do not follow the rule.
                let gap = |x: f64, y: f64| (x / y - 1.0).abs();
                assert!(gap(m.cn.r, ms.cn.r) > 2e-4, "{}", what("Cn_r"));
                assert!(gap(f.cy.r, fs.cy.r) > 0.07, "{}", what("CY_r"));
            }
        }
    }
}
