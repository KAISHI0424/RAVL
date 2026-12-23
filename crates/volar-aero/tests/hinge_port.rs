//! T099: SFFORC's control-surface hinge moments `CHINGE` with their unit,
//! control and design sensitivities: the `HINGE`, `HINGED`, `HINGEG` rows
//! of `reference/outputs/<case>/solver.txt` (AERO's call at the dump
//! state) on the five solver samples with controls (vanilla, plane, bd,
//! b737, supra: 18 controls, one design variable).
//!
//! - From AVL's own circulation and bound-leg velocities on plane (all 56
//!   vortices and their control sensitivities are dumped, no bodies): bit
//!   for bit on every system (no libm call is involved).
//! - From VOLAR's own pipeline: to 1e-10 of each block's largest value.
//! - The forces are quadratic in the flight state, so the hinge moments
//!   are too: the state-weighted sum of the sensitivities (u, v, w, p, q,
//!   r, every deflection and design variable) is twice the moment.
//! - Doubling a control's gains doubles its moment exactly and leaves the
//!   others alone; a control's moment only sees the vortices it moves.

use volar_aero::{
    Circulation, Flow, HingeMoment, References, VortexForce, VortexState, body_velocities,
    control_unit_solutions, core_size, design_unit_solutions, gamsum, hinge_moments, image_planes,
    normalwash_aic, prandtl_glauert, source_core, unit_solutions, velocity_matrices, velsum,
    vortex_force, vortex_forces,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{SOLVER_CASES, SolverDump, reference_solver, runs_dir};

type AvlFile = volar_io::avl::AvlFile;

fn load(case: &str) -> (AvlFile, Mesh) {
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

fn refs_of(file: &AvlFile) -> References {
    References {
        sref: file.header.sref_used(),
        cref: file.header.cref_used(),
        bref: file.header.bref_used(),
    }
}

fn flow_of(d: &SolverDump) -> Flow {
    let st = d.state.unwrap();
    Flow {
        vinf: v3(st.vinf),
        wrot: v3(st.wrot),
    }
}

/// The samples with controls.
fn cases() -> Vec<&'static str> {
    let out: Vec<_> = SOLVER_CASES
        .into_iter()
        .filter(|c| reference_solver(c).unwrap().ncontrol > 0)
        .collect();
    assert_eq!(out, ["vanilla", "plane", "bd", "b737", "supra"]);
    out
}

/// VOLAR's solver chain for one file, set up once: returns the vortex
/// forces at any flight state and deflections.
fn chain(file: &AvlFile, m: &Mesh) -> impl Fn(&[f64], &[f64], &Flow) -> Vec<VortexForce> {
    let beta = prandtl_glauert(file.header.mach).unwrap();
    let planes = image_planes(&file.header);
    let core = core_size(&file.header);
    let aic = normalwash_aic(m, beta, &planes, &core);
    let r = file.header.xyz_ref;
    let bv = body_velocities(m, beta, &planes, source_core(&file.header), v3(r));
    let has_bodies = !m.bodies.is_empty();
    let wc = has_bodies.then_some(bv.at_control.as_slice());
    let g0 = unit_solutions(m, &aic, r, wc).unwrap();
    let gd = control_unit_solutions(m, &aic, r, wc).unwrap();
    let gg = design_unit_solutions(m, &aic, r, wc).unwrap();
    let mats = velocity_matrices(m, beta, &planes, &core);
    let m = m.clone();
    move |delcon: &[f64], deldes: &[f64], flow: &Flow| {
        let circ: Circulation = gamsum(&g0, &gd, &gg, delcon, deldes, flow);
        let vel = velsum(&mats, &circ, has_bodies.then_some(&bv), flow);
        vortex_forces(&m, &circ, &vel, flow, r)
    }
}

/// (value, u, d, g) of every control as one list per block.
fn blocks(h: &[HingeMoment]) -> [Vec<f64>; 4] {
    [
        h.iter().map(|x| x.value).collect(),
        h.iter().flat_map(|x| x.u).collect(),
        h.iter().flat_map(|x| x.d.clone()).collect(),
        h.iter().flat_map(|x| x.g.clone()).collect(),
    ]
}

fn avl_blocks(d: &SolverDump) -> [Vec<f64>; 4] {
    assert_eq!(d.hinge.len(), d.ncontrol);
    [
        d.hinge.iter().map(|x| x.0).collect(),
        d.hinge.iter().flat_map(|x| x.1).collect(),
        d.hinge_d.iter().flatten().copied().collect(),
        d.hinge_g.iter().flatten().copied().collect(),
    ]
}

const BLOCKS: [&str; 4] = ["CHINGE", "CHINGE_U", "CHINGE_D", "CHINGE_G"];

/// Vortex forces from AVL's own circulation and bound-leg velocities: the
/// sample must have every row dumped.
fn avl_forces(d: &SolverDump, m: &Mesh, xyzref: [f64; 3]) -> Vec<VortexForce> {
    assert_eq!(d.nbody, 0, "VV is WV only without bodies");
    let flow = flow_of(d);
    let mut out = Vec::new();
    for s in &m.strips {
        for i in s.first_vortex..s.first_vortex + s.n_vortices {
            let gam_d: Vec<f64> = d.gam_d_state.iter().map(|g| g[i]).collect();
            let gam_g: Vec<f64> = d.gam_g_state.iter().map(|g| g[i]).collect();
            let vd: Vec<Vec3> = d
                .vel_d
                .iter()
                .map(|rows| {
                    assert_eq!(rows[i].0, i + 1, "every row dumped");
                    v3(rows[i].2)
                })
                .collect();
            let vg: Vec<Vec3> = d.vel_g.iter().map(|rows| v3(rows[i].2)).collect();
            let st = VortexState {
                gam: d.gam_state[i].0,
                gam_u: d.gam_state[i].1,
                gam_d: &gam_d,
                gam_g: &gam_g,
                induced: v3(d.vel[i].1),
                induced_u: std::array::from_fn(|n| {
                    assert_eq!(d.vel_u[n][i].0, i + 1, "every row dumped");
                    v3(d.vel_u[n][i].2)
                }),
                induced_d: &vd,
                induced_g: &vg,
            };
            out.push(vortex_force(&m.vortices[i], s.width, &flow, xyzref, &st));
        }
    }
    out
}

#[test]
fn from_avls_circulation_on_plane_it_is_bit_for_bit() {
    let d = reference_solver("plane").unwrap();
    let (file, m) = load("plane");
    let f = avl_forces(&d, &m, file.header.xyz_ref);
    let h = hinge_moments(&m, &f, refs_of(&file));
    let mut n = 0;
    for (b, (ours, avl)) in blocks(&h).iter().zip(avl_blocks(&d)).enumerate() {
        assert_eq!(ours.len(), avl.len(), "{}", BLOCKS[b]);
        let peak = avl.iter().fold(0.0f64, |a, y| a.max(y.abs()));
        for (i, (x, y)) in ours.iter().zip(&avl).enumerate() {
            let ok = match volar_testdata::exact_match_tol() {
                None => x.to_bits() == y.to_bits(),
                Some(t) => (x - y).abs() <= t * peak,
            };
            assert!(ok, "{} {i}: {x:e} vs {y:e}", BLOCKS[b]);
            n += 1;
        }
    }
    // 3 controls: values, 6 unit and 3 control sensitivities each.
    assert_eq!(n, 3 + 18 + 9);
    assert!(h.iter().all(|x| x.value != 0.0));
}

#[test]
fn from_volars_pipeline_it_is_avls() {
    let mut n = 0;
    for case in cases() {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let f = chain(&file, &m)(&d.delcon, &d.deldes, &flow_of(&d));
        let h = hinge_moments(&m, &f, refs_of(&file));
        assert_eq!(h.len(), d.ncontrol, "{case}");
        for (b, (ours, avl)) in blocks(&h).iter().zip(avl_blocks(&d)).enumerate() {
            assert_eq!(ours.len(), avl.len(), "{case}: {}", BLOCKS[b]);
            let peak = avl.iter().fold(0.0f64, |a, x| a.max(x.abs()));
            for (i, (x, y)) in ours.iter().zip(&avl).enumerate() {
                assert!(
                    (x - y).abs() <= 1e-10 * peak,
                    "{case}: {} {i}: {x:e} vs {y:e}",
                    BLOCKS[b]
                );
                n += 1;
            }
        }
    }
    // 18 controls (7 * 18 values), the 4+9+4+25+16 control pairs and
    // supra's 4 control-design pairs.
    assert_eq!(n, 7 * 18 + (16 + 9 + 4 + 25 + 16) + 4);
}

/// At fixed deflections the circulation and the velocities are linear in
/// the flight state (u, v, w, p, q, r), so the forces and the hinge
/// moments are quadratic in it: the state-weighted sum of the unit
/// sensitivities is twice the moment (Euler). At a fixed flight state they
/// are quadratic in each deflection and design variable (the circulation
/// is linear in it), so central differences equal the sensitivities up to
/// round-off for any step.
#[test]
fn sensitivities_are_the_derivatives() {
    let mut checked = 0;
    for case in ["vanilla", "plane", "supra"] {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let run = chain(&file, &m);
        let refs = refs_of(&file);
        let flow = flow_of(&d);
        let delcon: Vec<f64> = d.delcon.iter().map(|x| x + 0.3).collect();
        let deldes: Vec<f64> = d.deldes.iter().map(|x| x + 0.1).collect();
        let h = hinge_moments(&m, &run(&delcon, &deldes, &flow), refs);
        let x = [
            flow.vinf.x,
            flow.vinf.y,
            flow.vinf.z,
            flow.wrot.x,
            flow.wrot.y,
            flow.wrot.z,
        ];
        for (l, c) in h.iter().enumerate() {
            let mut sum = 0.0;
            let mut size = c.value.abs();
            for (xi, ui) in x.iter().zip(&c.u) {
                sum += xi * ui;
                size = size.max((xi * ui).abs());
            }
            assert!(size > 0.0, "{case} control {l}");
            assert!(
                (sum - 2.0 * c.value).abs() <= 1e-12 * size,
                "{case} control {l}: {sum:e} vs {:e}",
                2.0 * c.value
            );
            checked += 1;
        }
        let step = 2.0;
        let moved = |n: usize, design: bool, by: f64| {
            let mut dc = delcon.clone();
            let mut dd = deldes.clone();
            if design {
                dd[n] += by;
            } else {
                dc[n] += by;
            }
            hinge_moments(&m, &run(&dc, &dd, &flow), refs)
        };
        let vars = (0..delcon.len())
            .map(|n| (n, false))
            .chain((0..deldes.len()).map(|n| (n, true)));
        for (n, design) in vars {
            let (p, q) = (moved(n, design, step), moved(n, design, -step));
            for (l, c) in h.iter().enumerate() {
                let fd = (p[l].value - q[l].value) / (2.0 * step);
                let want = if design { c.g[n] } else { c.d[n] };
                let size = c.value.abs().max(p[l].value.abs()).max(q[l].value.abs());
                assert!(
                    (fd - want).abs() <= 1e-11 * size / step,
                    "{case} control {l}, variable {n} (design {design}): {fd:e} vs {want:e}"
                );
                checked += 1;
            }
        }
    }
    // Euler: 4 + 3 + 4 controls; differences: 4*4 + 3*3 + 4*(4+1).
    assert_eq!(checked, 11 + 16 + 9 + 20);
}

#[test]
fn gains_scale_their_own_control_only() {
    let d = reference_solver("vanilla").unwrap();
    let (file, mut m) = load("vanilla");
    let refs = refs_of(&file);
    let f = chain(&file, &m)(&d.delcon, &d.deldes, &flow_of(&d));
    let base = hinge_moments(&m, &f, refs);
    // Doubling control 2's gains (the forces held fixed) doubles its
    // moment exactly.
    for v in &mut m.vortices {
        v.control_gain[2] *= 2.0;
    }
    let twice = hinge_moments(&m, &f, refs);
    for (l, (a, b)) in base.iter().zip(&twice).enumerate() {
        let k = if l == 2 { 2.0 } else { 1.0 };
        assert_eq!((k * a.value).to_bits(), b.value.to_bits(), "{l}");
        for (x, y) in a.u.iter().zip(&b.u).chain(a.d.iter().zip(&b.d)) {
            assert_eq!((k * x).to_bits(), y.to_bits(), "{l}");
        }
    }
    // Zero gains: no moment at all.
    for v in &mut m.vortices {
        v.control_gain.iter_mut().for_each(|g| *g = 0.0);
    }
    for h in hinge_moments(&m, &f, refs) {
        assert_eq!(h.value, 0.0);
        assert!(h.u.iter().chain(&h.d).chain(&h.g).all(|&x| x == 0.0));
    }
    // SREF and CREF divide the moment: powers of two scale it exactly.
    let (_, m) = load("vanilla");
    let quarter = hinge_moments(
        &m,
        &f,
        References {
            sref: refs.sref * 2.0,
            cref: refs.cref * 2.0,
            bref: refs.bref,
        },
    );
    let base = hinge_moments(&m, &f, refs);
    for (a, b) in base.iter().zip(&quarter) {
        assert_eq!((a.value / 4.0).to_bits(), b.value.to_bits());
    }
}

#[test]
fn moment_is_about_the_hinge_line() {
    // Moving a strip's hinge point along its own hinge axis changes
    // nothing beyond round-off; moving it across the axis does.
    let d = reference_solver("plane").unwrap();
    let (file, mut m) = load("plane");
    let refs = refs_of(&file);
    let f = avl_forces(&d, &m, file.header.xyz_ref);
    let base = hinge_moments(&m, &f, refs);
    for s in &mut m.strips {
        for h in &mut s.hinges {
            let a = h.axis;
            h.point = Vec3::new(
                h.point.x + 0.7 * a.x,
                h.point.y + 0.7 * a.y,
                h.point.z + 0.7 * a.z,
            );
        }
    }
    let along = hinge_moments(&m, &f, refs);
    for (a, b) in base.iter().zip(&along) {
        assert!((a.value - b.value).abs() <= 1e-13 * a.value.abs().max(1e-3));
    }
    for s in &mut m.strips {
        for h in &mut s.hinges {
            h.point = Vec3::new(h.point.x, h.point.y, h.point.z + 0.1);
        }
    }
    let across = hinge_moments(&m, &f, refs);
    assert!(
        base.iter()
            .zip(&across)
            .any(|(a, b)| (a.value - b.value).abs() > 1e-6)
    );
}
