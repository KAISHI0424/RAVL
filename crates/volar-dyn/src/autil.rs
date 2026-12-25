//! 3x3 matrix utilities from AVL's `autil.f`: inverse, Euler-angle rate
//! kinematics and the rotation tensor.
//!
//! Matrices are `[row][column]`, so `m[i][j]` is Fortran's `M(i+1, j+1)`.
//! Derivative tensors are `d[i][j][k]` = `D(i+1, j+1, k+1)`, the derivative of
//! entry (i, j) with respect to angle k.

use volar_math::Portable;

/// A 3x3 matrix, `[row][column]`.
pub type Mat3 = [[f64; 3]; 3];
/// Derivatives of a 3x3 matrix with respect to three angles, `[row][column][angle]`.
pub type Tensor3 = [[[f64; 3]; 3]; 3];

/// Inverse of a 3x3 matrix by Gauss-Jordan elimination without pivoting.
///
/// AVL's special rule: a pivot that is exactly zero is read as infinity, so
/// its row is zeroed instead of divided (for a diagonal matrix, a zero entry
/// gives a zero in the inverse).
// Ported from AVL 3.52 autil.f: M3INV
// Index loops kept as in the Fortran, so the port reads line by line.
#[allow(clippy::needless_range_loop)]
pub fn m3inv(a: &Mat3) -> Mat3 {
    let mut t = [[0.0; 6]; 3];
    for k in 0..3 {
        t[k][..3].copy_from_slice(&a[k]);
    }
    t[0][3] = 1.0;
    t[1][4] = 1.0;
    t[2][5] = 1.0;

    for n in 0..3 {
        let pivot = t[n][n];
        if pivot == 0.0 {
            // Interpret the pivot as infinity.
            for l in n + 1..6 {
                t[n][l] = 0.0;
            }
        } else {
            for l in n + 1..6 {
                t[n][l] /= pivot;
            }
        }
        // Eliminate the pivot column below.
        for k in n + 1..3 {
            let tel = t[k][n];
            for l in n + 1..6 {
                t[k][l] -= tel * t[n][l];
            }
        }
    }

    // Back-substitute.
    for n in (1..3).rev() {
        for k in (0..n).rev() {
            let tel = t[k][n];
            for l in 3..6 {
                t[k][l] -= tel * t[n][l];
            }
        }
    }

    let mut inv = [[0.0; 3]; 3];
    for k in 0..3 {
        inv[k].copy_from_slice(&t[k][3..]);
    }
    inv
}

/// The matrix `R` with d(phi, theta, psi) = `R` d(p, q, r) in AVL's axes, and
/// its derivatives with respect to the angles `a` = (phi, theta, psi), in
/// radians. `R` does not depend on psi.
// Ported from AVL 3.52 autil.f: RATEKI3
pub fn rateki3(a: [f64; 3]) -> (Mat3, Tensor3) {
    let c1 = a[0].pcos();
    let c2 = a[1].pcos();
    let s1 = a[0].psin();
    let t2 = a[1].ptan();

    let r = [
        [-1.0, s1 * t2, -c1 * t2],
        [0.0, c1, s1],
        [0.0, s1 / c2, -c1 / c2],
    ];

    let mut r_a = [[[0.0; 3]; 3]; 3];
    // With respect to phi.
    r_a[0][1][0] = c1 * t2;
    r_a[1][1][0] = -s1;
    r_a[2][1][0] = c1 / c2;
    r_a[0][2][0] = s1 * t2;
    r_a[1][2][0] = c1;
    r_a[2][2][0] = s1 / c2;
    // With respect to theta.
    r_a[0][1][1] = s1 / (c2 * c2);
    r_a[2][1][1] = s1 * t2 / c2;
    r_a[0][2][1] = -c1 / (c2 * c2);
    r_a[2][2][1] = -c1 * t2 / c2;
    (r, r_a)
}

