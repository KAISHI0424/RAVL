//! T2020: the sample bodies' own Cm_α, CL_α and Cn_β at Mach 0 to 0.7.
//!
//! Slender-body theory (Ward, *Linearized Theory of Steady High-Speed
//! Flow*, chapter 9; Ashley and Landahl, *Aerodynamics of Wings and
//! Bodies*, chapter 6) solves the crossflow near a slender body as 2D
//! incompressible flow at any Mach number: the normal force `2 S_b α`
//! and Munk's moment `2 Vol α` do not depend on Mach at first order.
//!
//! AVL applies Prandtl-Glauert to the bodies as to the surfaces: SRDSET
//! and BDFORC stretch the body's x by `1/β` (`DRL(1)/BETM`,
//! `UREL(1)/BETM`, `β = √(1 − M²)`) and keep its radius. The body's
//! derivatives (BDFORC's unit sensitivities, `BodyForce.u`, at α = β =
//! 0) then grow as `1/β`.
//!
//! Findings:
//! - AVL's body Cm_α, CL_α and Cn_β are `1/β` times their Mach-0 values:
//!   4.8%, 15.5% and 40.0% larger at Mach 0.3, 0.5 and 0.7. Yaw follows
//!   `1/β` to 1e-6 on bd, supra and sub, pitch on bd and sub; supra's
//!   pitch is 3e-5 off, because its body axis bends in z and the x
//!   stretch changes the bent segments' slopes.
//! - Slender-body theory has no such growth, so at Mach 0.7 AVL's body
//!   moment is 40% above it. For a wing the `1/β` lift growth is right
//!   (Göthert, T149); for a slender body it is not. Logged as AVL
//!   behaviour.

use ravl_aero::{OperatingPoint, solve};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::avl::parse_avl;

const MACHS: [f64; 4] = [0.0, 0.3, 0.5, 0.7];

/// Body `(Cm_α, CL_α, Cn_β)` per radian at each of [`MACHS`].
fn derivs(case: &str) -> Vec<[f64; 3]> {
    let path = ravl_testdata::sample_path(&format!("{case}.avl"));
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, path.parent().unwrap(), false).unwrap();
    MACHS
        .iter()
        .map(|&mach| {
            let op = OperatingPoint {
                alpha: 0.0,
                beta: 0.0,
                wrot: Vec3::ZERO,
                delcon: vec![0.0; mesh.n_controls],
                mach,
                xyz_ref: f.header.xyz_ref,
                cdref: 0.0,
            };
            let s = solve(&f, &mesh, &op, &vec![0.0; mesh.n_designs]).unwrap();
            // Unit w is α per radian at α = 0; unit v is −β (AVL's
            // VINF = (cos α cos β, −sin β, sin α cos β)).
            let sum =
                |g: &dyn Fn(&ravl_aero::BodyForce) -> f64| s.bodies.iter().map(g).sum::<f64>();
            [
                sum(&|b| b.u[2].cm.y),
                sum(&|b| b.u[2].cl),
                sum(&|b| b.u[1].cm.z),
            ]
        })
        .collect()
}

fn check(case: &str, with_lift: bool, pitch_tol: f64) {
    let d = derivs(case);
    for (k, &mach) in MACHS.iter().enumerate().skip(1) {
        let inv_beta = 1.0 / (1.0 - mach * mach).sqrt();
        let r: Vec<f64> = (0..3).map(|j| d[k][j] / d[0][j]).collect();
        println!(
            "{case} M {mach}: Cm_a {:.6e} ratio {:.7}, CL_a ratio {:.7}, Cn_b ratio {:.7}, 1/beta {inv_beta:.7}",
            d[k][0], r[0], r[1], r[2]
        );
        assert!(
            (r[0] / inv_beta - 1.0).abs() < pitch_tol,
            "{case} {mach}: {}",
            r[0]
        );
        assert!(
            (r[2] / inv_beta - 1.0).abs() < 1e-6,
            "{case} {mach}: {}",
            r[2]
        );
        if with_lift {
            assert!(
                (r[1] / inv_beta - 1.0).abs() < pitch_tol,
                "{case} {mach}: {}",
                r[1]
            );
        }
    }
    // Munk's sign, and the Mach-0 values of T2015/T2016.
    assert!(d[0][0] > 0.0 && d[0][2] < 0.0, "{case}");
}

#[test]
fn bd() {
    check("bd", true, 1e-6);
}

#[test]
fn supra() {
    check("supra", true, 1e-4);
}

#[test]
fn sub_closed_body() {
    // The closed body carries no lift to compare.
    check("sub", false, 1e-6);
}
