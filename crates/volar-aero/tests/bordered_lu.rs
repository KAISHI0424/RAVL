//! T1607 (plan B8b): `BorderedLu` factors a matrix's fixed block once and
//! solves a matrix whose moving rows and columns changed through the
//! Schur complement. Its solutions equal a full `Lu` solve to 1e-10 of
//! the solution's peak on random well-conditioned matrices and on b737's
//! AIC after the fin moves (every unit and control right-hand side); bad
//! input is refused with exact errors.

use proptest::prelude::*;
use volar_aero::unit::{control_unit_rhs, unit_rhs};
use volar_aero::{
    BorderError, BorderedLu, Lu, LuError, changed_vortices, core_size, image_planes,
    normalwash_aic, prandtl_glauert,
};
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, model_value, set_model_value};
use volar_testdata::runs_dir;

fn close_to_full(n: usize, rows: &[f64], got: &[f64], b: &[f64]) -> f64 {
    let want = Lu::from_rows(n, rows).unwrap().solve(b).unwrap();
    let peak = want.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    got.iter()
        .zip(&want)
        .map(|(g, w)| (g - w).abs() / peak)
        .fold(0.0, f64::max)
}

/// A diagonally dominant matrix from `seed` values.
fn matrix(n: usize, vals: &[f64]) -> Vec<f64> {
    let mut a: Vec<f64> = (0..n * n)
        .map(|k| vals[k % vals.len()] * (1.0 + (k % 7) as f64 * 0.1))
        .collect();
    for i in 0..n {
        let off: f64 = (0..n).filter(|&j| j != i).map(|j| a[i * n + j].abs()).sum();
        a[i * n + i] = off + 1.0 + vals[i % vals.len()].abs();
    }
    a
}

proptest! {
    #[test]
    fn random_moves_equal_a_full_solve(
        n in 2usize..24,
        vals in prop::collection::vec(-1.0f64..1.0, 8..32),
        pick in prop::collection::vec(any::<bool>(), 24),
        new_vals in prop::collection::vec(-1.0f64..1.0, 8..32),
        b in prop::collection::vec(-10.0f64..10.0, 24),
    ) {
        let moving: Vec<usize> = (0..n).filter(|&i| pick[i]).rev().collect();
        let a = matrix(n, &vals);
        let bl = BorderedLu::new(n, &a, &moving).unwrap();
        // New moving rows and columns, still diagonally dominant.
        let fresh = matrix(n, &new_vals);
        let mut a2 = a.clone();
        for &k in &moving {
            for j in 0..n {
                a2[k * n + j] = fresh[k * n + j];
                a2[j * n + k] = fresh[j * n + k];
            }
        }
        for i in 0..n {
            let off: f64 = (0..n).filter(|&j| j != i).map(|j| a2[i * n + j].abs()).sum();
            if moving.contains(&i) {
                a2[i * n + i] = off + 1.0;
            } else {
                prop_assume!(a2[i * n + i] > off);
            }
        }
        let solver = bl.update(&a2).unwrap();
        let b = &b[..n];
        let got = solver.solve(b).unwrap();
        prop_assert!(close_to_full(n, &a2, &got, b) <= 1e-10);
    }
}

fn load(name: &str) -> AvlFile {
    volar_io::case::load(&runs_dir().join(format!("{name}.avl")))
        .unwrap()
        .avl
}

