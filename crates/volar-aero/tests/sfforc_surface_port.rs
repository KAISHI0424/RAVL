//! T321: SFFORC's surface sums `CFSURF`, `CMSURF`, `CLSURF`, `CDSURF`,
//! `CYSURF` (referred to `SREF`, `CREF`, `BREF`, moments about `XYZREF`)
//! at the solver dumps' flight state (`FSURF` rows of
//! `reference/outputs/<case>/solver.txt`), and the `LFLOAD` totals.
//!
//! - From VOLAR's own pipeline: every surface of the six samples (images
//!   included) equals AVL's to 1e-10 of each array's largest value.
//! - From AVL's own strip rows (`FSTRIP`), the sums are bit for bit on
//!   every system (no libm on the way).
//! - The totals add exactly the surfaces that count (`NOLOAD` clears one),
//!   in surface order; `f03_noload.avl`'s total is its tail alone.
//! - Scaling `SREF`, `CREF`, `BREF` by powers of two scales the loads
//!   exactly.

use proptest::prelude::*;
use std::path::Path;
use volar_aero::{
    Flow, Loads, References, StabilityForce, StripForce, body_velocities, control_unit_solutions,
    core_size, design_unit_solutions, gamsum, image_planes, normalwash_aic, prandtl_glauert,
    source_core, stability_force, strip_forces, surface_loads, surface_totals, surfaces_loads,
    unit_solutions, velocity_matrices, velsum, vortex_forces,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{
    ForceRow, SOLVER_CASES, SolverDump, reference_solver, runs_dir, workspace_root,
};

fn load_from(dir: &Path, name: &str) -> (volar_io::avl::AvlFile, Mesh) {
    let bytes = std::fs::read(dir.join(name)).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, dir).unwrap_or_else(|e| panic!("{name}: {e}"));
    let mesh = Mesh::from_avl(&file, dir, latin1).unwrap_or_else(|e| panic!("{name}: {e}"));
    (file, mesh)
}

fn load(case: &str) -> (volar_io::avl::AvlFile, Mesh) {
    load_from(&runs_dir(), &format!("{case}.avl"))
}

fn v3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

fn refs_of(file: &volar_io::avl::AvlFile) -> References {
    References {
        sref: file.header.sref_used(),
        cref: file.header.cref_used(),
        bref: file.header.bref_used(),
    }
}

/// VOLAR's whole chain at a flight state: strip forces and stability-axis
/// forces.
fn pipeline(
    file: &volar_io::avl::AvlFile,
    m: &Mesh,
    flow: &Flow,
    alpha: f64,
    delcon: &[f64],
    deldes: &[f64],
) -> (Vec<StripForce>, Vec<StabilityForce>) {
    let beta = prandtl_glauert(file.header.mach).unwrap();
    let planes = image_planes(&file.header);
    let core = core_size(&file.header);
    let aic = normalwash_aic(m, beta, &planes, &core);
    let r = file.header.xyz_ref;
    let bv = body_velocities(m, beta, &planes, source_core(&file.header), v3(r));
    let bodies = (!m.bodies.is_empty()).then_some(&bv);
    let wc = bodies.map(|b| b.at_control.as_slice());
    let g0 = unit_solutions(m, &aic, r, wc).unwrap();
    let gd = control_unit_solutions(m, &aic, r, wc).unwrap();
    let gg = design_unit_solutions(m, &aic, r, wc).unwrap();
    let circ = gamsum(&g0, &gd, &gg, delcon, deldes, flow);
    let mats = velocity_matrices(m, beta, &planes, &core);
    let vel = velsum(&mats, &circ, bodies, flow);
    let f = vortex_forces(m, &circ, &vel, flow, r);
    let s = strip_forces(m, &f, r);
    let st = s.iter().map(|s| stability_force(s.cf, alpha)).collect();
    (s, st)
}

