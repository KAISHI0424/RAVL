//! T319: SFFORC's strip sums `CFSTRP` and `CMSTRP` (body axes, moments about
//! `XYZREF`, normalized by strip area and chord) at the solver dumps'
//! flight state (`FSTRIP` rows of `reference/outputs/<case>/solver.txt`).
//!
//! - From VOLAR's own pipeline: every strip of the six samples equals AVL's
//!   to 1e-10 of each array's largest value.
//! - From AVL's own circulation and bound-leg velocities (`GAMS`, `VEL`
//!   rows, every vortex) on the samples without bodies: bit for bit.
//! - With vortices moved off the chord line, the quarter-chord moment is
//!   `sum (rv - rc4) x dCF / CR` (to round-off).
//! - Moving `XYZREF` moves the moments as `r x CF / CR` (to round-off), and
//!   the quarter-chord moment does not change.

use volar_aero::{
    Flow, StripForce, VortexState, body_velocities, control_unit_solutions, core_size,
    design_unit_solutions, gamsum, image_planes, normalwash_aic, prandtl_glauert, source_core,
    strip_force, strip_forces, unit_solutions, velocity_matrices, velsum, vortex_force,
    vortex_forces,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{SOLVER_CASES, SolverDump, reference_solver, runs_dir};

fn load(case: &str) -> (volar_io::avl::AvlFile, Mesh) {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{case}: {e}"));
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{case}: {e}"));
    (file, mesh)
}

fn v3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

fn parts(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

fn flow_of(d: &SolverDump) -> Flow {
    let st = d.state.unwrap();
    Flow {
        vinf: v3(st.vinf),
        wrot: v3(st.wrot),
    }
}

/// A named strip array: VOLAR's field and the dump's.
type Group = (
    &'static str,
    fn(&StripForce) -> Vec3,
    fn(&volar_testdata::ForceRow) -> [f64; 3],
);

/// VOLAR's strips against the dump's FSTRIP rows: `tol` of each array's
/// peak, or bit for bit when `tol` is `None`.
fn compare(case: &str, ours: &[StripForce], d: &SolverDump, tol: Option<f64>) {
    assert_eq!(ours.len(), d.strip_forces.len(), "{case}: strips");
    let groups: [Group; 2] = [("CF", |s| s.cf, |r| r.cf), ("CM", |s| s.cm, |r| r.cm)];
    for (what, ours_of, avl_of) in groups {
        let peak = d
            .strip_forces
            .iter()
            .flat_map(avl_of)
            .fold(0.0f64, |a, x| a.max(x.abs()));
        assert!(peak > 0.0, "{case}: {what}");
        for (j, (s, r)) in ours.iter().zip(&d.strip_forces).enumerate() {
            for (k, (g, w)) in parts(ours_of(s)).iter().zip(avl_of(r)).enumerate() {
                let ok = match tol {
                    Some(t) => (g - w).abs() <= t * peak,
                    None => g.to_bits() == w.to_bits(),
                };
                assert!(ok, "{case}: strip {} {what}({k}): {g:e} vs {w:e}", j + 1);
            }
        }
    }
}

#[test]
fn strip_sums_at_a_flight_state_are_avls() {
    let mut strips = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let flow = flow_of(&d);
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
        let s = strip_forces(&m, &f, r);
        compare(case, &s, &d, Some(1e-10));
        strips += s.len();
    }
    assert_eq!(strips, 41 + 56 + 83 + 137 + 16 + 88);
}

/// Vortex forces from AVL's own GAM and WV (no sensitivities).
fn avl_vortex_forces(d: &SolverDump, m: &Mesh, xyzref: [f64; 3]) -> Vec<volar_aero::VortexForce> {
    let flow = flow_of(d);
    let mut out = Vec::new();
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
            out.push(vortex_force(&m.vortices[i], s.width, &flow, xyzref, &st));
        }
    }
    out
}

#[test]
fn from_avls_own_circulation_and_velocities_it_is_bit_for_bit() {
    let mut strips = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        if d.nbody > 0 {
            continue;
        }
        let (file, m) = load(case);
        let r = file.header.xyz_ref;
        let f = avl_vortex_forces(&d, &m, r);
        let s = strip_forces(&m, &f, r);
        compare(case, &s, &d, volar_testdata::exact_match_tol());
        strips += s.len();
    }
    // vanilla, plane, b737, testdes.
    assert_eq!(strips, 41 + 56 + 137 + 16);
}

