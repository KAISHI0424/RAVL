//! T1018: `volar_dyn::eispack::rg_eigenvalues` (BALANC, ELMHES and HQR
//! ported line by line) against AVL 3.52's EISPACK `RG` itself
//! (`tools/probes/rg`, data in `tests/data/probes/rg`): on the 30 systems
//! of the recorded MODE sessions and 24 random matrices (dense, sparse,
//! block-triangular, rotation blocks) every eigenvalue equals RG's bit
//! for bit and in RG's order. The routines use only `+ - * /`, `abs` and
//! `sqrt` (correctly rounded everywhere), so this holds on every system.
//! Also: `rg_order` puts any permutation of the eigenvalues back in RG's
//! order, and keeps only as many as it is given (AVL's tolerance drops
//! the small ones). `eigen::eigenvalues` and `eigenmodes` keep as many
//! eigenvalues as RG has above the tolerance, also where neutral states
//! form a chain (T3123), and as exact in any units of the states (T3139).

use volar_dyn::NSYS;
use volar_dyn::eigen::{Complex, ETOL, eigenmodes, eigenvalues};
use volar_dyn::eispack::{rg_eigenvalues, rg_order};
use volar_testdata::workspace_root;

fn data(name: &str) -> String {
    std::fs::read_to_string(workspace_root().join("tests/data/probes/rg").join(name))
        .unwrap()
        .replace("\r\n", "\n")
}

fn matrices() -> Vec<Vec<Vec<f64>>> {
    let rows: Vec<Vec<f64>> = data("matrices.txt")
        .lines()
        .map(|l| l.split_whitespace().map(|t| t.parse().unwrap()).collect())
        .collect();
    assert!(rows.iter().all(|r| r.len() == 12));
    assert_eq!(rows.len() % 12, 0);
    rows.chunks(12).map(<[Vec<f64>]>::to_vec).collect()
}

/// RG's eigenvalues of each matrix, in its order.
fn rg() -> Vec<Vec<(f64, f64)>> {
    let mut out = Vec::new();
    for line in data("rg.txt").lines() {
        if line.starts_with("listing") {
            assert!(line.ends_with("ierr  0"), "{line}");
            out.push(Vec::new());
        } else {
            let v: Vec<f64> = line
                .split_whitespace()
                .map(|t| t.replace(['E', 'e'], "e").parse().unwrap())
                .collect();
            out.last_mut().unwrap().push((v[0], v[1]));
        }
    }
    out
}

#[test]
fn eigenvalues_equal_eispack_bit_for_bit() {
    let (ms, want) = (matrices(), rg());
    assert_eq!(ms.len(), 54);
    assert_eq!(want.len(), 54);
    let mut complex = 0;
    let mut isolated = 0;
    for (k, (m, w)) in ms.iter().zip(&want).enumerate() {
        let got = rg_eigenvalues(m).unwrap();
        assert_eq!(got.len(), 12);
        for (i, (g, e)) in got.iter().zip(w).enumerate() {
            assert_eq!(
                (g.0.to_bits(), g.1.to_bits()),
                (e.0.to_bits(), e.1.to_bits()),
                "matrix {k} eigenvalue {i}: {g:?} against RG's {e:?}"
            );
        }
        complex += w.iter().filter(|e| e.1 != 0.0).count();
        isolated += usize::from(
            m.iter()
                .any(|r| r.iter().filter(|x| **x != 0.0).count() <= 1),
        );
    }
    // The data exercise both kinds of root and the balancing's isolation.
    assert!(complex > 100, "{complex}");
    assert!(isolated >= 10, "{isolated}");
}

#[test]
fn order_restores_rgs_order_from_any_permutation() {
    let ms = matrices();
    for (k, m) in ms.iter().enumerate() {
        let rg = rg_eigenvalues(m).unwrap();
        // Drop RG's zero eigenvalues (the neutral position and heading
        // states, which AVL's tolerance drops) and reverse the rest.
        let kept: Vec<(f64, f64)> = rg
            .iter()
            .copied()
            .filter(|e| e.0.hypot(e.1) > 1e-9)
            .collect();
        let mut given = kept.clone();
        given.reverse();
        let order = rg_order(m, &given).unwrap();
        let back: Vec<(f64, f64)> = order.iter().map(|&j| given[j]).collect();
        assert_eq!(back, kept, "matrix {k}");
        // Values a little off (another solver's round-off) map the same way.
        let nudged: Vec<(f64, f64)> = given
            .iter()
            .map(|e| (e.0 * (1.0 + 1e-13), e.1 * (1.0 - 1e-13)))
            .collect();
        let order2 = rg_order(m, &nudged).unwrap();
        assert_eq!(order2, order, "matrix {k}");
    }
}

fn system(rows: &[Vec<f64>]) -> [[f64; NSYS]; NSYS] {
    std::array::from_fn(|i| std::array::from_fn(|j| rows[i][j]))
}