/// A named surface value: VOLAR's and the dump's.
type Pick = (&'static str, fn(&Loads) -> f64, fn(&ForceRow) -> f64);
const PICKS: [Pick; 9] = [
    ("CFX", |l| l.cf.x, |r| r.cf[0]),
    ("CFY", |l| l.cf.y, |r| r.cf[1]),
    ("CFZ", |l| l.cf.z, |r| r.cf[2]),
    ("CMX", |l| l.cm.x, |r| r.cm[0]),
    ("CMY", |l| l.cm.y, |r| r.cm[1]),
    ("CMZ", |l| l.cm.z, |r| r.cm[2]),
    ("CL", |l| l.cl, |r| r.cl),
    ("CD", |l| l.cd, |r| r.cd),
    ("CY", |l| l.cy, |r| r.cy),
];

/// `tol` of each array's peak, or bit for bit when `tol` is `None`.
fn compare(case: &str, ours: &[Loads], d: &SolverDump, tol: Option<f64>) {
    assert_eq!(ours.len(), d.surface_forces.len(), "{case}: surfaces");
    for (what, ours_of, avl_of) in PICKS {
        let peak = d
            .surface_forces
            .iter()
            .map(avl_of)
            .fold(0.0f64, |a, x| a.max(x.abs()));
        assert!(peak > 0.0, "{case}: {what}");
        for (j, (s, r)) in ours.iter().zip(&d.surface_forces).enumerate() {
            let (g, w) = (ours_of(s), avl_of(r));
            let ok = match tol {
                Some(t) => (g - w).abs() <= t * peak,
                None => g.to_bits() == w.to_bits(),
            };
            assert!(ok, "{case}: surface {} {what}: {g:e} vs {w:e}", j + 1);
        }
    }
}

#[test]
fn surface_sums_at_a_flight_state_are_avls() {
    let mut surfaces = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let st = d.state.unwrap();
        let flow = Flow {
            vinf: v3(st.vinf),
            wrot: v3(st.wrot),
        };
        let (file, m) = load(case);
        assert_eq!(m.bodies.is_empty(), d.nbody == 0, "{case}");
        let (s, sa) = pipeline(&file, &m, &flow, st.alpha, &d.delcon, &d.deldes);
        let l = surfaces_loads(&m, &s, &sa, refs_of(&file));
        compare(case, &l, &d, Some(1e-10));
        surfaces += l.len();
    }
    assert_eq!(surfaces, 5 + 5 + 5 + 11 + 1 + 7);
}

/// AVL's own strip rows as VOLAR's strip results.
fn avl_strips(d: &SolverDump) -> (Vec<StripForce>, Vec<StabilityForce>) {
    let s = d
        .strip_forces
        .iter()
        .map(|r| StripForce {
            cf: v3(r.cf),
            cm_c4: Vec3::ZERO,
            cm: v3(r.cm),
            cnc: 0.0,
        })
        .collect();
    let st = d
        .strip_forces
        .iter()
        .map(|r| StabilityForce {
            cd: r.cd,
            cy: r.cy,
            cl: r.cl,
            cd_a: 0.0,
            cy_a: 0.0,
            cl_a: 0.0,
        })
        .collect();
    (s, st)
}

#[test]
fn from_avls_own_strips_the_sums_are_bit_for_bit() {
    let mut surfaces = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let (s, st) = avl_strips(&d);
        let l = surfaces_loads(&m, &s, &st, refs_of(&file));
        compare(case, &l, &d, volar_testdata::exact_match_tol());
        // Every strip belongs to exactly one surface, in order.
        let mut next = 0;
        for sf in &m.surfaces {
            assert_eq!(sf.first_strip, next, "{case}");
            next += sf.n_span;
        }
        assert_eq!(next, m.strips.len(), "{case}");
        surfaces += l.len();
    }
    assert_eq!(surfaces, 5 + 5 + 5 + 11 + 1 + 7);
}

/// The alpha derivatives sum like the values: `CLS_A` from the strips'
/// `CLST_A`, checked against a sum written out here.
#[test]
fn alpha_derivatives_sum_like_the_values() {
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let alpha = d.state.unwrap().alpha;
        let (s, _) = avl_strips(&d);
        let st: Vec<_> = s.iter().map(|s| stability_force(s.cf, alpha)).collect();
        let refs = refs_of(&file);
        let l = surfaces_loads(&m, &s, &st, refs);
        for (sf, ls) in m.surfaces.iter().zip(&l) {
            let k = sf.first_strip..sf.first_strip + sf.n_span;
            let (mut a, mut b, mut c) = (0.0f64, 0.0f64, 0.0f64);
            for (strip, x) in m.strips[k.clone()].iter().zip(&st[k]) {
                let sr = strip.chord * strip.width;
                a += x.cl_a * sr / refs.sref;
                b += x.cd_a * sr / refs.sref;
                c += x.cy_a * sr / refs.sref;
            }
            assert_eq!(ls.cl_a.to_bits(), a.to_bits(), "{case}");
            assert_eq!(ls.cd_a.to_bits(), b.to_bits(), "{case}");
            assert_eq!(ls.cy_a.to_bits(), c.to_bits(), "{case}");
            // A strip's CDST_A is its CLSTRP, term for term, so CDS_A is
            // CLSURF exactly.
            assert_eq!(ls.cd_a.to_bits(), ls.cl.to_bits(), "{case}");
        }
    }
}

/// Totals written out: the surfaces that count, in surface order.
fn total_of(m: &Mesh, l: &[Loads]) -> [f64; 12] {
    let mut t = [0.0f64; 12];
    for (sf, x) in m.surfaces.iter().zip(l) {
        if sf.in_total_loads {
            let v = [
                x.cf.x, x.cf.y, x.cf.z, x.cd, x.cy, x.cl, x.cm.x, x.cm.y, x.cm.z, x.cd_a, x.cy_a,
                x.cl_a,
            ];
            for (a, b) in t.iter_mut().zip(v) {
                *a += b;
            }
        }
    }
    t
}

