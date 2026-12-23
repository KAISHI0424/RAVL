//! Alpha-dot and beta-dot terms in the state-space system (VOLAR's own,
//! not in AVL; improvement plan A6, task T1024).
//!
//! AVL's `SYSMAT` has no force or moment that depends on the rate of
//! change of the flow angles. VOLAR's wake-lag model gives one
//! (`volar_aero::lag`): per unit `alpha_hat = alpha_dot Cref / 2V` and
//! `beta_hat = beta_dot Bref / 2V`, force and moment coefficients in
//! `CFTOT`'s and `CMTOT`'s normalization. With them the equations of
//! motion read `x' = A x + B d + E x'`, where `E` (only in the velocity
//! columns, rows of the six accelerations) carries `Z_wdot`, `M_wdot`,
//! `Y_vdot`, `L_vdot`, `N_vdot` and their couplings; VOLAR solves
//! `(I - E) x' = A x + B d + R` once, so the system keeps the form
//! `x' = A' x + B' d + R'`.

use crate::autil::{Mat3, m3inv};
use crate::sysmat::{NSYS, StateSpace, SysInputs, je};

/// The rate terms of one run case: the lag derivatives and the
/// freestream directions they belong to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateTerms {
    /// Body-axis force coefficients per unit `alpha_hat` (geometry axes).
    pub cf_alpha: [f64; 3],
    /// Moment coefficients per unit `alpha_hat` (geometry axes, `CMTOT`'s
    /// normalization: roll and yaw by `Bref`, pitch by `Cref`).
    pub cm_alpha: [f64; 3],
    /// Force coefficients per unit `beta_hat`.
    pub cf_beta: [f64; 3],
    /// Moment coefficients per unit `beta_hat`.
    pub cm_beta: [f64; 3],
    /// `dVINF/dalpha` at the run case's state (`VINF_A`).
    pub v_alpha: [f64; 3],
    /// `dVINF/dbeta` (`VINF_B`).
    pub v_beta: [f64; 3],
}

/// The matrix `E` of `x' = A x + B d + E x'`: rows of the six
/// accelerations, columns of the three speeds (`u`, `v`, `w`), in the
/// units of `A` (SI-like units of the run case, as `SYSMAT`'s).
///
/// The speed states are the body velocity, `VINF = -(u, v, w) / V`, so
/// `alpha_dot = -(VINF_A . (u', v', w')) / (V |VINF_A|^2)` and likewise
/// for beta.
#[must_use]
pub fn rate_matrix(inp: &SysInputs, terms: &RateTerms) -> [[f64; NSYS]; NSYS] {
    use crate::sysmat::ip;
    let pv = &inp.parval;
    let (rho, vee) = (pv[ip::RHO], pv[ip::VEE]);
    let rmass = pv[ip::MASS];
    let (ixx, iyy, izz) = (pv[ip::IXX], pv[ip::IXX + 1], pv[ip::IXX + 2]);
    let (ixy, iyz, izx) = (pv[ip::IXX + 3], pv[ip::IXX + 4], pv[ip::IXX + 5]);
    let riner = [[ixx, ixy, izx], [ixy, iyy, iyz], [izx, iyz, izz]];
    let unitl = inp.unitl;
    let srefd = inp.sref * (unitl * unitl);
    let brefd = inp.bref * unitl;
    let crefd = inp.cref * unitl;
    let qs = 0.5 * rho * (vee * vee) * srefd;
    let mut mamat: Mat3 = [[0.0; 3]; 3];
    let mut rimat: Mat3 = [[0.0; 3]; 3];
    for k in 0..3 {
        for l in 0..3 {
            mamat[k][l] = inp.amass[k][l] * rho;
            rimat[k][l] = riner[k][l] + inp.ainer[k][l] * rho;
        }
        mamat[k][k] += rmass;
    }
    let mainv = m3inv(&mamat);
    let riinv = m3inv(&rimat);
    let norm2 = |v: &[f64; 3]| v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    let (na, nb) = (norm2(&terms.v_alpha), norm2(&terms.v_beta));
    // Dimensional force and moment per unit speed rate along body axis j.
    let mut f_j = [[0.0; 3]; 3];
    let mut m_j = [[0.0; 3]; 3];
    let arm = [brefd, crefd, brefd];
    for j in 0..3 {
        // d(alpha_hat)/d(u_j') and d(beta_hat)/d(u_j').
        let da = -terms.v_alpha[j] / (vee * na) * crefd / (2.0 * vee);
        let db = -terms.v_beta[j] / (vee * nb) * brefd / (2.0 * vee);
        for l in 0..3 {
            f_j[j][l] = qs * (terms.cf_alpha[l] * da + terms.cf_beta[l] * db);
            m_j[j][l] = qs * arm[l] * (terms.cm_alpha[l] * da + terms.cm_beta[l] * db);
        }
    }
    let speed = [je::U, je::V, je::W];
    let rates = [je::P, je::Q, je::R];
    let mut e = [[0.0; NSYS]; NSYS];
    for k in 0..3 {
        for (j, &col) in speed.iter().enumerate() {
            e[speed[k]][col] = (0..3).map(|l| mainv[k][l] * f_j[j][l]).sum();
            e[rates[k]][col] = (0..3).map(|l| riinv[k][l] * m_j[j][l]).sum();
        }
    }
    e
}

/// Why [`with_rate_terms`] gave up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SingularRateTerms;

impl std::fmt::Display for SingularRateTerms {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("I - E is singular: the rate terms cancel the mass")
    }
}

impl std::error::Error for SingularRateTerms {}

/// `SYSMAT`'s system with the rate terms: `A' = (I - E)^-1 A`, and the
/// same for `B` and `R`. With all rate terms zero this returns `ss`
/// unchanged, bit for bit.
///
/// # Errors
/// [`SingularRateTerms`] when `I - E` has a zero pivot.
pub fn with_rate_terms(
    ss: &StateSpace,
    inp: &SysInputs,
    terms: &RateTerms,
) -> Result<StateSpace, SingularRateTerms> {
    let e = rate_matrix(inp, terms);
    if e.iter().flatten().all(|&x| x == 0.0) {
        return Ok(ss.clone());
    }
    let m = faer::Mat::<f64>::from_fn(NSYS, NSYS, |i, j| f64::from(u8::from(i == j)) - e[i][j]);
    let lu = m.partial_piv_lu();
    let u = lu.U();
    if (0..NSYS).any(|i| u[(i, i)] == 0.0 || !u[(i, i)].is_finite()) {
        return Err(SingularRateTerms);
    }
    let nc = ss.b.first().map_or(0, Vec::len);
    let rhs = faer::Mat::<f64>::from_fn(NSYS, NSYS + nc + 1, |i, j| {
        if j < NSYS {
            ss.a[i][j]
        } else if j < NSYS + nc {
            ss.b[i][j - NSYS]
        } else {
            ss.r[i]
        }
    });
    use faer::linalg::solvers::Solve;
    let x = lu.solve(&rhs);
    let mut out = ss.clone();
    for i in 0..NSYS {
        for j in 0..NSYS {
            out.a[i][j] = x[(i, j)];
        }
        for n in 0..nc {
            out.b[i][n] = x[(i, NSYS + n)];
        }
        out.r[i] = x[(i, NSYS + nc)];
    }
    Ok(out)
}