/// The rotation tensor `T` (X' = `T` X, rotating by phi about x, then -theta
/// about y, then psi about z, as AVL defines it) and its derivatives with
/// respect to the angles `a` = (phi, theta, psi), in radians.
// Ported from AVL 3.52 autil.f: ROTENS3
pub fn rotens3(a: [f64; 3]) -> (Mat3, Tensor3) {
    let (c1, c2, c3) = (a[0].pcos(), a[1].pcos(), a[2].pcos());
    let (s1, s2, s3) = (a[0].psin(), a[1].psin(), a[2].psin());

    let t = [
        [c2 * c3, -s1 * s2 * c3 + c1 * s3, c1 * s2 * c3 + s1 * s3],
        [-c2 * s3, s1 * s2 * s3 + c1 * c3, -c1 * s2 * s3 + s1 * c3],
        [-s2, -s1 * c2, c1 * c2],
    ];

    let mut t_a = [[[0.0; 3]; 3]; 3];
    // With respect to phi.
    t_a[0][1][0] = -c1 * s2 * c3 - s1 * s3;
    t_a[1][1][0] = c1 * s2 * s3 - s1 * c3;
    t_a[2][1][0] = -c1 * c2;
    t_a[0][2][0] = -s1 * s2 * c3 + c1 * s3;
    t_a[1][2][0] = s1 * s2 * s3 + c1 * c3;
    t_a[2][2][0] = -s1 * c2;
    // With respect to theta.
    t_a[0][0][1] = -s2 * c3;
    t_a[1][0][1] = s2 * s3;
    t_a[2][0][1] = -c2;
    t_a[0][1][1] = -s1 * c2 * c3;
    t_a[1][1][1] = s1 * c2 * s3;
    t_a[2][1][1] = s1 * s2;
    t_a[0][2][1] = c1 * c2 * c3;
    t_a[1][2][1] = -c1 * c2 * s3;
    t_a[2][2][1] = -c1 * s2;
    // With respect to psi.
    t_a[0][0][2] = -c2 * s3;
    t_a[1][0][2] = -c2 * c3;
    t_a[0][1][2] = s1 * s2 * s3 + c1 * c3;
    t_a[1][1][2] = s1 * s2 * c3 - c1 * s3;
    t_a[0][2][2] = -c1 * s2 * s3 + s1 * c3;
    t_a[1][2][2] = -c1 * s2 * c3 - s1 * s3;
    (t, t_a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use volar_testdata::probe_rows;

    fn mat(v: &[f64]) -> Mat3 {
        [[v[0], v[1], v[2]], [v[3], v[4], v[5]], [v[6], v[7], v[8]]]
    }

    /// The probe prints tensors with the angle index outermost.
    fn tensor(v: &[f64]) -> Tensor3 {
        let mut d = [[[0.0; 3]; 3]; 3];
        for k in 0..3 {
            for i in 0..3 {
                for j in 0..3 {
                    d[i][j][k] = v[9 * k + 3 * i + j];
                }
            }
        }
        d
    }

    fn mul(a: &Mat3, b: &Mat3) -> Mat3 {
        let mut c = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                c[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
            }
        }
        c
    }

    fn max_diff(a: &Mat3, b: &Mat3) -> f64 {
        (0..9)
            .map(|n| (a[n / 3][n % 3] - b[n / 3][n % 3]).abs())
            .fold(0.0, f64::max)
    }

    const ID: Mat3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    #[test]
    fn m3inv_bit_identical_to_avl() {
        let rows: Vec<_> = probe_rows("autil3")
            .unwrap()
            .into_iter()
            .filter(|r| r[0] == 1.0)
            .collect();
        assert_eq!(rows.len(), 71);
        for r in &rows {
            let got = m3inv(&mat(&r[1..10]));
            let want = mat(&r[10..19]);
            for n in 0..9 {
                assert_eq!(
                    got[n / 3][n % 3].to_bits(),
                    want[n / 3][n % 3].to_bits(),
                    "{r:?} entry {n}"
                );
            }
        }
    }

    /// `sin`, `cos` and `tan` may differ from glibc's by an ulp on other
    /// platforms, so these compare to a relative 1e-14 (bit-identical on Linux).
    fn close(x: f64, y: f64) -> bool {
        x.to_bits() == y.to_bits() || (x - y).abs() <= 1e-14 * x.abs().max(y.abs()).max(1.0)
    }

    #[test]
    fn rateki3_and_rotens3_match_avl() {
        let rows = probe_rows("autil3").unwrap();
        for (tag, f) in [
            (2.0, rateki3 as fn([f64; 3]) -> (Mat3, Tensor3)),
            (3.0, rotens3),
        ] {
            let rows: Vec<_> = rows.iter().filter(|r| r[0] == tag).collect();
            assert_eq!(rows.len(), 207);
            for r in rows {
                let (m, d) = f([r[1], r[2], r[3]]);
                let (wm, wd) = (mat(&r[4..13]), tensor(&r[13..40]));
                for i in 0..3 {
                    for j in 0..3 {
                        assert!(close(m[i][j], wm[i][j]), "tag {tag} {r:?} ({i},{j})");
                        for k in 0..3 {
                            assert!(
                                close(d[i][j][k], wd[i][j][k]),
                                "tag {tag} {r:?} ({i},{j},{k})"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn m3inv_zero_pivot_reads_as_infinity() {
        let inv = m3inv(&[[2.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 4.0]]);
        assert_eq!(inv, [[0.5, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.25]]);
        assert_eq!(m3inv(&[[0.0; 3]; 3]), [[0.0; 3]; 3]);
        assert_eq!(m3inv(&ID), ID);
    }

    fn angle() -> impl Strategy<Value = f64> {
        -3.2f64..3.2
    }

    fn entry() -> impl Strategy<Value = f64> {
        -10.0f64..10.0
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        /// For a diagonally dominant matrix (no tiny pivots), A * inv(A) = I.
        #[test]
        fn m3inv_inverts(v in prop::array::uniform9(entry())) {
            let mut a = mat(&v);
            for (i, row) in a.iter_mut().enumerate() {
                row[i] = 25.0 + row[i].abs();
            }
            let inv = m3inv(&a);
            prop_assert!(max_diff(&mul(&a, &inv), &ID) <= 1e-14);
            prop_assert!(max_diff(&mul(&inv, &a), &ID) <= 1e-14);
        }

        /// The rotation tensor is orthonormal with determinant 1.
        #[test]
        fn rotens3_is_a_rotation(a in angle(), b in angle(), c in angle()) {
            let (t, _) = rotens3([a, b, c]);
            let tt = [[t[0][0], t[1][0], t[2][0]], [t[0][1], t[1][1], t[2][1]], [t[0][2], t[1][2], t[2][2]]];
            prop_assert!(max_diff(&mul(&t, &tt), &ID) <= 1e-15 * 4.0);
            let det = t[0][0] * (t[1][1] * t[2][2] - t[1][2] * t[2][1])
                - t[0][1] * (t[1][0] * t[2][2] - t[1][2] * t[2][0])
                + t[0][2] * (t[1][0] * t[2][1] - t[1][1] * t[2][0]);
            prop_assert!((det - 1.0).abs() <= 1e-15 * 4.0);
        }

        /// Both derivative tensors match central finite differences.
        #[test]
        fn derivatives_match_finite_differences(a in angle(), b in -1.4f64..1.4, c in angle()) {
            let h = 1e-6;
            for f in [rateki3 as fn([f64; 3]) -> (Mat3, Tensor3), rotens3] {
                let x = [a, b, c];
                let (_, d) = f(x);
                for k in 0..3 {
                    let (mut xp, mut xm) = (x, x);
                    xp[k] += h;
                    xm[k] -= h;
                    let (mp, _) = f(xp);
                    let (mm, _) = f(xm);
                    for i in 0..3 {
                        for j in 0..3 {
                            let fd = (mp[i][j] - mm[i][j]) / (2.0 * h);
                            let scale = 1.0 + d[i][j][k].abs();
                            prop_assert!((fd - d[i][j][k]).abs() <= 1e-7 * scale * scale,
                                "({},{},{}) fd {} vs {}", i, j, k, fd, d[i][j][k]);
                        }
                    }
                }
            }
        }
    }
}
