//! T080: the unit solutions' control derivatives `GAM_U_D` (AVL's GUCALC:
//! right-hand sides `-ENC_D . VUNIT`, the same unit velocities as
//! `GAM_U_0`, bodies included) equal AVL 3.52's
//! (`reference/outputs/<case>/solver.txt`, T077) to 1e-10 of each control's
//! and unit's largest value, for every control, unit and vortex of
//! `vanilla` (4 controls), `plane` (3), `bd` (2), `b737` (5) and `supra`
//! (4, with a body); every
//! row's residual is at round-off of its own terms.

use volar_aero::{
    UNITS, body_velocities, control_unit_rhs, control_unit_solutions, core_size, image_planes,
    normalwash_aic, prandtl_glauert, source_core,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{SOLVER_CASES, reference_solver, runs_dir};

fn load(case: &str) -> (volar_io::avl::AvlFile, Mesh) {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{case}: {e}"));
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{case}: {e}"));
    (file, mesh)
}

#[test]
fn every_control_derivative_is_avls() {
    let (mut values, mut nonzero) = (0, 0);
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        assert_eq!(m.n_controls, d.ncontrol, "{case}");
        let beta = prandtl_glauert(file.header.mach).unwrap();
        let planes = image_planes(&file.header);
        let aic = normalwash_aic(&m, beta, &planes, &core_size(&file.header));
        let r = file.header.xyz_ref;
        let wc = body_velocities(
            &m,
            beta,
            &planes,
            source_core(&file.header),
            Vec3::new(r[0], r[1], r[2]),
        )
        .at_control;
        let bodies = (d.nbody > 0).then_some(wc.as_slice());
        let gd = control_unit_solutions(&m, &aic, r, bodies).unwrap();
        assert_eq!(gd.len(), d.ncontrol, "{case}");
        for (n, (ours, avl)) in gd.iter().zip(&d.gam_d).enumerate() {
            let rhs = control_unit_rhs(&m, &aic.lvnc, r, bodies, n);
            for u in 0..UNITS {
                let peak = avl.iter().fold(0.0f64, |a, g| a.max(g[u].abs()));
                for (j, (g, w)) in ours[u].iter().zip(avl).enumerate() {
                    assert!(
                        (g - w[u]).abs() <= 1e-10 * peak,
                        "{case}: control {}, unit {u}, vortex {}: {g:e} vs {:e}",
                        n + 1,
                        j + 1,
                        w[u]
                    );
                    values += 1;
                    nonzero += usize::from(w[u] != 0.0);
                }
                for (i, b) in rhs[u].iter().enumerate() {
                    let (mut ax, mut size) = (0.0, b.abs());
                    for (a, g) in aic.row(i).iter().zip(&ours[u]) {
                        ax += a * g;
                        size += (a * g).abs();
                    }
                    assert!(
                        (ax - b).abs() <= 1e-12 * size.max(1e-300),
                        "{case}: control {}, unit {u}, row {}",
                        n + 1,
                        i + 1
                    );
                }
            }
        }
    }
    // 4 x 294 + 3 x 56 + 2 x 484 + 5 x 1505 + 4 x 604 vortex-control pairs
    // (testdes has no controls), 6 units.
    assert_eq!(
        values,
        (4 * 294 + 3 * 56 + 2 * 484 + 5 * 1505 + 4 * 604) * UNITS
    );
    assert!(nonzero > values / 2, "{nonzero} of {values}");
}
