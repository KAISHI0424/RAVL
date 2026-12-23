//! T318: SFFORC's per-vortex force and loading (`FGAM`, `DCP`) at the
//! solver dumps' flight state (alpha 5 deg, beta -2 deg, WROT (0.12, -0.05,
//! 0.03), `reference/outputs/<case>/solver.txt`).
//!
//! - From VOLAR's own pipeline (unit solutions, GAMSUM, VELSUM): `DCP`,
//!   `DCP_U`, `DCP_D` and `DCP_G` on every sampled row of the six samples
//!   equal AVL's to 1e-10 of each array's largest sampled value.
//! - From AVL's own circulation and bound-leg velocities (`GAMS`, `VEL`,
//!   `VELU`, `VELD`, `VELG` rows) on the samples without bodies, where
//!   AVL's `VV` is its `WV`: bit for bit (no libm call is involved).
//! - The force vector itself: `FGAM` is perpendicular to the bound leg,
//!   and doubling the circulation doubles it exactly.

use volar_aero::{
    Circulation, Flow, UNITS, VortexState, body_velocities, control_unit_solutions, core_size,
    design_unit_solutions, gamsum, image_planes, normalwash_aic, prandtl_glauert, source_core,
    unit_solutions, velocity_matrices, velsum, vortex_force, vortex_forces,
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

fn flow_of(d: &SolverDump) -> Flow {
    let st = d.state.unwrap();
    Flow {
        vinf: v3(st.vinf),
        wrot: v3(st.wrot),
    }
}

/// The strip width of every vortex.
fn widths(m: &Mesh) -> Vec<f64> {
    let mut w = vec![f64::NAN; m.vortices.len()];
    for s in &m.strips {
        for x in &mut w[s.first_vortex..s.first_vortex + s.n_vortices] {
            *x = s.width;
        }
    }
    w
}

fn close(what: &str, got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{what}");
    let peak = want.iter().fold(0.0f64, |a, w| a.max(w.abs()));
    assert!(peak > 0.0, "{what}: all zero");
    for (k, (g, w)) in got.iter().zip(want).enumerate() {
        assert!(
            (g - w).abs() <= 1e-10 * peak,
            "{what} [{k}]: {g:e} vs {w:e} (peak {peak:e})"
        );
    }
}

#[test]
fn vortex_loading_at_a_flight_state_is_avls() {
    let mut values = 0;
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
        assert_eq!(f.len(), d.nvor, "{case}");

        let rows: Vec<usize> = d.dcp.iter().map(|x| x.0 - 1).collect();
        let pick = |get: &dyn Fn(usize) -> f64| rows.iter().map(|&i| get(i)).collect::<Vec<_>>();
        close(
            &format!("{case}: DCP"),
            &pick(&|i| f[i].dcp),
            &d.dcp.iter().map(|x| x.1).collect::<Vec<_>>(),
        );
        for u in 0..UNITS {
            close(
                &format!("{case}: DCP_U({})", u + 1),
                &pick(&|i| f[i].dcp_u[u]),
                &d.dcp.iter().map(|x| x.2[u]).collect::<Vec<_>>(),
            );
        }
        values += rows.len() * (1 + UNITS);
        assert_eq!(d.dcp_d.len(), d.ncontrol, "{case}");
        for (n, avl) in d.dcp_d.iter().enumerate() {
            close(
                &format!("{case}: DCP_D({})", n + 1),
                &avl.iter().map(|x| f[x.0 - 1].dcp_d[n]).collect::<Vec<_>>(),
                &avl.iter().map(|x| x.1).collect::<Vec<_>>(),
            );
            values += avl.len();
        }
        assert_eq!(d.dcp_g.len(), d.ndesign, "{case}");
        for (n, avl) in d.dcp_g.iter().enumerate() {
            close(
                &format!("{case}: DCP_G({})", n + 1),
                &avl.iter().map(|x| f[x.0 - 1].dcp_g[n]).collect::<Vec<_>>(),
                &avl.iter().map(|x| x.1).collect::<Vec<_>>(),
            );
            values += avl.len();
        }
    }
    // Sampled rows x 7, plus controls and designs on the sampled rows:
    // vanilla 38 rows 4 controls, plane 56/3, bd 39/2, b737 41/5,
    // testdes 33 rows 5 designs, supra 39 rows 4 controls 1 design.
    let rows = 38 + 56 + 39 + 41 + 33 + 39;
    assert_eq!(
        values,
        rows * 7 + 38 * 4 + 56 * 3 + 39 * 2 + 41 * 5 + 33 * 5 + 39 * 5
    );
}

/// AVL's own inputs on a sampled row `i` (0-based) of a dump without
/// bodies: GAM from `GAMS`, `VV` = `WV` from `VEL`/`VELU`/`VELD`/`VELG`.
fn avl_state(d: &SolverDump, i: usize, k: usize) -> (Vec<f64>, Vec<f64>, Vec<Vec3>, Vec<Vec3>) {
    let gam_d = d.gam_d_state.iter().map(|g| g[i]).collect();
    let gam_g = d.gam_g_state.iter().map(|g| g[i]).collect();
    let vd = d.vel_d.iter().map(|rows| v3(rows[k].2)).collect();
    let vg = d.vel_g.iter().map(|rows| v3(rows[k].2)).collect();
    (gam_d, gam_g, vd, vg)
}

