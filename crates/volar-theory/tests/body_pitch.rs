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

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::body_field::{bodies_only, body_derivatives};

fn check(case: &str, cm_tol: f64, munk: [f64; 2]) {
    let d = body_derivatives(case);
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

/// The bodies' forces are the same with and without the surfaces (the
/// shortcut `bodies_only` relies on it), at a state with α, β and rates.
#[test]
fn body_forces_ignore_the_surfaces() {
    let path = volar_testdata::sample_path("bd.avl");
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let full = parse_avl(&text).unwrap();
    let full_mesh = Mesh::from_avl(&full, path.parent().unwrap(), false).unwrap();
    let (bare, bare_mesh) = bodies_only("bd");
    let run = |f: &volar_io::avl::AvlFile, mesh: &Mesh| {
        let op = OperatingPoint {
            alpha: 0.07,
            beta: -0.03,
            wrot: Vec3::new(0.002, -0.004, 0.003),
            delcon: vec![0.0; mesh.n_controls],
            mach: 0.3,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        let s = solve(f, mesh, &op, &vec![0.0; mesh.n_designs]).unwrap();
        s.bodies
            .iter()
            .flat_map(|b| [b.cf.x, b.cf.y, b.cf.z, b.cm.x, b.cm.y, b.cm.z, b.u[4].cm.y])
            .collect::<Vec<f64>>()
    };
    let (a, b) = (run(&full, &full_mesh), run(&bare, &bare_mesh));
    let peak = a.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    for (x, y) in a.iter().zip(&b) {
        assert!((x - y).abs() <= 1e-14 * peak, "{x} vs {y}");
    }
}
