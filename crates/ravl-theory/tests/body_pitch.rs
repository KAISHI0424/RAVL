//! T2016: the sample bodies' own lift and pitching moment against
//! slender-body theory, as T2015 did in sideslip.
//!
//! Theory (Munk, NACA Report 184; Ashley and Landahl, *Aerodynamics of
//! Wings and Bodies*, chapter 6), per radian of angle of attack about
//! the reference point `x_ref`, for a body ending at a base of area
//! `S_b` at `x_b`:
//!
//! ```text
//! CL_α = 2 S_b / Sref
//! Cm_α = 2 [Vol − S_b (x_b − x_ref)] / (Sref Cref)
//! ```
//!
//! AVL's bodies (BDFORC, `Solution.bodies`) at β = 0 and α = ±2° by
//! central difference; pitch is `cm.y` (geometry and standard axes
//! agree in pitch).
//!
//! Findings:
//! - Cm_α matches within 0.5% (bd), 0.18% (supra) and 0.12% (sub), and
//!   CL_α within 0.15%. The pods' axes sit 1.4 to 1.75 below the
//!   reference point, which slender-body theory says does not matter at
//!   first order, and AVL agrees.
//! - Pitch and yaw are the same body physics: `Cm_α Cref = −Cn_β Bref`
//!   to 1e-6 on bd and sub and 7e-5 on supra, whose body axis is not
//!   straight (its nodes' z spans 0.06, so pitch and yaw see slightly
//!   different bodies); `CL_α = −CY_β` within 0.06%.

use std::f64::consts::PI;

use ravl_aero::{OperatingPoint, solve};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::avl::parse_avl;

struct Derivs {
    /// AVL's body Cm_α, CL_α, Cn_β and CY_β, per radian.
    cm: f64,
    cl: f64,
    cn: f64,
    cy: f64,
    /// Slender-body theory with the base, and Munk's couple alone.
    cm_sbt: f64,
    cl_sbt: f64,
    munk: f64,
    /// Cref over Bref.
    c_over_b: f64,
}

fn body_derivs(case: &str) -> Derivs {
    let path = ravl_testdata::sample_path(&format!("{case}.avl"));
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, path.parent().unwrap(), false).unwrap();
    assert!(!mesh.bodies.is_empty(), "{case}");
    // (Cm, CL, Cn, CY) of the bodies.
    let at = |alpha: f64, beta: f64| {
        let op = OperatingPoint {
            alpha,
            beta,
            wrot: Vec3::ZERO,
            delcon: vec![0.0; mesh.n_controls],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        let s = solve(&f, &mesh, &op, &vec![0.0; mesh.n_designs]).unwrap();
        let sum = |g: fn(&ravl_aero::BodyForce) -> f64| s.bodies.iter().map(g).sum::<f64>();
        [
            sum(|b| b.cm.y),
            sum(|b| b.cl),
            sum(|b| -b.cm.z),
            sum(|b| b.cy),
        ]
    };
    let h = 2f64.to_radians();
    let (ap, am) = (at(h, 0.0), at(-h, 0.0));
    let (bp, bm) = (at(0.0, h), at(0.0, -h));
    let (sref, cref) = (f.header.sref_used(), f.header.cref);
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
        cm: (ap[0] - am[0]) / (2.0 * h),
        cl: (ap[1] - am[1]) / (2.0 * h),
        cn: (bp[2] - bm[2]) / (2.0 * h),
        cy: (bp[3] - bm[3]) / (2.0 * h),
        cm_sbt: 2.0 * moment / (sref * cref),
        cl_sbt: 2.0 * base / sref,
        munk: 2.0 * vol / (sref * cref),
        c_over_b: cref / f.header.bref,
    }
}

fn check(case: &str, cm_tol: f64, munk: [f64; 2]) {
    let d = body_derivs(case);
    let (rm, rmunk) = (d.cm / d.cm_sbt, d.cm / d.munk);
    let pitch_yaw = d.cm * d.c_over_b / -d.cn;
    println!(
        "{case}: Cm_a {:.5e} (theory {:.5e}, ratio {rm:.5}; Munk alone ratio {rmunk:.4}), \
         CL_a {:.5e} (theory {:.5e}); Cm_a Cref / (-Cn_b Bref) {pitch_yaw:.6}, CL_a / -CY_b {:.6}",
        d.cm,
        d.cm_sbt,
        d.cl,
        d.cl_sbt,
        d.cl / -d.cy
    );
    assert!(d.cm > 0.0, "{case}: Munk's sign");
    assert!((rm - 1.0).abs() < cm_tol, "{case}: {rm}");
    assert!((munk[0]..munk[1]).contains(&rmunk), "{case}: {rmunk}");
    assert!((pitch_yaw - 1.0).abs() < 1e-4, "{case}: {pitch_yaw}");
    if d.cl_sbt.abs() < 1e-12 {
        assert!(d.cl.abs() < 1e-7 * d.cm.abs(), "{case}: {}", d.cl);
    } else {
        let r = d.cl / d.cl_sbt;
        assert!((r - 1.0).abs() < 0.002, "{case}: {r}");
        assert!((d.cl / -d.cy - 1.0).abs() < 0.001, "{case}");
    }
}

#[test]
fn bd() {
    check("bd", 0.006, [0.94, 0.95]);
}

#[test]
fn supra() {
    check("supra", 0.003, [0.87, 0.88]);
}

#[test]
fn sub_closed_body() {
    check("sub", 0.0015, [1.0005, 1.0015]);
}
