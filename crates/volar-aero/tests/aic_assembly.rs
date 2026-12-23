//! T078: the normalwash AIC matrix VOLAR assembles equals AVL 3.52's, as
//! `SETUP` builds it before `LUDCMP` (`reference/outputs/<case>/solver.txt`,
//! T077), for `vanilla`, `plane`, `bd` and `b737` (Mach 0.78, no-wake
//! surfaces): every `LVNC` flag exactly; every row's sum (added in order)
//! and diagonal, and every entry of the printed rows, bit for bit on Linux
//! and within 1e-12 of the row's size elsewhere. The parallel assembly is
//! bit-identical to the serial one.

use volar_aero::{core_size, image_planes, normalwash_aic, normalwash_aic_serial, prandtl_glauert};
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{EXTRA_SOLVER_CASES, SOLVER_CASES, reference_solver};

fn load(case: &str) -> (volar_io::avl::AvlFile, Mesh) {
    let dir = volar_testdata::solver_case_dir(case);
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{case}: {e}"));
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{case}: {e}"));
    (file, mesh)
}

fn same(case: &str, what: &str, got: f64, want: f64, scale: f64) {
    let ok = if volar_testdata::GLIBC_MATH {
        got.to_bits() == want.to_bits()
    } else {
        (got - want).abs() <= 1e-12 * scale
    };
    assert!(ok, "{case}: {what}: {got:e} vs {want:e}");
}

/// The AIC checks of one sample; returns the number of values compared.
fn check_aic(case: &str) -> usize {
    let mut values = 0;
    {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let beta = prandtl_glauert(file.header.mach).unwrap();
        assert_eq!(beta.to_bits(), d.betm.to_bits(), "{case}: BETM");
        let planes = image_planes(&file.header);
        let core = core_size(&file.header);
        let a = normalwash_aic(&m, beta, &planes, &core);
        assert_eq!(a.n, d.nvor, "{case}");
        assert_eq!(a.lvnc, d.lvnc, "{case}: LVNC");
        for i in 0..a.n {
            let row = a.row(i);
            let scale = row.iter().map(|x| x.abs()).sum::<f64>().max(1.0);
            let sum = row.iter().fold(0.0, |s, x| s + x);
            same(
                case,
                &format!("row {} sum", i + 1),
                sum,
                d.row_sums[i],
                scale,
            );
            same(
                case,
                &format!("AICN({0},{0})", i + 1),
                row[i],
                d.diagonal[i],
                scale,
            );
            values += 2;
        }
        for (i1, want) in &d.rows {
            let row = a.row(i1 - 1);
            let scale = want.iter().map(|x| x.abs()).sum::<f64>().max(1.0);
            for (j, (g, w)) in row.iter().zip(want).enumerate() {
                same(case, &format!("AICN({i1},{})", j + 1), *g, *w, scale);
                values += 1;
            }
        }
        let serial = normalwash_aic_serial(&m, beta, &planes, &core);
        assert!(
            serial
                .matrix
                .iter()
                .zip(&a.matrix)
                .all(|(s, p)| s.to_bits() == p.to_bits())
                && serial.lvnc == a.lvnc,
            "{case}: parallel and serial differ"
        );
    }
    values
}

#[test]
fn every_solver_samples_aic_is_avls() {
    let values: usize = SOLVER_CASES.iter().map(|c| check_aic(c)).sum();
    // Row sums and diagonals of 294 + 56 + 484 + 1505 + 128 + 604 rows, and
    // the printed rows: 38 x 294, 56 x 56, 39 x 484, 41 x 1505, 33 x 128 and
    // 39 x 604 entries.
    assert_eq!(
        values,
        2 * (294 + 56 + 484 + 1505 + 128 + 604)
            + 38 * 294
            + 56 * 56
            + 39 * 484
            + 41 * 1505
            + 33 * 128
            + 39 * 604
    );
}

/// Mutation checks: a wrong Mach number, an extra image plane, a wrong
/// core size or a dropped no-wake row each change the matrix.
#[test]
fn each_input_matters() {
    let (file, m) = load("b737");
    let beta = prandtl_glauert(file.header.mach).unwrap();
    let planes = image_planes(&file.header);
    let core = core_size(&file.header);
    let base = normalwash_aic(&m, beta, &planes, &core);
    let differs = |b: &volar_aero::Aic| b.matrix != base.matrix;
    assert!(differs(&normalwash_aic(&m, 1.0, &planes, &core)));
    let mut p = planes;
    // b737 is built with YDUPLICATE (iYsym 0): add a y image plane.
    assert_eq!(planes.iysym, 0);
    p.iysym = 1;
    assert!(differs(&normalwash_aic(&m, beta, &p, &core)));
    // b737's surfaces share one component, so the core size shows on
    // vanilla, whose surfaces are separate components.
    let (vf, vm) = load("vanilla");
    let (vp, vc) = (image_planes(&vf.header), core_size(&vf.header));
    let mut c = vc;
    c.width_fraction = 1.0;
    assert_ne!(
        normalwash_aic(&vm, 1.0, &vp, &c).matrix,
        normalwash_aic(&vm, 1.0, &vp, &vc).matrix
    );
    let mut all_wake = m.clone();
    for s in &mut all_wake.surfaces {
        s.sheds_wake = true;
    }
    let b = normalwash_aic(&all_wake, beta, &planes, &core);
    assert!(differs(&b) && b.lvnc.iter().all(|&x| x));
    assert_eq!(base.lvnc.iter().filter(|&&x| !x).count(), 5);
}

/// T815, T816, T817: the same checks on the samples AVL solves without
/// trim (up to 1618 vortices).
#[test]
fn every_extra_samples_aic_is_avls() {
    let values: Vec<usize> = EXTRA_SOLVER_CASES.iter().map(|c| check_aic(c)).collect();
    // Per sample: 2 per row (sum, diagonal) plus the printed rows' entries.
    assert_eq!(
        values,
        [
            2024, 2024, 5328, 9408, 9408, 2600, 2600, 2600, 2600, 2600, 2600, 10200, 2600, 2600,
            11115, 4480, 10200, 11232, 11760, 8514, 8064, 14784, 14784, 16810, 16810, 21000, 24764,
            27520, 27720, 32256, 32508, 32508, 41280, 44634, 60114, 66650, 69574, 32256, 46440,
            11760, 11760, 11760
        ]
    );
}