#[test]
fn b737_fin_move_equals_a_full_solve() {
    let file = load("b737");
    let m0 = Mesh::from_avl(&file, &runs_dir(), false).unwrap();
    let mut moved = file.clone();
    let x = model_value(&file, "Fin.translate_x").unwrap();
    set_model_value(&mut moved, "Fin.translate_x", x + 0.4).unwrap();
    let m1 = Mesh::from_avl(&moved, &runs_dir(), false).unwrap();
    let h = &file.header;
    let beta = prandtl_glauert(h.mach).unwrap();
    let (planes, core) = (image_planes(h), core_size(h));
    let a0 = normalwash_aic(&m0, beta, &planes, &core);
    let a1 = normalwash_aic(&m1, beta, &planes, &core);
    let changed = changed_vortices(&m0, &m1).unwrap();
    assert_eq!(changed.len(), 77);
    let bl = BorderedLu::new(a0.n, &a0.matrix, &changed).unwrap();
    assert_eq!(bl.dim(), a0.n);
    assert_eq!(bl.moving(), changed);
    let solver = bl.update(&a1.matrix).unwrap();
    let mut rhs: Vec<Vec<f64>> = unit_rhs(&m1, &a1.lvnc, h.xyz_ref, None)
        .into_iter()
        .collect();
    for c in 0..m1.n_controls {
        rhs.extend(control_unit_rhs(&m1, &a1.lvnc, h.xyz_ref, None, c));
    }
    assert!(rhs.len() >= 6 * 4, "{}", rhs.len());
    let mut worst = 0.0f64;
    for b in &rhs {
        if b.iter().all(|x| *x == 0.0) {
            continue;
        }
        let got = solver.solve(b).unwrap();
        worst = worst.max(close_to_full(a1.n, &a1.matrix, &got, b));
    }
    assert!(worst <= 1e-10, "{worst:e}");
    // The old matrix through the same factors is the old solve too.
    let back = bl.update(&a0.matrix).unwrap();
    let got = back.solve(&rhs[0]).unwrap();
    assert!(close_to_full(a0.n, &a0.matrix, &got, &rhs[0]) <= 1e-10);
}

#[test]
fn bad_input_is_refused() {
    let n = 4;
    let a = matrix(n, &[0.3, -0.2, 0.5, 0.1]);
    assert_eq!(
        BorderedLu::new(n, &a, &[1, 4]).unwrap_err(),
        BorderError::Index { index: 4, n: 4 }
    );
    assert_eq!(
        BorderedLu::new(n, &a, &[2, 0, 2]).unwrap_err(),
        BorderError::Repeated { index: 2 }
    );
    assert_eq!(
        BorderedLu::new(n, &a[..15], &[1]).unwrap_err(),
        BorderError::Size {
            expected: 16,
            got: 15
        }
    );
    // A zero fixed block: its first column is reported in matrix indices.
    let mut z = a.clone();
    for i in [0, 2, 3] {
        for j in [0, 2, 3] {
            z[i * n + j] = 0.0;
        }
    }
    assert_eq!(
        BorderedLu::new(n, &z, &[1]).unwrap_err(),
        BorderError::Fixed(LuError::Singular { column: 0 })
    );
    let bl = BorderedLu::new(n, &a, &[1]).unwrap();
    let mut changed = a.clone();
    changed[2 * n + 3] = f64::from_bits(changed[2 * n + 3].to_bits() + 1);
    assert_eq!(
        bl.update(&changed).unwrap_err(),
        BorderError::FixedChanged { row: 2, col: 3 }
    );
    assert_eq!(
        bl.update(&changed).unwrap_err().to_string(),
        "entry (3, 4) of the fixed block changed; refactor instead"
    );
    assert_eq!(
        bl.update(&a[..9]).unwrap_err(),
        BorderError::Size {
            expected: 16,
            got: 9
        }
    );
    // A moving column of zeros off its row and a zero diagonal: Y = 0 and
    // S = A_11 = 0 exactly.
    let mut sing = a.clone();
    for i in [0, 1, 2, 3] {
        sing[i * n + 1] = 0.0;
    }
    let e = bl.update(&sing).unwrap_err();
    assert!(
        matches!(e, BorderError::Schur(LuError::Singular { column: 0 })),
        "{e:?}"
    );
    let s = bl.update(&a).unwrap();
    assert_eq!(
        s.solve(&[1.0; 3]).unwrap_err(),
        LuError::RhsLength {
            expected: 4,
            got: 3
        }
    );
    // Nothing moving: the fixed block's own solve.
    let all = BorderedLu::new(n, &a, &[]).unwrap();
    let b = [1.0, -2.0, 0.5, 3.0];
    let got = all.update(&a).unwrap().solve(&b).unwrap();
    assert!(close_to_full(n, &a, &got, &b) <= 1e-14);
    // Everything moving: the Schur complement is the matrix.
    let every = BorderedLu::new(n, &a, &[3, 1, 0, 2]).unwrap();
    let got = every.update(&a).unwrap().solve(&b).unwrap();
    assert!(close_to_full(n, &a, &got, &b) <= 1e-14);
}
