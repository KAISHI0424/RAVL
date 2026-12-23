//! T357: SFFORC's surface-local loads `CF_LSRF`, `CM_LSRF` (referred to
//! each surface's area and mean chord, moments about its root LE point)
//! and `CL_LSRF`, `CD_LSRF` along the surface's own lift direction (from
//! the average strip normal `ENAVE`), against the `FSURFL` rows of
//! `reference/outputs/<case>/solver.txt`.
//!
//! - From VOLAR's own pipeline: every surface of the six samples equals
//!   AVL's to 1e-10 of each array's largest value.
//! - From AVL's own circulation and bound-leg velocities without bodies:
//!   bit for bit on every system (only sqrt on the way).
//! - The lift direction is a unit vector normal to `VINF` and to the
//!   surface's spanwise vector; the average normal is a unit vector.

use volar_aero::{
    Flow, StripForce, SurfaceLocal, VortexState, body_velocities, control_unit_solutions,
    core_size, design_unit_solutions, gamsum, image_planes, normalwash_aic, prandtl_glauert,
    source_core, strip_forces, surface_local, surfaces_local, unit_solutions, velocity_matrices,
    velsum, vortex_force, vortex_forces,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{SOLVER_CASES, SolverDump, SurfaceLocalRow, reference_solver, runs_dir};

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

fn ours(s: &SurfaceLocal) -> [f64; 8] {
    [s.cf.x, s.cf.y, s.cf.z, s.cm.x, s.cm.y, s.cm.z, s.cl, s.cd]
}

fn avl(r: &SurfaceLocalRow) -> [f64; 8] {
    [
        r.cf[0], r.cf[1], r.cf[2], r.cm[0], r.cm[1], r.cm[2], r.cl, r.cd,
    ]
}

const NAMES: [&str; 8] = [
    "CF_LSRF(1)",
    "CF_LSRF(2)",
    "CF_LSRF(3)",
    "CM_LSRF(1)",
    "CM_LSRF(2)",
    "CM_LSRF(3)",
    "CL_LSRF",
    "CD_LSRF",
];

/// `tol` of each array's peak, or bit for bit when `tol` is `None`.
fn compare(case: &str, l: &[SurfaceLocal], d: &SolverDump, tol: Option<f64>) {
    assert_eq!(l.len(), d.surface_local.len(), "{case}: surfaces");
    for (k, name) in NAMES.iter().enumerate() {
        let peak = d
            .surface_local
            .iter()
            .map(|r| avl(r)[k].abs())
            .fold(0.0f64, f64::max);
        assert!(peak > 0.0, "{case}: {name}");
        for (j, (s, r)) in l.iter().zip(&d.surface_local).enumerate() {
            let (g, w) = (ours(s)[k], avl(r)[k]);
            let ok = match tol {
                Some(t) => (g - w).abs() <= t * peak,
                None => g.to_bits() == w.to_bits(),
            };
            assert!(ok, "{case}: surface {} {name}: {g:e} vs {w:e}", j + 1);
        }
    }
}

#[test]
fn surface_local_loads_at_a_flight_state_are_avls() {
    let mut surfaces = 0;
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
        let l = surfaces_local(&m, &s, &flow);
        compare(case, &l, &d, Some(1e-10));
        surfaces += l.len();
    }
    assert_eq!(surfaces, 5 + 5 + 5 + 11 + 1 + 7);
}

/// VOLAR's strip sums from AVL's own GAM and WV (bit for bit, T319).
fn avl_strip_forces(d: &SolverDump, m: &Mesh, r: [f64; 3]) -> Vec<StripForce> {
    let flow = flow_of(d);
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
    strip_forces(m, &f, r)
}

#[test]
fn from_avls_own_circulation_and_velocities_it_is_bit_for_bit() {
    let (mut surfaces, mut images) = (0, 0);
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        if d.nbody > 0 {
            continue;
        }
        let (file, m) = load(case);
        let s = avl_strip_forces(&d, &m, file.header.xyz_ref);
        let l = surfaces_local(&m, &s, &flow_of(&d));
        compare(case, &l, &d, volar_testdata::exact_match_tol());
        surfaces += l.len();
        images += m.surfaces.iter().filter(|s| s.reflected).count();
    }
    // vanilla, plane, b737, testdes.
    assert_eq!((surfaces, images), (5 + 5 + 11 + 1, 8));
}

#[test]
fn lift_direction_and_normal_are_unit_vectors() {
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let flow = flow_of(&d);
        let (file, m) = load(case);
        let s = avl_strip_forces(&d, &m, file.header.xyz_ref);
        for (sf, l) in m.surfaces.iter().zip(surfaces_local(&m, &s, &flow)) {
            let n = l.normal;
            let u = l.lift;
            let v = flow.vinf;
            let spn = Vec3::new(0.0, n.z, -n.y);
            assert_eq!(n.x, 0.0, "{case}: {}", sf.name);
            assert!((n.y.hypot(n.z) - 1.0).abs() <= 4.0 * f64::EPSILON);
            assert!(((u.x * u.x + u.y * u.y + u.z * u.z).sqrt() - 1.0).abs() <= 4.0 * f64::EPSILON);
            assert!((u.x * v.x + u.y * v.y + u.z * v.z).abs() <= 4.0 * f64::EPSILON);
            assert!((u.y * spn.y + u.z * spn.z).abs() <= 4.0 * f64::EPSILON);
            // Lift points up on a level wing at small alpha.
            if n.z > 0.99 {
                assert!(u.z > 0.9, "{case}: {}", sf.name);
            }
            assert!(ours(&l).iter().all(|x| x.is_finite()));
        }
    }
}

/// On a `YDUPLICATE` image the moments are about the root edge 2: taking
/// edge 1 instead changes them (and no other output).
#[test]
fn images_take_moments_about_their_root_edge() {
    let d = reference_solver("vanilla").unwrap();
    let (file, m) = load("vanilla");
    let flow = flow_of(&d);
    let s = avl_strip_forces(&d, &m, file.header.xyz_ref);
    let mut checked = 0;
    for sf in m.surfaces.iter().filter(|s| s.reflected) {
        let k = sf.first_strip..sf.first_strip + sf.n_span;
        let a = surface_local(sf, &m.strips[k.clone()], &s[k.clone()], &flow);
        let mut other = sf.clone();
        other.reflected = false;
        let b = surface_local(&other, &m.strips[k.clone()], &s[k], &flow);
        assert_eq!((a.cf, a.cl, a.cd), (b.cf, b.cl, b.cd));
        assert_ne!(a.cm, b.cm, "{}", sf.name);
        checked += 1;
    }
    assert_eq!(checked, 2);
}
