//! T085: SFFORC's viscous drag per strip from the `CDCL` polars, on the
//! samples with polars (`VISCOUS_CASES`: testcdcl-section, with polars per
//! section, and testcdcl_surface, one polar for the surface). Their solver
//! dumps' `FSTRIP`, `FSTRU` and `FSPAN` rows include AVL's viscous terms.
//!
//! - From AVL's own circulation and velocities (`GAM`, `GAM_U`, `VEL`,
//!   `VELU`: 80 vortices, all rows dumped): strip forces, moments and
//!   unit sensitivities bit for bit on Linux.
//! - From VOLAR's own pipeline: to 1e-10 of each quantity's largest value.
//! - The viscous drag summed as AERO does (`CDVSURF`, doubled for the y
//!   symmetry plane) equals the `CDvis` of AVL's FT output at its state.
//! - The quarter-chord moment and the spanloading value keep no viscous
//!   part; the spanloading sensitivities do (AVL's order).

use volar_aero::{
    Derivs, Flow, StripDeriv, StripForce, VortexForce, VortexState, body_velocities,
    control_unit_solutions, core_size, design_unit_solutions, gamsum, image_planes, normalwash_aic,
    prandtl_glauert, source_core, stability_force, strip_forces, strip_viscous, strips_derivs,
    strips_viscous, unit_solutions, velocity_matrices, velsum, vinfab, vortex_force, vortex_forces,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{SolverDump, VISCOUS_CASES, reference_case, reference_solver, runs_dir};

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

/// VOLAR's vortex forces from its own pipeline at `flow`.
fn pipeline(file: &volar_io::avl::AvlFile, m: &Mesh, flow: &Flow) -> Vec<VortexForce> {
    let beta = prandtl_glauert(file.header.mach).unwrap();
    let planes = image_planes(&file.header);
    let core = core_size(&file.header);
    let aic = normalwash_aic(m, beta, &planes, &core);
    let r = file.header.xyz_ref;
    let bv = body_velocities(m, beta, &planes, source_core(&file.header), v3(r));
    let wc = (!m.bodies.is_empty()).then_some(bv.at_control.as_slice());
    let bodies = (!m.bodies.is_empty()).then_some(&bv);
    let g0 = unit_solutions(m, &aic, r, wc).unwrap();
    let gd = control_unit_solutions(m, &aic, r, wc).unwrap();
    let gg = design_unit_solutions(m, &aic, r, wc).unwrap();
    let nc = m.n_controls;
    let nd = m.n_designs;
    let circ = gamsum(&g0, &gd, &gg, &vec![0.0; nc], &vec![0.0; nd], flow);
    let mats = velocity_matrices(m, beta, &planes, &core);
    let vel = velsum(&mats, &circ, bodies, flow);
    vortex_forces(m, &circ, &vel, flow, r)
}

/// Vortex forces from AVL's own GAM, GAM_U, WV and WV_U (every row is
/// dumped: 80 vortices).
fn avl_vortex_forces(d: &SolverDump, m: &Mesh, xyzref: [f64; 3]) -> Vec<VortexForce> {
    assert!(d.nvor <= 100 && d.ncontrol == 0 && d.ndesign == 0);
    let flow = flow_of(d);
    let mut out = Vec::new();
    for s in &m.strips {
        for i in s.first_vortex..s.first_vortex + s.n_vortices {
            let st = VortexState {
                gam: d.gam_state[i].0,
                gam_u: d.gam_state[i].1,
                gam_d: &[],
                gam_g: &[],
                induced: v3(d.vel[i].1),
                induced_u: std::array::from_fn(|n| {
                    let r = &d.vel_u[n][i];
                    assert_eq!(r.0, i + 1);
                    v3(r.2)
                }),
                induced_d: &[],
                induced_g: &[],
            };
            out.push(vortex_force(&m.vortices[i], s.width, &flow, xyzref, &st));
        }
    }
    out
}

/// The strip forces and sensitivities with viscous drag, and CDV_LSTRP.
fn with_viscous(
    m: &Mesh,
    f: &[VortexForce],
    flow: &Flow,
    xyzref: [f64; 3],
    alpha: f64,
) -> (Vec<StripForce>, Vec<Derivs<StripDeriv>>, Vec<f64>) {
    let mut s = strip_forces(m, f, xyzref);
    let mut d = strips_derivs(m, f, xyzref, alpha);
    let cdv = strips_viscous(m, &mut s, &mut d, flow, xyzref, alpha, true).unwrap();
    (s, d, cdv)
}

/// FSTRIP (11 values: CF, CM, CL, CD, CY and FSPAN's CNC) and FSTRU (10:
/// CF, CM, CL, CD, CY, CNC) of every strip, ours against AVL's: bit for
/// bit (`None`) or to `tol` of the largest value of each quantity.
fn compare(
    case: &str,
    d: &SolverDump,
    s: &[StripForce],
    u: &[Derivs<StripDeriv>],
    alpha: f64,
    tol: Option<f64>,
) -> usize {
    let mut ours: Vec<Vec<f64>> = Vec::new();
    let mut avl: Vec<Vec<f64>> = Vec::new();
    for (j, f) in s.iter().enumerate() {
        let st = stability_force(f.cf, alpha);
        ours.push(vec![
            f.cf.x, f.cf.y, f.cf.z, f.cm.x, f.cm.y, f.cm.z, st.cl, st.cd, st.cy, f.cnc,
        ]);
        let r = &d.strip_forces[j];
        avl.push(vec![
            r.cf[0],
            r.cf[1],
            r.cf[2],
            r.cm[0],
            r.cm[1],
            r.cm[2],
            r.cl,
            r.cd,
            r.cy,
            d.strip_span[j].cnc,
        ]);
    }
    for n in 0..6 {
        for (j, x) in u.iter().enumerate() {
            let x = &x.u[n];
            ours.push(vec![
                x.cf.x, x.cf.y, x.cf.z, x.cm.x, x.cm.y, x.cm.z, x.cl, x.cd, x.cy, x.cnc,
            ]);
            let r = &d.strip_u[n][j];
            avl.push(vec![
                r.force.cf[0],
                r.force.cf[1],
                r.force.cf[2],
                r.force.cm[0],
                r.force.cm[1],
                r.force.cm[2],
                r.force.cl,
                r.force.cd,
                r.force.cy,
                r.cnc,
            ]);
        }
    }
    let ns = s.len();
    let mut n = 0;
    for (block, (o, a)) in [(0, ns), (ns, 7 * ns)]
        .iter()
        .map(|&(lo, hi)| (&ours[lo..hi], &avl[lo..hi]))
        .enumerate()
    {
        for k in 0..10 {
            let peak = a.iter().fold(0.0f64, |m, r| m.max(r[k].abs()));
            for (i, (x, y)) in o.iter().zip(a).enumerate() {
                let ok = match tol {
                    None => x[k].to_bits() == y[k].to_bits(),
                    Some(t) => (x[k] - y[k]).abs() <= t * peak,
                };
                assert!(
                    ok,
                    "{case}: block {block} row {i} value {k}: {:e} vs {:e}",
                    x[k], y[k]
                );
                n += 1;
            }
        }
    }
    n
}

#[test]
fn from_avls_circulation_and_velocities_it_is_bit_for_bit_on_linux() {
    let mut n = 0;
    for case in VISCOUS_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        assert!(
            m.strips.iter().all(|s| s.viscous),
            "{case}: every strip has a polar"
        );
        let r = file.header.xyz_ref;
        let alpha = d.state.unwrap().alpha;
        let f = avl_vortex_forces(&d, &m, r);
        let (s, u, cdv) = with_viscous(&m, &f, &flow_of(&d), r, alpha);
        assert!(cdv.iter().all(|&c| c > 0.0), "{case}");
        let tol = (!volar_testdata::GLIBC_MATH).then_some(1e-10);
        n += compare(case, &d, &s, &u, alpha, tol);
    }
    assert_eq!(n, 2 * 10 * 7 * 10);
}

