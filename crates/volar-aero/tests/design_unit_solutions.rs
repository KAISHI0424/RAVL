//! T315: the unit solutions' design derivatives `GAM_U_G` (AVL's GUCALC:
//! right-hand sides `-ENC_G . VUNIT`, the same unit velocities as
//! `GAM_U_0`, bodies included) equal AVL 3.52's
//! (`reference/outputs/<case>/solver.txt`) to 1e-10 of each variable's and
//! unit's largest value, for every design variable, unit and vortex of
//! `testdes` (5 variables) and `supra` (1, with a body and 4 controls); every
//! row's residual is at round-off of its own terms. The samples without
//! design variables get none.

use volar_aero::{
    UNITS, body_velocities, core_size, design_unit_rhs, design_unit_solutions, image_planes,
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

/// The AIC matrix and `WCSRD_U` (when the sample has bodies) of a sample.
fn setup(file: &volar_io::avl::AvlFile, m: &Mesh) -> (volar_aero::Aic, Option<Vec<Vec3>>) {
    let beta = prandtl_glauert(file.header.mach).unwrap();
    let planes = image_planes(&file.header);
    let aic = normalwash_aic(m, beta, &planes, &core_size(&file.header));
    let r = file.header.xyz_ref;
    let wc = body_velocities(
        m,
        beta,
        &planes,
        source_core(&file.header),
        Vec3::new(r[0], r[1], r[2]),
    )
    .at_control;
    (aic, (!m.bodies.is_empty()).then_some(wc))
}

#[test]
fn every_design_derivative_is_avls() {
    let (mut values, mut nonzero, mut with_designs) = (0, 0, Vec::new());
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        assert_eq!(m.n_designs, d.ndesign, "{case}");
        assert_eq!(d.gam_g.len(), d.ndesign, "{case}");
        let (aic, wc) = setup(&file, &m);
        assert_eq!(wc.is_some(), d.nbody > 0, "{case}");
        let bodies = wc.as_deref();
        let r = file.header.xyz_ref;
        let gg = design_unit_solutions(&m, &aic, r, bodies).unwrap();
        assert_eq!(gg.len(), d.ndesign, "{case}");
        if d.ndesign > 0 {
            with_designs.push(case);
        }
        for (n, (ours, avl)) in gg.iter().zip(&d.gam_g).enumerate() {
            let rhs = design_unit_rhs(&m, &aic.lvnc, r, bodies, n);
            for u in 0..UNITS {
                let peak = avl.iter().fold(0.0f64, |a, g| a.max(g[u].abs()));
                for (j, (g, w)) in ours[u].iter().zip(avl).enumerate() {
                    assert!(
                        (g - w[u]).abs() <= 1e-10 * peak,
                        "{case}: design {}, unit {u}, vortex {}: {g:e} vs {:e}",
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
                        "{case}: design {}, unit {u}, row {}",
                        n + 1,
                        i + 1
                    );
                }
            }
        }
    }
    assert_eq!(with_designs, ["testdes", "supra"]);
    // 5 x 128 + 1 x 604 vortex-variable pairs, 6 units.
    assert_eq!(values, (5 * 128 + 604) * UNITS);
    assert!(nonzero > values / 3, "{nonzero} of {values}");
}

/// Mutation checks on `supra`: the design right-hand sides are built from
/// `ENC_G` (not `ENV_G`, nor a scaled `ENC_G`), see the bodies' `WCSRD_U`,
/// and are zero on rows without a V.n equation or without `ENC_G`; each
/// wrong input changes the solution beyond the 1e-10 the
/// dump check allows.
#[test]
fn design_right_hand_sides_follow_gucalc() {
    let (file, m) = load("supra");
    let d = reference_solver("supra").unwrap();
    let (aic, wc) = setup(&file, &m);
    let bodies = wc.as_deref();
    let r = file.header.xyz_ref;
    let base = design_unit_rhs(&m, &aic.lvnc, r, bodies, 0);
    // Without the body terms the right-hand sides differ.
    assert_ne!(design_unit_rhs(&m, &aic.lvnc, r, None, 0), base);
    let far = |mesh: &Mesh| {
        let g = design_unit_solutions(mesh, &aic, r, bodies).unwrap();
        (0..UNITS).any(|u| {
            let peak = d.gam_g[0].iter().fold(0.0f64, |a, w| a.max(w[u].abs()));
            g[0][u]
                .iter()
                .zip(&d.gam_g[0])
                .any(|(x, w)| (x - w[u]).abs() > 1e-10 * peak)
        })
    };
    assert!(!far(&m), "the unchanged mesh matches");
    let mut env = m.clone();
    for v in &mut env.vortices {
        v.normal_control_g = v.normal_vortex_g.clone();
    }
    assert!(far(&env), "ENV_G in place of ENC_G");
    let mut half = m.clone();
    for v in &mut half.vortices {
        for g in &mut v.normal_control_g {
            *g = Vec3::new(g.x * 0.5, g.y * 0.5, g.z * 0.5);
        }
    }
    assert!(far(&half), "half of ENC_G");
    // Rows without a V.n equation, and rows whose ENC_G is zero, are zero.
    for (i, v) in m.vortices.iter().enumerate() {
        if !aic.lvnc[i] {
            assert!((0..UNITS).all(|u| base[u][i] == 0.0), "row {}", i + 1);
        }
        if v.normal_control_g[0] == Vec3::ZERO {
            assert!((0..UNITS).all(|u| base[u][i] == 0.0), "row {}", i + 1);
        }
    }
}

#[test]
#[should_panic(expected = "design 1 of 1")]
fn a_design_variable_past_the_last_panics() {
    let (file, m) = load("supra");
    let (aic, _) = setup(&file, &m);
    design_unit_rhs(&m, &aic.lvnc, file.header.xyz_ref, None, 1);
}
