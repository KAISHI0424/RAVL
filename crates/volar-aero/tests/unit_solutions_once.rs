//! T787 (improvement plan B1): the setup factors the influence matrix once.
//! `all_unit_solutions` gives the unit, control and design solutions from
//! one LU factorization, as AVL's `SETUP` and `GUCALC` do, where
//! `unit_solutions`, `control_unit_solutions` and `design_unit_solutions`
//! each factor the matrix again. The results must not move: on every
//! sample that loads and solves (bodies included, about the file's own
//! reference point) they equal the three functions' bit for bit, and a
//! singular matrix gives the same error.

use volar_aero::{
    LuError, all_unit_solutions, body_velocities, control_unit_solutions, core_size,
    design_unit_solutions, image_planes, normalwash_aic, prandtl_glauert, source_core,
    unit_solutions,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{runs_dir, sample_cases};

fn load(case: &str) -> Option<(volar_io::avl::AvlFile, Mesh)> {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).ok()?;
    let mesh = Mesh::from_avl(&file, &dir, latin1).ok()?;
    Some((file, mesh))
}

fn bits(v: &[f64]) -> Vec<u64> {
    v.iter().map(|x| x.to_bits()).collect()
}

#[test]
fn one_factorization_gives_every_solution_bit_for_bit() {
    let (mut samples, mut controls, mut designs, mut singular) = (0, 0, 0, 0);
    for case in sample_cases() {
        let Some((file, m)) = load(&case) else {
            continue;
        };
        let Ok(beta) = prandtl_glauert(file.header.mach) else {
            continue;
        };
        let planes = image_planes(&file.header);
        let aic = normalwash_aic(&m, beta, &planes, &core_size(&file.header));
        let r = file.header.xyz_ref;
        let wc = (!m.bodies.is_empty()).then(|| {
            body_velocities(
                &m,
                beta,
                &planes,
                source_core(&file.header),
                Vec3::new(r[0], r[1], r[2]),
            )
            .at_control
        });
        let bodies = wc.as_deref();
        let all = all_unit_solutions(&m, &aic, r, bodies);
        let g0 = unit_solutions(&m, &aic, r, bodies);
        match (&all, &g0) {
            (Err(a), Err(b)) => {
                assert_eq!(a, b, "{case}");
                singular += 1;
                continue;
            }
            (Ok(_), Ok(_)) => {}
            _ => panic!("{case}: {all:?} vs {g0:?}"),
        }
        let (all, g0) = (all.unwrap(), g0.unwrap());
        let gd = control_unit_solutions(&m, &aic, r, bodies).unwrap();
        let gg = design_unit_solutions(&m, &aic, r, bodies).unwrap();
        assert_eq!((all.gd.len(), all.gg.len()), (m.n_controls, m.n_designs));
        for (a, b) in all.g0.iter().zip(&g0) {
            assert_eq!(bits(a), bits(b), "{case}: unit solutions");
        }
        for (x, y) in all.gd.iter().zip(&gd).chain(all.gg.iter().zip(&gg)) {
            for (a, b) in x.iter().zip(y) {
                assert_eq!(bits(a), bits(b), "{case}: control or design solutions");
            }
        }
        samples += 1;
        controls += m.n_controls;
        designs += m.n_designs;
    }
    eprintln!("{samples} samples, {controls} controls, {designs} designs, {singular} singular");
    assert!(samples >= 50, "only {samples} samples solved");
    assert!(controls > 0 && designs > 0);
}

#[test]
fn a_singular_matrix_gives_the_same_error() {
    // Vanilla's matrix with one row a copy of another is singular.
    let (file, m) = load("vanilla").unwrap();
    let mut aic = normalwash_aic(
        &m,
        1.0,
        &image_planes(&file.header),
        &core_size(&file.header),
    );
    let n = aic.n;
    let (first, rest) = aic.matrix.split_at_mut(n);
    rest[..n].copy_from_slice(first);
    let r = file.header.xyz_ref;
    let one: LuError = unit_solutions(&m, &aic, r, None).expect_err("a repeated row is singular");
    assert_eq!(
        all_unit_solutions(&m, &aic, r, None).expect_err("singular"),
        one
    );
    assert_eq!(
        control_unit_solutions(&m, &aic, r, None).expect_err("singular"),
        one
    );
}

/// T1292: with the factors built beforehand, `all_unit_solutions_from_lu`
/// gives `all_unit_solutions`' vectors bit for bit, on one thread and on
/// many (each right-hand side is solved alone), and refuses factors of
/// another size.
#[test]
fn stored_factors_give_the_same_solutions_on_any_thread_count() {
    use volar_aero::{Lu, all_unit_solutions_from_lu};
    for case in ["b737", "vanilla", "supra"] {
        let (file, m) = load(case).unwrap();
        let aic = normalwash_aic(
            &m,
            prandtl_glauert(file.header.mach).unwrap(),
            &image_planes(&file.header),
            &core_size(&file.header),
        );
        let r = file.header.xyz_ref;
        let want = all_unit_solutions(&m, &aic, r, None).unwrap();
        let lu = Lu::from_rows(aic.n, &aic.matrix).unwrap();
        for threads in [1, 3] {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap();
            let got = pool
                .install(|| all_unit_solutions_from_lu(&m, &aic, &lu, r, None))
                .unwrap();
            assert_eq!(got.warning, want.warning, "{case}");
            assert_eq!(
                (got.gd.len(), got.gg.len()),
                (m.n_controls, m.n_designs),
                "{case}"
            );
            let all = |s: &volar_aero::UnitSolutions| -> Vec<Vec<u64>> {
                s.g0.iter()
                    .chain(s.gd.iter().flatten())
                    .chain(s.gg.iter().flatten())
                    .map(|v| bits(v))
                    .collect()
            };
            assert_eq!(all(&got), all(&want), "{case} on {threads} threads");
        }
    }
    // Factors of another matrix size.
    let (file, m) = load("vanilla").unwrap();
    let aic = normalwash_aic(
        &m,
        1.0,
        &image_planes(&file.header),
        &core_size(&file.header),
    );
    let small = Lu::from_rows(1, &[2.0]).unwrap();
    assert_eq!(
        all_unit_solutions_from_lu(&m, &aic, &small, file.header.xyz_ref, None).unwrap_err(),
        LuError::RhsLength {
            expected: 1,
            got: aic.n
        }
    );
}
