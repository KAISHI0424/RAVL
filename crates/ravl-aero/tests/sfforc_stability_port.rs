//! T320: SFFORC's stability-axis strip coefficients `CDSTRP`, `CYSTRP`,
//! `CLSTRP` (and their alpha derivatives at fixed body-axis force) at the
//! solver dumps' flight state (`FSTRIP` rows of
//! `reference/outputs/<case>/solver.txt`).
//!
//! - From RAVL's own pipeline: every strip of the six samples equals AVL's
//!   to 1e-10 of each array's largest value.
//! - From AVL's own body-axis `CFSTRP`: bit for bit on Linux (sin and cos
//!   come from the same libm), to 1e-15 of the force's size elsewhere.
//! - From AVL's own circulation and velocities without bodies, the whole
//!   chain (vortex forces, strip sums, rotation) is bit for bit on Linux.
//! - The alpha derivatives equal central differences; the rotation keeps
//!   the x-z force's length; alpha 0 and 90 degrees swap axes exactly.

use proptest::prelude::*;
use ravl_aero::{
    Flow, StabilityForce, VortexState, body_velocities, control_unit_solutions, core_size,
    design_unit_solutions, gamsum, image_planes, normalwash_aic, prandtl_glauert, source_core,
    stability_force, strip_forces, unit_solutions, velocity_matrices, velsum, vortex_force,
    vortex_forces,
};
use ravl_geom::Vec3;
use ravl_geom::input::load_avl_bytes;
use ravl_geom::mesh::Mesh;
use ravl_testdata::{ForceRow, SOLVER_CASES, SolverDump, reference_solver, runs_dir};

fn load(case: &str) -> (ravl_io::avl::AvlFile, Mesh) {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = ravl_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{case}: {e}"));
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{case}: {e}"));
    (file, mesh)
}

fn v3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

fn flow_of(d: &SolverDump) -> Flow {
    let st = d.state.unwrap();
    Flow {
        vinf: v3(st.vinf),
        wrot: v3(st.wrot),
    }
}

/// A named stability-axis value: RAVL's and the dump's.
type Pick = (
    &'static str,
    fn(&StabilityForce) -> f64,
    fn(&ForceRow) -> f64,
);
const PICKS: [Pick; 3] = [
    ("CD", |s| s.cd, |r| r.cd),
    ("CY", |s| s.cy, |r| r.cy),
    ("CL", |s| s.cl, |r| r.cl),
];

/// `tol` of each array's peak, or bit for bit when `tol` is `None`.
fn compare(case: &str, ours: &[StabilityForce], d: &SolverDump, tol: Option<f64>) {
    assert_eq!(ours.len(), d.strip_forces.len(), "{case}: strips");
    for (what, ours_of, avl_of) in PICKS {
        let peak = d
            .strip_forces
            .iter()
            .map(avl_of)
            .fold(0.0f64, |a, x| a.max(x.abs()));
        assert!(peak > 0.0, "{case}: {what}");
        for (j, (s, r)) in ours.iter().zip(&d.strip_forces).enumerate() {
            let (g, w) = (ours_of(s), avl_of(r));
            let ok = match tol {
                Some(t) => (g - w).abs() <= t * peak,
                None => g.to_bits() == w.to_bits(),
            };
            assert!(ok, "{case}: strip {} {what}: {g:e} vs {w:e}", j + 1);
        }
    }
}

#[test]
fn strip_stability_forces_at_a_flight_state_are_avls() {
    let mut strips = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let flow = flow_of(&d);
        let alpha = d.state.unwrap().alpha;
        let (file, m) = load(case);
        let beta = prandtl_glauert(file.header.mach).unwrap();
        let planes = image_planes(&file.header);
        let core = core_size(&file.header);
        let aic = normalwash_aic(&m, beta, &planes, &core);
        let r = file.header.xyz_ref;
        let bv = body_velocities(&m, beta, &planes, source_core(&file.header), v3(r));
        let bodies = (d.nbody > 0).then_some(&bv);
        let wc = bodies.map(|b| b.at_control.as_slice());
        let g0 = unit_solutions(&m, &aic, r, wc).unwrap();
        let gd = control_unit_solutions(&m, &aic, r, wc).unwrap();
        let gg = design_unit_solutions(&m, &aic, r, wc).unwrap();
        let circ = gamsum(&g0, &gd, &gg, &d.delcon, &d.deldes, &flow);
        let mats = velocity_matrices(&m, beta, &planes, &core);
        let vel = velsum(&mats, &circ, bodies, &flow);
        let f = vortex_forces(&m, &circ, &vel, &flow, r);
        let s: Vec<_> = strip_forces(&m, &f, r)
            .iter()
            .map(|s| stability_force(s.cf, alpha))
            .collect();
        compare(case, &s, &d, Some(1e-10));
        strips += s.len();
    }
    assert_eq!(strips, 41 + 56 + 83 + 137 + 16 + 88);
}

