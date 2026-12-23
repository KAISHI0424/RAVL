//! T313, T314: the unit-solution circulations `GAM_U_0` (AVL's `GUCALC`)
//! for the solver samples (`vanilla`, `plane`, `b737` at Mach 0.78 with
//! no-wake rows, `bd` and `supra` with a body, whose `WCSRD_U` enter the
//! right-hand sides, and `testdes`) equal AVL 3.52's (`reference/outputs/<case>/solver.txt`, T077) to
//! 1e-10 of each unit's largest circulation, on every vortex and all six
//! units; VOLAR's LU solve leaves a residual below 1e-12 of each row's size;
//! and the right-hand sides behave as GUCALC's (zero on no-wake rows, zero
//! where the surface ignores the freestream, linear in XYZREF).

use volar_aero::{
    UNITS, body_velocities, core_size, image_planes, normalwash_aic, prandtl_glauert, source_core,
    unit_rhs, unit_solutions,
};
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{EXTRA_SOLVER_CASES, SOLVER_CASES, noise_unit_floor, reference_solver};

fn load(case: &str) -> (volar_io::avl::AvlFile, Mesh) {
    let dir = volar_testdata::solver_case_dir(case);
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{case}: {e}"));
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{case}: {e}"));
    (file, mesh)
}

/// The unit-solution checks of one sample. A unit whose circulation AVL
/// gives as exactly zero everywhere must be exactly zero in VOLAR too; the
/// others agree to 1e-10 of their peak. Returns the units that are zero.
fn check_units(case: &str) -> Vec<usize> {
    let mut zero_units = Vec::new();
    {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let beta = prandtl_glauert(file.header.mach).unwrap();
        let aic = normalwash_aic(
            &m,
            beta,
            &image_planes(&file.header),
            &core_size(&file.header),
        );
        assert_eq!(d.xyzref, file.header.xyz_ref, "{case}");
        let r = file.header.xyz_ref;
        let wc = body_velocities(
            &m,
            beta,
            &image_planes(&file.header),
            source_core(&file.header),
            volar_geom::Vec3::new(r[0], r[1], r[2]),
        )
        .at_control;
        assert_eq!(
            d.nbody > 0,
            wc.iter().any(|w| *w != volar_geom::Vec3::ZERO),
            "{case}"
        );
        let bodies = (d.nbody > 0).then_some(wc.as_slice());
        let gam = unit_solutions(&m, &aic, r, bodies).unwrap();
        let rhs = unit_rhs(&m, &aic.lvnc, r, bodies);
        if bodies.is_some() {
            // Without the body terms the right-hand sides differ.
            assert_ne!(unit_rhs(&m, &aic.lvnc, r, None), rhs, "{case}");
        }
        let largest = d
            .gam
            .iter()
            .flat_map(|g| g.iter())
            .fold(0.0f64, |a, x| a.max(x.abs()));
        for u in 0..UNITS {
            let peak = d.gam.iter().fold(0.0f64, |a, g| a.max(g[u].abs()));
            // Off glibc, a unit of rounding noise (h's side velocity) is
            // checked against Kaishi's absolute floor (T820).
            let tol = match noise_unit_floor(peak, largest) {
                Some(floor) if !volar_testdata::GLIBC_MATH => floor,
                _ => 1e-10 * peak,
            };
            // The flat, untwisted testdes wing (on its symmetry plane) has
            // no circulation for unit u, v and r; AVL's are exactly zero
            // there, and so must VOLAR's be (tolerance 0).
            if peak == 0.0 {
                zero_units.push(u);
            }
            for (j, (g, w)) in gam[u].iter().zip(&d.gam).enumerate() {
                assert!(
                    (g - w[u]).abs() <= tol,
                    "{case}: unit {u}, vortex {}: {g:e} vs {:e}",
                    j + 1,
                    w[u]
                );
            }
            for (i, b) in rhs[u].iter().enumerate() {
                let (mut ax, mut size) = (0.0, b.abs());
                for (a, g) in aic.row(i).iter().zip(&gam[u]) {
                    ax += a * g;
                    size += (a * g).abs();
                }
                assert!(
                    (ax - b).abs() <= 1e-12 * size.max(1e-300),
                    "{case}: unit {u}, row {}: {:e} of {:e}",
                    i + 1,
                    (ax - b).abs(),
                    size
                );
            }
        }
    }
    zero_units
}

