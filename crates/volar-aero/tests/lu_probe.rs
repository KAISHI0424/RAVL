//! T076: the faer LU solve against AVL's LUDCMP + BAKSUB, both the original
//! Numerical Recipes solver (`matrix.f`, probe `lu`) and the LAPACK one that the
//! reference AVL build links (`matrix-lapackdp.f`, probe `lu_lapack`).

use volar_aero::Lu;
use volar_testdata::probe_rows;

struct Case {
    id: usize,
    n: usize,
    a: Vec<f64>,
    rhs: Vec<(Vec<f64>, Vec<f64>)>,
}

const PROBES: [&str; 2] = ["lu", "lu_lapack"];

fn cases(probe: &str) -> Vec<Case> {
    let rows = probe_rows(probe).unwrap();
    let mut out: Vec<Case> = Vec::new();
    let mut pending_b: Option<Vec<f64>> = None;
    for row in rows {
        let (tag, vals) = (row[0], row[1..].to_vec());
        match tag as i32 {
            1 => {
                assert_eq!(vals.len(), 3);
                out.push(Case {
                    id: vals[0] as usize,
                    n: vals[1] as usize,
                    a: Vec::new(),
                    rhs: Vec::new(),
                });
            }
            2 => {
                let c = out.last_mut().unwrap();
                assert_eq!(vals.len(), c.n);
                c.a.extend(vals);
            }
            3 => pending_b = Some(vals),
            4 => {
                let c = out.last_mut().unwrap();
                let b = pending_b.take().expect("X row without a B row");
                assert_eq!((b.len(), vals.len()), (c.n, c.n));
                c.rhs.push((b, vals));
            }
            t => panic!("unknown tag {t}"),
        }
    }
    out
}

fn max_abs(v: &[f64]) -> f64 {
    v.iter().fold(0.0, |m, x| m.max(x.abs()))
}

#[test]
fn probe_structure() {
    let nr = cases("lu");
    assert_eq!(nr.len(), 31);
    for (k, c) in nr.iter().enumerate() {
        assert_eq!(c.id, k + 1);
        assert_eq!(c.a.len(), c.n * c.n, "case {}", c.id);
        assert_eq!(c.rhs.len(), 3, "case {}", c.id);
    }
    let sizes: Vec<usize> = nr.iter().map(|c| c.n).collect();
    assert_eq!(sizes.iter().max(), Some(&40));
    assert_eq!(sizes.iter().filter(|&&n| n == 1).count(), 3);
    // Both probes solve the very same systems.
    let lapack = cases("lu_lapack");
    assert_eq!(lapack.len(), nr.len());
    for (c, l) in nr.iter().zip(&lapack) {
        assert_eq!((c.id, c.n), (l.id, l.n));
        assert_eq!(c.a, l.a, "case {}", c.id);
        for (cr, lr) in c.rhs.iter().zip(&l.rhs) {
            assert_eq!(cr.0, lr.0, "case {}", c.id);
        }
    }
}

#[test]
fn matches_avl_solution_on_every_probe_case() {
    for probe in PROBES {
        matches_avl(probe);
    }
}

fn matches_avl(probe: &str) {
    let mut worst = 0.0f64;
    for c in cases(probe) {
        let lu = Lu::from_rows(c.n, &c.a).unwrap();
        for (k, (b, x_avl)) in c.rhs.iter().enumerate() {
            let x = lu.solve(b).unwrap();
            if max_abs(b) == 0.0 {
                // A zero right-hand side: both solvers give exactly zero.
                assert!(x.iter().all(|&v| v == 0.0), "case {} rhs {k}: {x:?}", c.id);
                assert!(x_avl.iter().all(|&v| v == 0.0));
                continue;
            }
            let err: Vec<f64> = x.iter().zip(x_avl).map(|(a, b)| a - b).collect();
            let rel = max_abs(&err) / max_abs(x_avl);
            worst = worst.max(rel);
            assert!(
                rel <= 1e-13,
                "{probe} case {} (n = {}) rhs {k}: relative error {rel:e}",
                c.id,
                c.n
            );
        }
    }
    eprintln!("{probe}: worst relative difference from AVL: {worst:e}");
}

#[test]
fn residuals_are_at_rounding_level() {
    // Backward error of the VOLAR solution: |b - A x| <= 1e-14 (|A| |x| + |b|).
    for c in cases("lu") {
        let lu = Lu::from_rows(c.n, &c.a).unwrap();
        for (k, (b, _)) in c.rhs.iter().enumerate() {
            let x = lu.solve(b).unwrap();
            for (i, (row, &bi)) in c.a.chunks(c.n).zip(b).enumerate() {
                let ax: f64 = row.iter().zip(&x).map(|(a, x)| a * x).sum();
                let scale: f64 =
                    row.iter().zip(&x).map(|(a, x)| (a * x).abs()).sum::<f64>() + bi.abs();
                assert!(
                    (bi - ax).abs() <= 1e-14 * scale,
                    "case {} rhs {k} row {i}: residual {:e}, scale {scale:e}",
                    c.id,
                    (bi - ax).abs()
                );
            }
        }
    }
}
