//! Linear time responses of the state-space system (a RAVL addition; AVL's
//! MODE menu integrates the modes for its plots only): the matrix
//! exponential and the response to a step control input.

use crate::sysmat::NSYS;
use faer::Mat;
use faer::linalg::solvers::Solve;

/// Padé (13, 13) coefficients for the matrix exponential (Higham 2005,
/// "The scaling and squaring method for the matrix exponential revisited").
const PADE13: [f64; 14] = [
    64_764_752_532_480_000.0,
    32_382_376_266_240_000.0,
    7_771_770_303_897_600.0,
    1_187_353_796_428_800.0,
    129_060_195_264_000.0,
    10_559_470_521_600.0,
    670_442_572_800.0,
    33_522_128_640.0,
    1_323_241_920.0,
    40_840_800.0,
    960_960.0,
    16_380.0,
    182.0,
    1.0,
];

/// Largest 1-norm for which Padé (13, 13) needs no scaling (Higham's
/// theta_13).
const THETA13: f64 = 5.371_920_351_148_152;

fn norm1(m: &Mat<f64>) -> f64 {
    (0..m.ncols())
        .map(|j| (0..m.nrows()).map(|i| m[(i, j)].abs()).sum::<f64>())
        .fold(0.0, f64::max)
}

/// The matrix exponential `exp(m)` of a square matrix, by scaling and
/// squaring with a Padé (13, 13) approximant.
///
/// # Panics
/// When `m` is not square.
#[must_use]
pub fn expm(m: &Mat<f64>) -> Mat<f64> {
    let n = m.nrows();
    assert_eq!(n, m.ncols(), "expm needs a square matrix");
    let norm = norm1(m);
    let s = if norm > THETA13 {
        // Exponent of the power of two that brings the norm under theta.
        (norm / THETA13).log2().ceil().max(0.0) as i32
    } else {
        0
    };
    let a = m * faer::Scale(0.5f64.powi(s));
    let id = Mat::<f64>::identity(n, n);
    let a2 = &a * &a;
    let a4 = &a2 * &a2;
    let a6 = &a2 * &a4;
    let c = &PADE13;
    let u_inner = &a6
        * (&a6 * faer::Scale(c[13]) + &a4 * faer::Scale(c[11]) + &a2 * faer::Scale(c[9]))
        + &a6 * faer::Scale(c[7])
        + &a4 * faer::Scale(c[5])
        + &a2 * faer::Scale(c[3])
        + &id * faer::Scale(c[1]);
    let u = &a * &u_inner;
    let v = &a6 * (&a6 * faer::Scale(c[12]) + &a4 * faer::Scale(c[10]) + &a2 * faer::Scale(c[8]))
        + &a6 * faer::Scale(c[6])
        + &a4 * faer::Scale(c[4])
        + &a2 * faer::Scale(c[2])
        + &id * faer::Scale(c[0]);
    let p = &v + &u;
    let q = &v - &u;
    let mut r = q.partial_piv_lu().solve(&p);
    for _ in 0..s {
        r = &r * &r;
    }
    r
}

/// The state response `x(t)` at each of `times` to a step of the controls
/// `u` (one value per control, the columns of `b`) applied at `t = 0` from
/// `x = 0`: `x(t) = integral_0^t exp(A s) ds B u`, taken from the
/// exponential of the bordered matrix `[[A, B u], [0, 0]] t`.
///
/// # Panics
/// When `b` does not have `NSYS` rows or a row's length differs from `u`'s.
#[must_use]
pub fn step_response(
    a: &[[f64; NSYS]; NSYS],
    b: &[Vec<f64>],
    u: &[f64],
    times: &[f64],
) -> Vec<[f64; NSYS]> {
    assert_eq!(b.len(), NSYS, "b needs one row per state");
    let bu: [f64; NSYS] = std::array::from_fn(|i| {
        assert_eq!(b[i].len(), u.len(), "b row {i} and u differ in length");
        b[i].iter().zip(u).map(|(x, y)| x * y).sum()
    });
    times
        .iter()
        .map(|&t| {
            let m = Mat::<f64>::from_fn(NSYS + 1, NSYS + 1, |i, j| {
                if i == NSYS {
                    0.0
                } else if j == NSYS {
                    bu[i] * t
                } else {
                    a[i][j] * t
                }
            });
            let e = expm(&m);
            std::array::from_fn(|i| e[(i, NSYS)])
        })
        .collect()
}

/// The state response at each of `times` to a control doublet from
/// `x = 0`: `u` for `0 <= t < half`, `-u` for `half <= t < 2 half`, then
/// zero. Superposes step responses: `s(t) - 2 s(t - half) + s(t - 2 half)`,
/// with `s` zero before its step.
///
/// # Panics
/// As [`step_response`].
#[must_use]
pub fn doublet_response(
    a: &[[f64; NSYS]; NSYS],
    b: &[Vec<f64>],
    u: &[f64],
    half: f64,
    times: &[f64],
) -> Vec<[f64; NSYS]> {
    let step = |t: f64| -> [f64; NSYS] {
        if t <= 0.0 {
            [0.0; NSYS]
        } else {
            step_response(a, b, u, &[t])[0]
        }
    };
    times
        .iter()
        .map(|&t| {
            let (s0, s1, s2) = (step(t), step(t - half), step(t - 2.0 * half));
            std::array::from_fn(|i| s0[i] - 2.0 * s1[i] + s2[i])
        })
        .collect()
}

/// The free response `x(t) = exp(A t) x0` at each of `times` to an initial
/// state perturbation `x0`.
#[must_use]
pub fn initial_response(
    a: &[[f64; NSYS]; NSYS],
    x0: &[f64; NSYS],
    times: &[f64],
) -> Vec<[f64; NSYS]> {
    times
        .iter()
        .map(|&t| {
            let e = expm(&Mat::<f64>::from_fn(NSYS, NSYS, |i, j| a[i][j] * t));
            std::array::from_fn(|i| (0..NSYS).map(|j| e[(i, j)] * x0[j]).sum())
        })
        .collect()
}
