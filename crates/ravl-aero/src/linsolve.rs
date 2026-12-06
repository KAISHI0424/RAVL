//! Dense LU factor and solve on `faer`, replacing AVL's `LUDCMP` and `BAKSUB`
//! (`matrix.f`).
//!
//! AVL factors the influence matrix once with `LUDCMP` (Crout LU with partial
//! pivoting and implicit row scaling, from Numerical Recipes) and then solves
//! one right-hand side at a time with `BAKSUB`. RAVL uses `faer`'s partially
//! pivoted LU instead, which is much faster on large lattices. The pivot order
//! can differ from AVL's, so solutions agree to rounding (about 1e-12 relative
//! on well-conditioned systems), not bit for bit.
//!
//! Unlike AVL, which divides by zero on a singular matrix and carries on with
//! infinities, [`Lu::new`] reports an exactly zero pivot as [`LuError::Singular`].

use std::fmt;

use faer::linalg::solvers::{PartialPivLu, Solve};
use faer::{Mat, MatMut, MatRef};

/// Why a matrix could not be factored or a system not solved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LuError {
    /// The matrix is not square.
    NotSquare { rows: usize, cols: usize },
    /// A matrix entry (0-based `row`, `col`) is NaN or infinite.
    NonFinite { row: usize, col: usize },
    /// Factoring met an exactly zero pivot in (0-based) `column`.
    Singular { column: usize },
    /// A right-hand side does not have one value per matrix row.
    RhsLength { expected: usize, got: usize },
}

impl fmt::Display for LuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            LuError::NotSquare { rows, cols } => {
                write!(
                    f,
                    "matrix is {rows} x {cols}; an LU solve needs a square matrix"
                )
            }
            LuError::NonFinite { row, col } => write!(
                f,
                "matrix entry ({}, {}) is not a finite number",
                row + 1,
                col + 1
            ),
            LuError::Singular { column } => {
                write!(f, "matrix is singular: zero pivot in column {}", column + 1)
            }
            LuError::RhsLength { expected, got } => write!(
                f,
                "right-hand side has {got} values; the matrix has {expected} rows"
            ),
        }
    }
}

impl std::error::Error for LuError {}

/// The LU factors of a square matrix, ready to solve any number of
/// right-hand sides (AVL's `LUDCMP` result).
#[derive(Debug, Clone)]
pub struct Lu {
    lu: PartialPivLu<f64>,
    n: usize,
}

impl Lu {
    /// Factor the square matrix `a`.
    // Replaces AVL 3.52 matrix-lapackdp.f: LUDCMP (and the original matrix.f one)
    pub fn new(a: MatRef<'_, f64>) -> Result<Self, LuError> {
        let (rows, cols) = (a.nrows(), a.ncols());
        if rows != cols {
            return Err(LuError::NotSquare { rows, cols });
        }
        for col in 0..cols {
            for row in 0..rows {
                if !a[(row, col)].is_finite() {
                    return Err(LuError::NonFinite { row, col });
                }
            }
        }
        let lu = a.partial_piv_lu();
        let u = lu.U();
        if let Some(column) = (0..rows).find(|&j| u[(j, j)] == 0.0) {
            return Err(LuError::Singular { column });
        }
        Ok(Self { lu, n: rows })
    }

    /// Factor the `n` x `n` matrix stored row by row in `rows`
    /// (`rows[i * n + j]` is entry (i, j)).
    ///
    /// # Panics
    /// If `rows.len()` is not `n * n`.
    pub fn from_rows(n: usize, rows: &[f64]) -> Result<Self, LuError> {
        assert_eq!(rows.len(), n * n, "from_rows needs n * n values");
        let a = Mat::from_fn(n, n, |i, j| rows[i * n + j]);
        Self::new(a.as_ref())
    }

    /// Number of rows (and columns) of the factored matrix.
    pub fn dim(&self) -> usize {
        self.n
    }

    /// Solve `A x = b`, overwriting `b` with `x`.
    // Replaces AVL 3.52 matrix-lapackdp.f: BAKSUB (and the original matrix.f one)
    pub fn solve_in_place(&self, b: &mut [f64]) -> Result<(), LuError> {
        self.check_len(b.len())?;
        let rhs = faer::MatMut::from_column_major_slice_mut(b, self.n, 1);
        self.lu.solve_in_place(rhs);
        Ok(())
    }

