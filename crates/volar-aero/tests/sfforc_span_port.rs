//! T322: SFFORC's strip-local loading (`CNC`, `CL_LSTRP`, `CD_LSTRP`,
//! `CMC4_LSTRP`, `CA_LSTRP`, `CN_LSTRP`, `CLT_LSTRP`, `CLA_LSTRP`,
//! `CMLE_LSTRP`) at the solver dumps' flight state (`FSPAN` rows of
//! `reference/outputs/<case>/solver.txt`).
//!
//! - From VOLAR's own pipeline: every strip of the six samples equals AVL's
//!   to 1e-10 of each array's largest value.
//! - From AVL's own circulation and bound-leg velocities without bodies:
//!   bit for bit, except `CA` and `CN` off Linux (sin and cos of the
//!   incidence come from libm there: 1e-15 of the force).
//! - Invariants: the incidence rotation keeps the axial-normal force's
//!   length, `CLA * |Veff|^2 = CL`, a `YDUPLICATE` image reverses `CMLE`,
//!   and lift is normal to the unit freestream.

use volar_aero::{
    Flow, StripForce, StripLocal, VortexState, body_velocities, control_unit_solutions, core_size,
    design_unit_solutions, gamsum, image_planes, normalwash_aic, prandtl_glauert, source_core,
    strip_forces, strip_local, strips_local, unit_solutions, velocity_matrices, velsum,
    vortex_force, vortex_forces,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{SOLVER_CASES, SolverDump, SpanRow, reference_solver, runs_dir};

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

fn flow_of(d: &SolverDump) -> Flow {
    let st = d.state.unwrap();
    Flow {
        vinf: v3(st.vinf),
        wrot: v3(st.wrot),
    }
}

/// One strip's values in the dump's order.
fn ours(f: &StripForce, l: &StripLocal) -> [f64; 9] {
    [
        f.cnc, l.cl, l.cd, l.cm_c4, l.ca, l.cn, l.cl_perp, l.cl_local, l.cm_le,
    ]
}

fn avl(r: &SpanRow) -> [f64; 9] {
    [
        r.cnc, r.cl, r.cd, r.cm_c4, r.ca, r.cn, r.cl_perp, r.cl_local, r.cm_le,
    ]
}

const NAMES: [&str; 9] = [
    "CNC",
    "CL_LSTRP",
    "CD_LSTRP",
    "CMC4_LSTRP",
    "CA_LSTRP",
    "CN_LSTRP",
    "CLT_LSTRP",
    "CLA_LSTRP",
    "CMLE_LSTRP",
];

#[test]
fn strip_local_loading_at_a_flight_state_is_avls() {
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
        let l = strips_local(&m, &s, &flow, r);
        assert_eq!(l.len(), d.strip_span.len(), "{case}: strips");
        for (k, name) in NAMES.iter().enumerate() {
            let peak = d
                .strip_span
                .iter()
                .map(|r| avl(r)[k].abs())
                .fold(0.0f64, f64::max);
            assert!(peak > 0.0, "{case}: {name}");
            for (j, ((sf, sl), row)) in s.iter().zip(&l).zip(&d.strip_span).enumerate() {
                let (g, w) = (ours(sf, sl)[k], avl(row)[k]);
                assert!(
                    (g - w).abs() <= 1e-10 * peak,
                    "{case}: strip {} {name}: {g:e} vs {w:e}",
                    j + 1
                );
            }
        }
        strips += l.len();
    }
    assert_eq!(strips, 41 + 56 + 83 + 137 + 16 + 88);
}

