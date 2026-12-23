//! T1018: `volar_dyn::eispack::rg_eigenvalues` (BALANC, ELMHES and HQR
//! ported line by line) against AVL 3.52's EISPACK `RG` itself
//! (`tools/probes/rg`, data in `tests/data/probes/rg`): on the 30 systems
//! of the recorded MODE sessions and 24 random matrices (dense, sparse,
//! block-triangular, rotation blocks) every eigenvalue equals RG's bit
//! for bit and in RG's order. The routines use only `+ - * /`, `abs` and
//! `sqrt` (correctly rounded everywhere), so this holds on every system.
//! Also: `rg_order` puts any permutation of the eigenvalues back in RG's
//! order, and keeps only as many as it is given (AVL's tolerance drops
//! the small ones).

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