fn flat(x: &Loads) -> [f64; 12] {
    [
        x.cf.x, x.cf.y, x.cf.z, x.cd, x.cy, x.cl, x.cm.x, x.cm.y, x.cm.z, x.cd_a, x.cy_a, x.cl_a,
    ]
}

#[test]
fn totals_add_exactly_the_loaded_surfaces() {
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, mut m) = load(case);
        let alpha = d.state.unwrap().alpha;
        let (s, _) = avl_strips(&d);
        let st: Vec<_> = s.iter().map(|s| stability_force(s.cf, alpha)).collect();
        let l = surfaces_loads(&m, &s, &st, refs_of(&file));
        assert!(m.surfaces.iter().all(|s| s.in_total_loads), "{case}");
        let all = surface_totals(&m, &l);
        assert_eq!(
            flat(&all).map(f64::to_bits),
            total_of(&m, &l).map(f64::to_bits)
        );
        // Drop each surface in turn: it leaves the total, the rest stay.
        for k in 0..m.surfaces.len() {
            m.surfaces[k].in_total_loads = false;
            let t = surface_totals(&m, &l);
            assert_eq!(
                flat(&t).map(f64::to_bits),
                total_of(&m, &l).map(f64::to_bits)
            );
            assert_ne!(t, all, "{case}: surface {k}");
            m.surfaces[k].in_total_loads = true;
        }
        m.surfaces.iter_mut().for_each(|s| s.in_total_loads = false);
        assert_eq!(surface_totals(&m, &l), Loads::ZERO);
    }
}

#[test]
fn noload_surface_stays_out_of_the_totals() {
    let dir = workspace_root().join("tests/data/avl-quirks/flags");
    let (file, m) = load_from(&dir, "f03_noload.avl");
    let names: Vec<_> = m
        .surfaces
        .iter()
        .map(|s| (s.name.as_str(), s.in_total_loads))
        .collect();
    assert_eq!(names, [("Wing", false), ("Tail", true)]);
    let alpha = 5f64.to_radians();
    let flow = Flow {
        vinf: Vec3::new(alpha.cos(), 0.0, alpha.sin()),
        wrot: Vec3::ZERO,
    };
    let (s, st) = pipeline(&file, &m, &flow, alpha, &[], &[]);
    let l = surfaces_loads(&m, &s, &st, refs_of(&file));
    // The wing still carries load; only the total leaves it out.
    assert!(l[0].cl > 0.05 && l[1].cl > 0.05, "{:?}", (l[0].cl, l[1].cl));
    let t = surface_totals(&m, &l);
    assert_eq!(flat(&t).map(f64::to_bits), flat(&l[1]).map(f64::to_bits));
}

proptest! {
    /// Scaling SREF by 2^a, CREF by 2^b and BREF by 2^c scales the loads
    /// by exact powers of two (forces by 2^-a, pitch moment by 2^-(a+b),
    /// roll and yaw by 2^-(a+c)).
    #[test]
    fn reference_scaling_is_exact(
        case in prop::sample::select(SOLVER_CASES.to_vec()),
        a in -4i32..5, b in -4i32..5, c in -4i32..5,
    ) {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let (s, st) = avl_strips(&d);
        let r = refs_of(&file);
        let p = |k: i32| 2f64.powi(k);
        let r2 = References { sref: r.sref * p(a), cref: r.cref * p(b), bref: r.bref * p(c) };
        let l1 = surfaces_loads(&m, &s, &st, r);
        let l2 = surfaces_loads(&m, &s, &st, r2);
        for (x, y) in l1.iter().zip(&l2) {
            prop_assert_eq!(y.cf.x, x.cf.x * p(-a));
            prop_assert_eq!(y.cf.y, x.cf.y * p(-a));
            prop_assert_eq!(y.cf.z, x.cf.z * p(-a));
            prop_assert_eq!(y.cl, x.cl * p(-a));
            prop_assert_eq!(y.cd, x.cd * p(-a));
            prop_assert_eq!(y.cy, x.cy * p(-a));
            prop_assert_eq!(y.cm.x, x.cm.x * p(-a - c));
            prop_assert_eq!(y.cm.y, x.cm.y * p(-a - b));
            prop_assert_eq!(y.cm.z, x.cm.z * p(-a - c));
        }
        // surface_loads on one surface equals the matching entry.
        let k = m.surfaces[0].first_strip..m.surfaces[0].first_strip + m.surfaces[0].n_span;
        let one = surface_loads(&m.strips[k.clone()], &s[k.clone()], &st[k], r);
        prop_assert_eq!(one, l1[0]);
    }
}