#[test]
fn from_avls_own_circulation_and_velocities_it_is_bit_for_bit() {
    let mut strips = 0;
    let mut reflected = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        if d.nbody > 0 {
            continue;
        }
        let flow = flow_of(&d);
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
        let s = strip_forces(&m, &f, r);
        let l = strips_local(&m, &s, &flow, r);
        // Each quantity's peak over the case's strips.
        let peak: [f64; 9] = std::array::from_fn(|k| {
            d.strip_span
                .iter()
                .map(|row| avl(row)[k].abs())
                .fold(0.0f64, f64::max)
        });
        for (j, ((sf, sl), row)) in s.iter().zip(&l).zip(&d.strip_span).enumerate() {
            let (g, w) = (ours(sf, sl), avl(row));
            for (k, name) in NAMES.iter().enumerate() {
                let ok = match volar_testdata::exact_match_tol() {
                    None => g[k].to_bits() == w[k].to_bits(),
                    Some(t) => (g[k] - w[k]).abs() <= t * peak[k],
                };
                assert!(
                    ok,
                    "{case}: strip {} {name}: {:e} vs {:e}",
                    j + 1,
                    g[k],
                    w[k]
                );
            }
            if m.surfaces[m.strips[j].surface].reflected {
                reflected += 1;
            }
            strips += 1;
        }
    }
    // vanilla, plane, b737, testdes; images on all but testdes.
    assert_eq!(strips, 41 + 56 + 137 + 16);
    assert_eq!(reflected, 99);
}

#[test]
fn local_loading_invariants() {
    let mut n = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let flow = flow_of(&d);
        let (file, m) = load(case);
        let r = file.header.xyz_ref;
        // AVL's own strip sums with a made-up quarter-chord moment: the
        // checks are about the local frame, not the sums.
        for (j, (s, row)) in m.strips.iter().zip(&d.strip_forces).enumerate() {
            let f = StripForce {
                cf: v3(row.cf),
                cm_c4: Vec3::new(0.01 * j as f64, -0.02, 0.03),
                cm: v3(row.cm),
                cnc: 0.0,
            };
            let refl = m.surfaces[s.surface].reflected;
            let a = strip_local(s, refl, &f, &flow, r);
            let b = strip_local(s, !refl, &f, &flow, r);
            assert_eq!(a.cm_le.to_bits(), (-b.cm_le).to_bits(), "{case}: {j}");
            assert_eq!((a.cl, a.cd, a.ca, a.cn), (b.cl, b.cd, b.ca, b.cn));
            let (ensy, ensz) = (s.trefftz_normal_y, s.trefftz_normal_z);
            let cnrm0 = ensy * f.cf.y + ensz * f.cf.z;
            let len = f.cf.x.hypot(cnrm0);
            assert!(
                (a.ca.hypot(a.cn) - len).abs() <= 4.0 * f64::EPSILON * len,
                "{case}: {j}"
            );
            // CLA * |Veff|^2 = CL (and CLT likewise with Vperp).
            let p = s.reference_point;
            let rr = Vec3::new(p.x - r[0], p.y - r[1], p.z - r[2]);
            let w = flow.wrot;
            let veff = Vec3::new(
                flow.vinf.x + rr.y * w.z - rr.z * w.y,
                flow.vinf.y + rr.z * w.x - rr.x * w.z,
                flow.vinf.z + rr.x * w.y - rr.y * w.x,
            );
            let vsq = veff.x * veff.x + veff.y * veff.y + veff.z * veff.z;
            assert!((a.cl_local * vsq - a.cl).abs() <= 4.0 * f64::EPSILON * a.cl.abs());
            // |CL| + |CD| bound the force in the x-z-ish plane: the lift
            // and drag directions are orthonormal (VINF is a unit vector).
            let v = flow.vinf;
            assert!((v.x * v.x + v.y * v.y + v.z * v.z - 1.0).abs() <= 4.0 * f64::EPSILON);
            let cf2 = f.cf.x * f.cf.x + f.cf.y * f.cf.y + f.cf.z * f.cf.z;
            assert!(
                a.cl * a.cl + a.cd * a.cd <= cf2 * (1.0 + 1e-14),
                "{case}: {j}"
            );
            n += 1;
        }
        // A strip whose leading edge has no length has no LE moment.
        let mut s = m.strips[0].clone();
        s.le_right = s.le_left;
        let f = StripForce {
            cf: Vec3::new(1.0, 2.0, 3.0),
            cm_c4: Vec3::new(4.0, 5.0, 6.0),
            cm: Vec3::ZERO,
            cnc: 0.0,
        };
        assert_eq!(strip_local(&s, false, &f, &flow, r).cm_le, 0.0);
    }
    assert_eq!(n, 41 + 56 + 83 + 137 + 16 + 88);
}