#[test]
fn from_volars_pipeline_it_is_avls() {
    for case in VISCOUS_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let r = file.header.xyz_ref;
        let alpha = d.state.unwrap().alpha;
        let flow = flow_of(&d);
        let f = pipeline(&file, &m, &flow);
        let (s, u, _) = with_viscous(&m, &f, &flow, r, alpha);
        compare(case, &d, &s, &u, alpha, Some(1e-10));
    }
}

#[test]
fn viscous_drag_is_avls_cdvis() {
    for case in VISCOUS_CASES {
        let (file, m) = load(case);
        let ft = reference_case(case).unwrap().forces;
        assert_eq!(ft.len(), 1, "{case}");
        let t = &ft[0];
        let sc = |k: &str| t.scalar(k).unwrap_or_else(|| panic!("{case}: {k}"));
        let dtr = std::f64::consts::PI / 180.0;
        let (sref, cref, bref) = (
            file.header.sref_used(),
            file.header.cref_used(),
            file.header.bref_used(),
        );
        let flow = Flow {
            vinf: vinfab(sc("Alpha") * dtr, sc("Beta") * dtr).v,
            wrot: Vec3::new(
                sc("pb/2V") * 2.0 / bref,
                sc("qc/2V") * 2.0 / cref,
                sc("rb/2V") * 2.0 / bref,
            ),
        };
        let r = file.header.xyz_ref;
        let f = pipeline(&file, &m, &flow);
        let (_, _, cdv) = with_viscous(&m, &f, &flow, r, sc("Alpha") * dtr);
        // AERO: CDVSURF = sum of CDV_LSTRP * SR / SREF over each loaded
        // surface's strips, doubled for IYSYM = 1, plus CDREF * VSQ.
        let mut total = 0.0;
        for sf in &m.surfaces {
            if !sf.in_total_loads {
                continue;
            }
            let mut surf = 0.0;
            let range = sf.first_strip..sf.first_strip + sf.n_span;
            for (s, c) in m.strips[range.clone()].iter().zip(&cdv[range]) {
                surf += c * (s.chord * s.width / sref);
            }
            total += surf;
        }
        if file.header.iysym == 1 {
            total *= 2.0;
        }
        assert_eq!(file.header.cdp_used(), 0.0, "{case}: no CDREF");
        let want = sc("CDvis");
        assert!(want > 0.0);
        assert!(
            (total - want).abs() <= 1e-10 * want,
            "{case}: CDvis {total:e} vs {want:e}"
        );
    }
}