/// The largest magnitude in an array.
fn peak_of(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(0.0f64, |a, x| a.max(x.abs()))
}

#[test]
fn from_avls_own_circulation_and_velocities_it_is_bit_for_bit() {
    let mut exact = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        if d.nbody > 0 {
            continue;
        }
        let flow = flow_of(&d);
        let (file, m) = load(case);
        let width = widths(&m);
        for (k, &(row, dcp, dcp_u)) in d.dcp.iter().enumerate() {
            let i = row - 1;
            assert_eq!(d.vel_u[0][k].0, row, "{case}: sampled rows");
            let (gam_d, gam_g, vd, vg) = avl_state(&d, i, k);
            let s = VortexState {
                gam: d.gam_state[i].0,
                gam_u: d.gam_state[i].1,
                gam_d: &gam_d,
                gam_g: &gam_g,
                induced: v3(d.vel[i].1),
                induced_u: std::array::from_fn(|u| v3(d.vel_u[u][k].2)),
                induced_d: &vd,
                induced_g: &vg,
            };
            let f = vortex_force(&m.vortices[i], width[i], &flow, file.header.xyz_ref, &s);
            // Bit for bit, or to a fraction of the array's peak over the
            // sampled rows where the mesh is not AVL's to the last digit.
            let same = |what: &str, g: f64, w: f64, peak: f64| {
                let ok = match volar_testdata::exact_match_tol() {
                    None => g.to_bits() == w.to_bits(),
                    Some(t) => (g - w).abs() <= t * peak,
                };
                assert!(ok, "{case}: {what} row {row}: {g:e} vs {w:e}");
            };
            same("DCP", f.dcp, dcp, peak_of(d.dcp.iter().map(|x| x.1)));
            for (u, (g, w)) in f.dcp_u.iter().zip(&dcp_u).enumerate() {
                let peak = peak_of(d.dcp.iter().map(|x| x.2[u]));
                same(&format!("DCP_U({})", u + 1), *g, *w, peak);
            }
            for (n, avl) in d.dcp_d.iter().enumerate() {
                let peak = peak_of(avl.iter().map(|x| x.1));
                same(&format!("DCP_D({})", n + 1), f.dcp_d[n], avl[k].1, peak);
            }
            for (n, avl) in d.dcp_g.iter().enumerate() {
                let peak = peak_of(avl.iter().map(|x| x.1));
                same(&format!("DCP_G({})", n + 1), f.dcp_g[n], avl[k].1, peak);
            }
            exact += 1;
        }
    }
    // The sampled rows of vanilla, plane, b737 and testdes.
    assert_eq!(exact, 38 + 56 + 41 + 33);
}

#[test]
fn force_is_perpendicular_to_the_bound_leg_and_linear_in_gamma() {
    let d = reference_solver("plane").unwrap();
    let flow = flow_of(&d);
    let (file, m) = load("plane");
    let width = widths(&m);
    let circ = Circulation {
        gam: d.gam_state.iter().map(|g| g.0).collect(),
        gam_u: std::array::from_fn(|u| d.gam_state.iter().map(|g| g.1[u]).collect()),
        gam_d: d.gam_d_state.clone(),
        gam_g: d.gam_g_state.clone(),
    };
    let mut nonzero = 0;
    for (k, &(row, _, _)) in d.dcp.iter().enumerate() {
        let i = row - 1;
        let v = &m.vortices[i];
        let (gam_d, gam_g, vd, vg) = avl_state(&d, i, k);
        let mut s = VortexState {
            gam: circ.gam[i],
            gam_u: std::array::from_fn(|u| circ.gam_u[u][i]),
            gam_d: &gam_d,
            gam_g: &gam_g,
            induced: v3(d.vel[i].1),
            induced_u: std::array::from_fn(|u| v3(d.vel_u[u][k].2)),
            induced_d: &vd,
            induced_g: &vg,
        };
        let f = vortex_force(v, width[i], &flow, file.header.xyz_ref, &s);
        let g = Vec3::new(
            v.right.x - v.left.x,
            v.right.y - v.left.y,
            v.right.z - v.left.z,
        );
        let fg = f.force.x * g.x + f.force.y * g.y + f.force.z * g.z;
        let size = (f.force.x.abs() + f.force.y.abs() + f.force.z.abs())
            * (g.x.abs() + g.y.abs() + g.z.abs());
        assert!(fg.abs() <= 1e-14 * size, "row {row}: FGAM . G = {fg:e}");
        nonzero += usize::from(size > 0.0);
        // Doubling GAM doubles FGAM and DCP exactly (a power of two).
        s.gam *= 2.0;
        let f2 = vortex_force(v, width[i], &flow, file.header.xyz_ref, &s);
        assert_eq!(f2.force.x, 2.0 * f.force.x, "row {row}");
        assert_eq!(f2.force.y, 2.0 * f.force.y, "row {row}");
        assert_eq!(f2.force.z, 2.0 * f.force.z, "row {row}");
        assert_eq!(f2.dcp, 2.0 * f.dcp, "row {row}");
    }
    assert_eq!(nonzero, d.dcp.len());
}