#[test]
fn from_avls_own_body_axis_force_it_is_avls_rotation() {
    let mut strips = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let alpha = d.state.unwrap().alpha;
        for (j, r) in d.strip_forces.iter().enumerate() {
            let s = stability_force(v3(r.cf), alpha);
            let size = r.cf[0].abs() + r.cf[2].abs();
            for (what, ours_of, avl_of) in PICKS {
                let (g, w) = (ours_of(&s), avl_of(r));
                let ok = if cfg!(target_os = "linux") {
                    g.to_bits() == w.to_bits()
                } else {
                    (g - w).abs() <= 1e-15 * size
                };
                assert!(ok, "{case}: strip {} {what}: {g:e} vs {w:e}", j + 1);
            }
            strips += 1;
        }
    }
    assert_eq!(strips, 41 + 56 + 83 + 137 + 16 + 88);
}

#[test]
fn from_avls_own_circulation_the_chain_is_bit_for_bit_on_linux() {
    let mut strips = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        if d.nbody > 0 {
            continue;
        }
        let flow = flow_of(&d);
        let alpha = d.state.unwrap().alpha;
        let (file, m) = load(case);
        let r = file.header.xyz_ref;
        let mut f = Vec::new();
        for s in &m.strips {
            for i in s.first_vortex..s.first_vortex + s.n_vortices {
                let st = VortexState {
                    gam: d.gam_state[i].0,
                    gam_u: [0.0; 6],
                    gam_d: &[],
                    gam_g: &[],
                    induced: v3(d.vel[i].1),
                    induced_u: [Vec3::ZERO; 6],
                    induced_d: &[],
                    induced_g: &[],
                };
                f.push(vortex_force(&m.vortices[i], s.width, &flow, r, &st));
            }
        }
        let s: Vec<_> = strip_forces(&m, &f, r)
            .iter()
            .map(|s| stability_force(s.cf, alpha))
            .collect();
        let tol = if cfg!(target_os = "linux") {
            None
        } else {
            Some(1e-15)
        };
        compare(case, &s, &d, tol);
        strips += s.len();
    }
    // vanilla, plane, b737, testdes.
    assert_eq!(strips, 41 + 56 + 137 + 16);
}

/// Central difference of a rotation at fixed force, step 1e-5 rad: the
/// error is about h^2/6 = 2e-11 of the force's size.
#[test]
fn alpha_derivatives_are_central_differences() {
    let mut n = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let alpha = d.state.unwrap().alpha;
        for r in &d.strip_forces {
            let cf = v3(r.cf);
            let size = cf.x.abs() + cf.z.abs();
            let h = 1e-5;
            let p = stability_force(cf, alpha + h);
            let q = stability_force(cf, alpha - h);
            let s = stability_force(cf, alpha);
            let fd_d = (p.cd - q.cd) / (2.0 * h);
            let fd_l = (p.cl - q.cl) / (2.0 * h);
            assert!(
                (s.cd_a - fd_d).abs() <= 1e-9 * size,
                "{case}: {} vs {fd_d}",
                s.cd_a
            );
            assert!(
                (s.cl_a - fd_l).abs() <= 1e-9 * size,
                "{case}: {} vs {fd_l}",
                s.cl_a
            );
            assert_eq!(s.cy_a, 0.0);
            assert_eq!(p.cy.to_bits(), cf.y.to_bits());
            n += 1;
        }
    }
    assert_eq!(n, 41 + 56 + 83 + 137 + 16 + 88);
}

#[test]
fn zero_and_right_angles_swap_axes_exactly() {
    let cf = Vec3::new(0.0123, -0.456, 0.789);
    let s = stability_force(cf, 0.0);
    assert_eq!((s.cd, s.cy, s.cl), (cf.x, cf.y, cf.z));
    assert_eq!((s.cd_a, s.cl_a), (cf.z, -cf.x));
    // At 90 degrees cos is 6.1e-17, not zero: drag is the z force, lift
    // minus the x force, to that size.
    let s = stability_force(cf, std::f64::consts::FRAC_PI_2);
    assert!((s.cd - cf.z).abs() <= 1e-16 && (s.cl + cf.x).abs() <= 1e-16);
}

proptest! {
    /// The rotation keeps the x-z force's length, keeps the side force,
    /// and `alpha + pi` reverses drag and lift.
    #[test]
    fn rotation_keeps_length(
        x in -10.0f64..10.0, y in -10.0f64..10.0, z in -10.0f64..10.0,
        alpha in -3.2f64..3.2,
    ) {
        let cf = Vec3::new(x, y, z);
        let s = stability_force(cf, alpha);
        let len = x.hypot(z);
        prop_assert!((s.cd.hypot(s.cl) - len).abs() <= 4.0 * f64::EPSILON * (1.0 + len));
        prop_assert_eq!(s.cy.to_bits(), y.to_bits());
        // The derivatives are the force rotated a further 90 degrees.
        prop_assert!((s.cd_a - s.cl).abs() == 0.0);
        prop_assert!((s.cl_a + s.cd).abs() <= 4.0 * f64::EPSILON * (1.0 + len));
        let r = stability_force(cf, alpha + std::f64::consts::PI);
        prop_assert!((r.cd + s.cd).abs() <= 8.0 * f64::EPSILON * (1.0 + len));
        prop_assert!((r.cl + s.cl).abs() <= 8.0 * f64::EPSILON * (1.0 + len));
    }
}