    /// Solve `A x = b` and return `x`.
    pub fn solve(&self, b: &[f64]) -> Result<Vec<f64>, LuError> {
        let mut x = b.to_vec();
        self.solve_in_place(&mut x)?;
        Ok(x)
    }

    /// Solve `A X = B` for every column of `b`, overwriting `b` with `X`.
    ///
    /// Columns are solved one at a time, as AVL's `BAKSUB` does, so each
    /// column's result is bit-identical to [`Lu::solve`] on that column
    /// whatever the number of columns.
    pub fn solve_many_in_place(&self, mut b: MatMut<'_, f64>) -> Result<(), LuError> {
        self.check_len(b.nrows())?;
        let mut col = vec![0.0; self.n];
        for j in 0..b.ncols() {
            for (i, v) in col.iter_mut().enumerate() {
                *v = b[(i, j)];
            }
            self.solve_in_place(&mut col)?;
            for (i, v) in col.iter().enumerate() {
                b[(i, j)] = *v;
            }
        }
        Ok(())
    }

    fn check_len(&self, got: usize) -> Result<(), LuError> {
        if got == self.n {
            Ok(())
        } else {
            Err(LuError::RhsLength {
                expected: self.n,
                got,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn exact_errors() {
        let e = |r: Result<Lu, LuError>| r.unwrap_err();
        let not_square = e(Lu::new(Mat::<f64>::zeros(2, 3).as_ref()));
        assert_eq!(not_square, LuError::NotSquare { rows: 2, cols: 3 });
        assert_eq!(
            not_square.to_string(),
            "matrix is 2 x 3; an LU solve needs a square matrix"
        );
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let err = e(Lu::from_rows(2, &[1.0, 0.0, bad, 1.0]));
            assert_eq!(err, LuError::NonFinite { row: 1, col: 0 });
            assert_eq!(
                err.to_string(),
                "matrix entry (2, 1) is not a finite number"
            );
        }
        let zero = e(Lu::from_rows(3, &[0.0; 9]));
        assert_eq!(zero, LuError::Singular { column: 0 });
        assert_eq!(
            zero.to_string(),
            "matrix is singular: zero pivot in column 1"
        );
        // Rank one: the second pivot cancels to exactly zero.
        let rank1 = e(Lu::from_rows(2, &[1.0, 2.0, 2.0, 4.0]));
        assert_eq!(rank1, LuError::Singular { column: 1 });
        assert_eq!(
            rank1.to_string(),
            "matrix is singular: zero pivot in column 2"
        );
        // A zero last column.
        let last = e(Lu::from_rows(
            3,
            &[1.0, 2.0, 0.0, 3.0, 5.0, 0.0, 7.0, 1.0, 0.0],
        ));
        assert_eq!(last, LuError::Singular { column: 2 });

        let lu = Lu::from_rows(2, &[2.0, 0.0, 0.0, 4.0]).unwrap();
        let len = lu.solve(&[1.0, 2.0, 3.0]).unwrap_err();
        assert_eq!(
            len,
            LuError::RhsLength {
                expected: 2,
                got: 3
            }
        );
        assert_eq!(
            len.to_string(),
            "right-hand side has 3 values; the matrix has 2 rows"
        );
        let mut many = Mat::<f64>::zeros(1, 4);
        assert_eq!(
            lu.solve_many_in_place(many.as_mut()),
            Err(LuError::RhsLength {
                expected: 2,
                got: 1
            })
        );
    }

    #[test]
    fn small_exact_solutions() {
        // Every step is exact in binary, so the answers are exact.
        let lu = Lu::from_rows(1, &[-4.0]).unwrap();
        assert_eq!(lu.dim(), 1);
        assert_eq!(lu.solve(&[2.0]).unwrap(), vec![-0.5]);
        let swap = Lu::from_rows(2, &[0.0, 1.0, 1.0, 0.0]).unwrap();
        assert_eq!(swap.solve(&[3.0, -5.0]).unwrap(), vec![-5.0, 3.0]);
        let diag = Lu::from_rows(3, &[2.0, 0.0, 0.0, 0.0, 0.25, 0.0, 0.0, 0.0, -8.0]).unwrap();
        assert_eq!(
            diag.solve(&[1.0, 1.0, 1.0]).unwrap(),
            vec![0.5, 4.0, -0.125]
        );
        let upper = Lu::from_rows(2, &[2.0, 1.0, 0.0, 4.0]).unwrap();
        assert_eq!(upper.solve(&[5.0, 8.0]).unwrap(), vec![1.5, 2.0]);
        // A zero right-hand side gives an exactly zero solution.
        let x = upper.solve(&[0.0, 0.0]).unwrap();
        assert!(x.iter().all(|&v| v == 0.0), "{x:?}");
    }

    #[test]
    fn empty_system() {
        let lu = Lu::from_rows(0, &[]).unwrap();
        assert_eq!(lu.dim(), 0);
        assert_eq!(lu.solve(&[]).unwrap(), Vec::<f64>::new());
    }

    fn system() -> impl Strategy<Value = (usize, Vec<f64>, Vec<f64>)> {
        (1usize..=24).prop_flat_map(|n| {
            (
                Just(n),
                proptest::collection::vec(-1.0f64..1.0, n * n),
                proptest::collection::vec(-1.0f64..1.0, n),
            )
        })
    }

    /// Make a random matrix diagonally dominant, like an AIC matrix.
    fn dominant(n: usize, mut a: Vec<f64>) -> Vec<f64> {
        for i in 0..n {
            a[i * n + i] += 4.0_f64.copysign(a[i * n + i]);
        }
        a
    }

    fn max_abs(v: &[f64]) -> f64 {
        v.iter().fold(0.0, |m, x| m.max(x.abs()))
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn recovers_known_solution((n, a, x) in system()) {
            let a = dominant(n, a);
            let b: Vec<f64> = (0..n)
                .map(|i| (0..n).map(|j| a[i * n + j] * x[j]).sum())
                .collect();
            let got = Lu::from_rows(n, &a).unwrap().solve(&b).unwrap();
            let err: Vec<f64> = got.iter().zip(&x).map(|(g, e)| g - e).collect();
            prop_assert!(max_abs(&err) <= 1e-13 * max_abs(&x).max(1e-300),
                "error {} for |x| {}", max_abs(&err), max_abs(&x));
        }

        #[test]
        fn power_of_two_scaling_is_exact((n, a, b) in system(), k in -20i32..=20) {
            // Scaling A by 2^k scales every rounding step exactly, so the
            // solution scales by exactly 2^-k.
            let a = dominant(n, a);
            let s = 2.0f64.powi(k);
            let scaled: Vec<f64> = a.iter().map(|v| v * s).collect();
            let x = Lu::from_rows(n, &a).unwrap().solve(&b).unwrap();
            let y = Lu::from_rows(n, &scaled).unwrap().solve(&b).unwrap();
            for (xi, yi) in x.iter().zip(&y) {
                prop_assert_eq!((xi / s).to_bits(), yi.to_bits());
            }
        }

        #[test]
        fn many_matches_one_at_a_time((n, a, b) in system()) {
            let a = dominant(n, a);
            let lu = Lu::from_rows(n, &a).unwrap();
            let mut many = Mat::from_fn(n, 3, |i, j| b[i] * (j as f64 - 1.0));
            lu.solve_many_in_place(many.as_mut()).unwrap();
            for j in 0..3 {
                let rhs: Vec<f64> = b.iter().map(|v| v * (j as f64 - 1.0)).collect();
                let one = lu.solve(&rhs).unwrap();
                for i in 0..n {
                    prop_assert_eq!(many[(i, j)].to_bits(), one[i].to_bits());
                }
            }
        }

        #[test]
        fn new_matches_from_rows((n, a, b) in system()) {
            let a = dominant(n, a);
            let m = Mat::from_fn(n, n, |i, j| a[i * n + j]);
            let x = Lu::new(m.as_ref()).unwrap().solve(&b).unwrap();
            let y = Lu::from_rows(n, &a).unwrap().solve(&b).unwrap();
            prop_assert_eq!(x, y);
        }
    }
}