#[test]
fn every_solver_samples_unit_solutions_are_avls() {
    let zero: Vec<(&str, Vec<usize>)> = SOLVER_CASES.iter().map(|c| (*c, check_units(c))).collect();
    // Only the flat, untwisted testdes wing on its symmetry plane has units
    // (u, v and r) with no circulation at all.
    assert_eq!(
        zero,
        [
            ("vanilla", vec![]),
            ("plane", vec![]),
            ("bd", vec![]),
            ("b737", vec![]),
            ("testdes", vec![0, 1, 5]),
            ("supra", vec![])
        ]
    );
}

/// T815, T816, T817: the same checks on the samples AVL solves without
/// trim (up to 1618 vortices).
#[test]
fn every_extra_samples_unit_solutions_are_avls() {
    let zero: Vec<(&str, Vec<usize>)> = EXTRA_SOLVER_CASES
        .iter()
        .map(|c| (*c, check_units(c)))
        .collect();
    // Flat, untwisted wings on their symmetry plane (circle, ellip, h0...)
    // carry nothing for u, v and r; btest and sample nothing for u.
    let (none, u, uvr) = (vec![], vec![0], vec![0, 1, 5]);
    assert_eq!(
        zero,
        [
            ("btest", u.clone()),
            ("btest2", none.clone()),
            ("circle", uvr.clone()),
            ("ellip", uvr.clone()),
            ("ellip2", uvr.clone()),
            ("h0", uvr.clone()),
            ("h05", uvr.clone()),
            ("h10", uvr.clone()),
            ("h20", uvr.clone()),
            ("har", vec![1]),
            ("hers", none.clone()),
            ("hers-zimg05", none.clone()),
            ("hers-zsym05", none.clone()),
            ("hershey", uvr.clone()),
            ("sample", u),
            ("square", uvr.clone()),
            ("sub", none.clone()),
            ("sweeptest", uvr.clone()),
            ("test", none.clone()),
            ("vanilla2", none.clone()),
            ("wing", none.clone()),
            ("asond", none.clone()),
            ("asondnaca", none.clone()),
            ("al", none.clone()),
            ("allegro", none.clone()),
            ("h03", uvr.clone()),
            ("suprabad", none.clone()),
            ("longwing", vec![1]),
            ("ow", none.clone()),
            ("h6", vec![1]),
            ("ttest", none.clone()),
            ("ttest0cam", none.clone()),
            ("ellipg", uvr),
            ("d81", none.clone()),
            ("supra-big", none.clone()),
            ("hers-gp10", none.clone()),
            ("d81t", none.clone()),
            ("h", none.clone()),
            ("gap", none.clone()),
            ("vanilla-m03", none.clone()),
            ("vanilla-m06", none.clone()),
            ("vanilla-m08", none)
        ]
    );
}

#[test]
fn right_hand_sides_follow_gucalc() {
    let (file, m) = load("b737");
    let aic = normalwash_aic(
        &m,
        prandtl_glauert(file.header.mach).unwrap(),
        &image_planes(&file.header),
        &core_size(&file.header),
    );
    let r0 = [0.0; 3];
    let rhs = unit_rhs(&m, &aic.lvnc, r0, None);
    for (i, v) in m.vortices.iter().enumerate() {
        let e = v.normal_control;
        if !aic.lvnc[i] {
            assert!(
                (0..UNITS).all(|u| rhs[u][i] == 0.0),
                "no-wake row {}",
                i + 1
            );
            continue;
        }
        // Unit freestream: -ENC.
        assert_eq!([rhs[0][i], rhs[1][i], rhs[2][i]], [-e.x, -e.y, -e.z]);
    }
    // Moving XYZREF by d changes the rotation right-hand sides by
    // -ENC . (-d x e_u) and leaves the freestream ones alone.
    let d = [0.5, -1.25, 2.0];
    let moved = unit_rhs(&m, &aic.lvnc, d, None);
    for (i, v) in m.vortices.iter().enumerate() {
        for u in 0..3 {
            assert_eq!(moved[u][i], rhs[u][i]);
        }
        if !aic.lvnc[i] {
            continue;
        }
        let e = v.normal_control;
        let shift = [
            -(e.y * -d[2] + e.z * d[1]),
            -(e.x * d[2] + e.z * -d[0]),
            -(e.x * -d[1] + e.y * d[0]),
        ];
        for u in 0..3 {
            let got = moved[3 + u][i] - rhs[3 + u][i];
            assert!(
                (got - shift[u]).abs() <= 1e-12 * 100.0,
                "row {}, unit {}",
                i + 1,
                u + 3
            );
        }
    }
    // A surface that ignores the freestream (NOALBE) gets zero right-hand
    // sides.
    let mut m2 = m.clone();
    for v in &mut m2.vortices {
        v.sees_freestream = false;
    }
    let z = unit_rhs(&m2, &aic.lvnc, r0, None);
    assert!(z.iter().flatten().all(|&x| x == 0.0));
}