#[test]
fn moments_move_with_the_reference_point() {
    let d = reference_solver("vanilla").unwrap();
    let (file, m) = load("vanilla");
    let r0 = file.header.xyz_ref;
    let f = avl_vortex_forces(&d, &m, r0);
    let r1 = [r0[0] + 0.7, r0[1] - 1.3, r0[2] + 0.4];
    for s in &m.strips {
        let k = s.first_vortex..s.first_vortex + s.n_vortices;
        let a = strip_force(s, &m.vortices[k.clone()], &f[k.clone()], r0);
        let b = strip_force(s, &m.vortices[k.clone()], &f[k], r1);
        assert_eq!(a.cf, b.cf);
        assert_eq!(a.cm_c4, b.cm_c4);
        // M1 = M0 + (r0 - r1) x CF / CR.
        let dr = Vec3::new(r0[0] - r1[0], r0[1] - r1[1], r0[2] - r1[2]);
        let t = Vec3::new(
            dr.y * a.cf.z - dr.z * a.cf.y,
            dr.z * a.cf.x - dr.x * a.cf.z,
            dr.x * a.cf.y - dr.y * a.cf.x,
        );
        let size = a.cm.x.abs()
            + a.cm.y.abs()
            + a.cm.z.abs()
            + (t.x.abs() + t.y.abs() + t.z.abs()) / s.chord;
        for (got, want) in [
            (b.cm.x, a.cm.x + t.x / s.chord),
            (b.cm.y, a.cm.y + t.y / s.chord),
            (b.cm.z, a.cm.z + t.z / s.chord),
        ] {
            assert!((got - want).abs() <= 1e-13 * size, "{got:e} vs {want:e}");
        }
    }
}

/// The sample meshes put every vortex at its strip's `y` and `z`, so the
/// `x` moment about the quarter chord and the `y`/`z` lever arms never
/// show in the dumps. Move the vortices off the chord line and check the
/// quarter-chord moment against `sum (rv - rc4) x dCF / CR` written out
/// independently.
#[test]
fn quarter_chord_moment_is_the_sum_of_r_cross_force() {
    let d = reference_solver("b737").unwrap();
    let (file, m) = load("b737");
    let r0 = file.header.xyz_ref;
    let f = avl_vortex_forces(&d, &m, r0);
    let mut checked = 0;
    for (n, s) in m.strips.iter().enumerate() {
        let k = s.first_vortex..s.first_vortex + s.n_vortices;
        let mut vs = m.vortices[k.clone()].to_vec();
        for (i, v) in vs.iter_mut().enumerate() {
            let t = (n * 7 + i * 3) as f64;
            v.center.y += 0.01 * s.chord * (0.3 + (t * 0.37).sin());
            v.center.z -= 0.02 * s.chord * (0.2 + (t * 0.91).cos());
        }
        let got = strip_force(s, &vs, &f[k.clone()], r0);
        let sr = s.chord * s.width;
        let c4 = [s.le.x + s.chord / 4.0, s.le.y, s.le.z];
        let mut want = [0.0f64; 3];
        let mut size = 0.0f64;
        for (v, fv) in vs.iter().zip(&f[k]) {
            let r = [v.center.x - c4[0], v.center.y - c4[1], v.center.z - c4[2]];
            let g = [fv.force.x / sr, fv.force.y / sr, fv.force.z / sr];
            let m = [
                r[1] * g[2] - r[2] * g[1],
                r[2] * g[0] - r[0] * g[2],
                r[0] * g[1] - r[1] * g[0],
            ];
            for a in 0..3 {
                want[a] += m[a] / s.chord;
                size += (r[0].abs() + r[1].abs() + r[2].abs())
                    * (g[0].abs() + g[1].abs() + g[2].abs())
                    / s.chord;
            }
        }
        assert!(size > 0.0);
        for (a, w) in want.iter().enumerate() {
            let g = parts(got.cm_c4)[a];
            assert!(
                (g - w).abs() <= 1e-13 * size,
                "strip {}: cm_c4({a}) {g:e} vs {w:e}",
                n + 1
            );
        }
        // The x moment really is exercised.
        if got.cm_c4.x.abs() > 1e-6 * size {
            checked += 1;
        }
    }
    assert!(
        checked > m.strips.len() / 2,
        "{checked} strips with an x moment"
    );
}