#[test]
fn viscous_terms_and_edge_cases() {
    let case = "testcdcl_surface";
    let d = reference_solver(case).unwrap();
    let (file, mut m) = load(case);
    let r = file.header.xyz_ref;
    let alpha = d.state.unwrap().alpha;
    let flow = flow_of(&d);
    let f = avl_vortex_forces(&d, &m, r);
    let s0 = strip_forces(&m, &f, r);
    let d0 = strips_derivs(&m, &f, r, alpha);
    let (s1, d1, cdv) = with_viscous(&m, &f, &flow, r, alpha);
    for j in 0..s0.len() {
        let st = &m.strips[j];
        let v = strip_viscous(st, &s0[j], &d0[j], &flow, r).unwrap();
        // The force is along the onset velocity at the quarter chord, of
        // size |V|^2 CDV, and CDV is the polar's at the strip's lift.
        let rc4 = Vec3::new(st.le.x + 0.25 * st.chord, st.le.y, st.le.z);
        let rr = Vec3::new(rc4.x - r[0], rc4.y - r[1], rc4.z - r[2]);
        let w = flow.wrot;
        let veff = Vec3::new(
            flow.vinf.x + (rr.y * w.z - rr.z * w.y),
            flow.vinf.y + (rr.z * w.x - rr.x * w.z),
            flow.vinf.z + (rr.x * w.y - rr.y * w.x),
        );
        let v2 = veff.x * veff.x + veff.y * veff.y + veff.z * veff.z;
        let size = v2 * v.cdv;
        let along = (v.dcvf.x * veff.x + v.dcvf.y * veff.y + v.dcvf.z * veff.z) / v2.sqrt();
        assert!((along - size).abs() <= 1e-14 * size);
        assert_eq!(v.cdv, volar_aero::cdcl(&st.polar, v.clv).unwrap().0);
        assert_eq!(cdv[j], v.cdv_lstrp);
        // CDV_LSTRP is the viscous force along VINF (UDRAG), not along
        // the onset velocity.
        let u = flow.vinf;
        let along_vinf = u.x * v.dcvf.x + u.y * v.dcvf.y + u.z * v.dcvf.z;
        assert_eq!(v.cdv_lstrp.to_bits(), along_vinf.to_bits());
        assert!(w != Vec3::ZERO && along_vinf != along);
        // Quarter-chord moment and CNC value: unchanged. CNC_U: changed.
        assert_eq!(s1[j].cm_c4, s0[j].cm_c4);
        assert_eq!(s1[j].cnc.to_bits(), s0[j].cnc.to_bits());
        assert_ne!(s1[j].cf, s0[j].cf);
        assert!(d1[j].u.iter().zip(&d0[j].u).any(|(a, b)| a.cnc != b.cnc));
        assert!(
            d1[j]
                .u
                .iter()
                .zip(&d0[j].u)
                .all(|(a, b)| a.cm_c4 == b.cm_c4)
        );
    }
    // LVISC off, or no polar on the strip: nothing changes, CDV_LSTRP = 0.
    let mut s2 = s0.clone();
    let mut d2 = d0.clone();
    let off = strips_viscous(&m, &mut s2, &mut d2, &flow, r, alpha, false).unwrap();
    assert!(off.iter().all(|&c| c == 0.0));
    assert_eq!((s2, d2), (s0.clone(), d0.clone()));
    for st in &mut m.strips {
        st.viscous = false;
    }
    let mut s3 = s0.clone();
    let mut d3 = d0.clone();
    let none = strips_viscous(&m, &mut s3, &mut d3, &flow, r, alpha, true).unwrap();
    assert!(none.iter().all(|&c| c == 0.0));
    assert_eq!(s3, s0);
    // A polar out of order is AVL's error.
    let (_, mut bad) = load(case);
    bad.strips[3].polar = [0.5, 0.01, 0.3, 0.008, 1.5, 0.05];
    let mut s4 = s0.clone();
    let mut d4 = d0.clone();
    assert!(strips_viscous(&bad, &mut s4, &mut d4, &flow, r, alpha, true).is_err());
}
