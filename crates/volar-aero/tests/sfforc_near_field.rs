//! T356: SFFORC with AVL's near-field option `LNFLD_WV` on (`OPER`'s option
//! menu, `N`): the bound-leg forces use the total velocity `WV`, the
//! bodies' sources and doublets included, instead of the horseshoes' `VV`.
//!
//! - The samples with bodies (bd, supra, sub, supra-big): `DCP` and `DCP_U` with the
//!   option on equal the dump's `DCPN` rows (AVL's SFFORC called again with
//!   `LNFLD_WV = .TRUE.`) on every sampled row to 1e-10 of each array's
//!   peak, and differ from the default's rows.
//! - Without bodies the two options give the same forces bit for bit.

use volar_aero::{
    Circulation, Flow, NearField, UNITS, Velocities, body_velocities, control_unit_solutions,
    core_size, design_unit_solutions, gamsum, image_planes, normalwash_aic, prandtl_glauert,
    source_core, unit_solutions, velocity_matrices, velsum, vortex_forces, vortex_forces_with,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{EXTRA_SOLVER_CASES, SOLVER_CASES, SolverDump, reference_solver};

fn v3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

/// VOLAR's chain at the dump's flight state: the mesh, the dump, the
/// reference point, the circulation, the velocities and the flow.
fn chain(case: &str) -> (Mesh, SolverDump, [f64; 3], Circulation, Velocities, Flow) {
    let dir = volar_testdata::solver_case_dir(case);
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{case}: {e}"));
    let m = Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{case}: {e}"));
    let d = reference_solver(case).unwrap();
    let st = d.state.unwrap();
    let flow = Flow {
        vinf: v3(st.vinf),
        wrot: v3(st.wrot),
    };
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
    (m, d, r, circ, vel, flow)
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
fn near_field_loading_with_bodies_is_avls() {
    let mut checked = Vec::new();
    for case in SOLVER_CASES.iter().chain(&EXTRA_SOLVER_CASES) {
        let d = reference_solver(case).unwrap();
        if d.nbody == 0 {
            assert!(d.dcp_near.is_empty(), "{case}");
            continue;
        }
        let (m, d, r, circ, vel, flow) = chain(case);
        let f = vortex_forces_with(&m, &circ, &vel, &flow, r, NearField::Total);
        let rows: Vec<usize> = d.dcp_near.iter().map(|x| x.0 - 1).collect();
        assert_eq!(rows, d.dcp.iter().map(|x| x.0 - 1).collect::<Vec<_>>());
        close(
            &format!("{case}: DCP (LNFLD_WV)"),
            &rows.iter().map(|&i| f[i].dcp).collect::<Vec<_>>(),
            &d.dcp_near.iter().map(|x| x.1).collect::<Vec<_>>(),
        );
        for u in 0..UNITS {
            close(
                &format!("{case}: DCP_U({}) (LNFLD_WV)", u + 1),
                &rows.iter().map(|&i| f[i].dcp_u[u]).collect::<Vec<_>>(),
                &d.dcp_near.iter().map(|x| x.2[u]).collect::<Vec<_>>(),
            );
        }
        // The option matters: AVL's two loadings differ on some row by more
        // than the tolerance.
        let peak = d.dcp.iter().fold(0.0f64, |a, x| a.max(x.1.abs()));
        let diff = d
            .dcp
            .iter()
            .zip(&d.dcp_near)
            .fold(0.0f64, |a, (x, y)| a.max((x.1 - y.1).abs()));
        assert!(
            diff > 1e-6 * peak,
            "{case}: the option changes nothing ({diff:e})"
        );
        checked.push((*case, rows.len()));
    }
    assert_eq!(
        checked,
        [("bd", 39), ("supra", 39), ("sub", 100), ("supra-big", 41)]
    );
}

#[test]
fn without_bodies_both_options_agree_bit_for_bit() {
    let mut n = 0;
    for case in SOLVER_CASES.iter().chain(&EXTRA_SOLVER_CASES) {
        if reference_solver(case).unwrap().nbody > 0 {
            continue;
        }
        let (m, _, r, circ, vel, flow) = chain(case);
        let a = vortex_forces(&m, &circ, &vel, &flow, r);
        let b = vortex_forces_with(&m, &circ, &vel, &flow, r, NearField::Total);
        assert!(a == b, "{case}");
        n += 1;
    }
    assert_eq!(n, SOLVER_CASES.len() + EXTRA_SOLVER_CASES.len() - 4);
}