/// The eigenvalues and modes kept of `a` with the tolerance `ETOL`, which
/// must be as many as RG has above it.
fn kept(rows: &[Vec<f64>]) -> Vec<(f64, f64)> {
    let a = system(rows);
    let values = eigenvalues(&a, 1.0, 1.0, 1.0).unwrap();
    let modes = eigenmodes(&a, 1.0, 1.0, 1.0).unwrap();
    let rg = rg_eigenvalues(rows).unwrap();
    let above = rg.iter().filter(|v| v.0.hypot(v.1) >= ETOL).count();
    assert_eq!((values.len(), modes.len()), (above, above));
    // Each to round-off of the largest one, the small ones too.
    let largest = rg.iter().fold(0.0_f64, |m, v| m.max(v.0.hypot(v.1)));
    for e in &values {
        let off = rg.iter().map(|v| (v.0 - e.re).hypot(v.1 - e.im));
        let off = off.fold(f64::MAX, f64::min);
        assert!(off < 2e-14 * largest, "{e:?}: {off:e} of {largest}");
    }
    for m in &modes {
        let near = |v: f64, w: f64| (v - w).abs() < 1e-9 * (1.0 + w.abs());
        let same =
            |e: &&volar_dyn::eigen::Eigenvalue| near(e.re, m.value.re) && near(e.im, m.value.im);
        assert!(values.iter().any(|e| same(&e)), "{:?}", m.value);
        // A v = lambda v, the vector of unit norm.
        let size = rows.iter().flatten().fold(1.0_f64, |s, x| s.max(x.abs()));
        let norm: f64 = m.vector.iter().map(|c| c.re * c.re + c.im * c.im).sum();
        assert!((norm - 1.0).abs() < 1e-14, "{norm}");
        for (row, v) in rows.iter().zip(&m.vector) {
            let sum = |f: fn(&Complex) -> f64| -> f64 {
                row.iter().zip(&m.vector).map(|(x, c)| x * f(c)).sum()
            };
            let re = sum(|c| c.re) - (m.value.re * v.re - m.value.im * v.im);
            let im = sum(|c| c.im) - (m.value.re * v.im + m.value.im * v.re);
            assert!(re.hypot(im) < 1e-13 * size, "{:?}: {re:e} {im:e}", m.value);
        }
    }
    values.iter().map(|e| (e.re, e.im)).collect()
}

#[test]
fn as_many_eigenvalues_as_rg_keeps() {
    for rows in matrices() {
        kept(&rows);
    }
}

/// Four neutral states in a chain (`x1' = 0`, `x2' = a x1`, ...) beside
/// states of their own: only the latter's eigenvalues are listed, however
/// small, and in whatever order the states stand.
#[test]
fn a_chain_of_neutral_states_is_left_out() {
    let own = [-40.0, -2.5, 0.3, 1.5e-4, -2e-5, 3e-5, 7.0, 0.0];
    for shift in 0..NSYS {
        // 5 and 12 have no common factor: every state gets its own place.
        let at = |k: usize| (5 * k + shift) % NSYS;
        let mut rows = vec![vec![0.0; NSYS]; NSYS];
        for (k, gain) in [1.0, 9.81, 10.0].into_iter().enumerate() {
            rows[at(k + 1)][at(k)] = gain;
        }
        for (k, v) in own.into_iter().enumerate() {
            rows[at(k + 4)][at(k + 4)] = v;
            // The chain drives the others, as bank drives side slip.
            rows[at(k + 4)][at(k % 4)] = 0.7 + k as f64;
        }
        let mut got = kept(&rows);
        got.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut want: Vec<f64> = own.into_iter().filter(|v| *v != 0.0).collect();
        want.sort_by(f64::total_cmp);
        assert_eq!(got.len(), want.len(), "{shift}: {got:?}");
        for (g, w) in got.iter().zip(want) {
            assert!((g.0 - w).abs() <= 1e-15 * w.abs(), "{shift}: {got:?}");
            assert_eq!(g.1, 0.0);
        }
    }
}

/// T3139: other units of the states (powers of two, so the matrix itself
/// rounds nothing) leave each eigenvalue where it is, to round-off of the
/// largest: a mode as slow as the spiral keeps its digits.
#[test]
fn the_states_units_do_not_matter() {
    for (k, rows) in matrices().into_iter().enumerate() {
        let rg = rg_eigenvalues(&rows).unwrap();
        let largest = rg.iter().fold(0.0_f64, |m, v| m.max(v.0.hypot(v.1)));
        for step in [3, 7, -11] {
            // From 2^-20 to 2^20 between the states.
            let unit = |i: usize| 2.0_f64.powi((i as i32 * step).rem_euclid(41) - 20);
            let other: Vec<Vec<f64>> = rows
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let r = r.iter().enumerate();
                    r.map(|(j, x)| x * unit(j) / unit(i)).collect()
                })
                .collect();
            let a = system(&other);
            let values = eigenvalues(&a, 1.0, 1.0, 1.0).unwrap();
            let modes = eigenmodes(&a, 1.0, 1.0, 1.0).unwrap();
            let above = rg.iter().filter(|v| v.0.hypot(v.1) >= ETOL).count();
            assert_eq!((values.len(), modes.len()), (above, above), "{k} {step}");
            for e in values.iter().chain(modes.iter().map(|m| &m.value)) {
                let off = rg.iter().map(|v| (v.0 - e.re).hypot(v.1 - e.im));
                let off = off.fold(f64::MAX, f64::min);
                assert!(off < 2e-14 * largest, "{k} {step} {e:?}: {off:e}");
            }
        }
    }
}

/// T3139: a system with an entry that is no number, or as far apart as
/// numbers go, comes back: with an error, or with values.
#[test]
fn the_scaling_ends_for_any_entries() {
    let rows = matrices().remove(0);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, 5e-324] {
        for at in 0..NSYS * NSYS {
            let mut a = system(&rows);
            a[at / NSYS][at % NSYS] = bad;
            let _ = eigenvalues(&a, 1.0, 1.0, 1.0);
        }
    }
}
