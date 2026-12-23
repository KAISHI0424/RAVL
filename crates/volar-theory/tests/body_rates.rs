//! T2018: the sample bodies' own rate derivatives (bd, supra, sub)
//! against slender-body theory, and against the closed form of AVL's
//! body force.
//!
//! T443 found AVL's body force (BDFORC) is the Lagally force on the
//! source line, `ρ U S'(x) w(x)` per length: half of slender-body
//! theory's `ρ U d(S w)/dx`. In pitch rate `w = q (x − x_r)`, so with
//! `q̂ = q c / 2U`, a body whose radius runs from zero at the nose to a
//! base `S_b` at `x_b` has (per AVL segment of area change `ΔS` at
//! midpoint `x_m`, AVL's own discretisation):
//!
//! ```text
//! AVL (Lagally):  CL_q = 4 Σ ΔS (x_m − x_r) / (Sref c)        → 4 [S_b (x_b − x_r) − Vol] / (Sref c)
//!                 Cm_q = −4 Σ ΔS (x_m − x_r)² / (Sref c²)     → −4 [S_b (x_b − x_r)² − 2 Vol (x_c − x_r)] / (Sref c²)
//! slender body:   CL_q = 4 S_b (x_b − x_r) / (Sref c)
//!                 Cm_q = −4 [S_b (x_b − x_r)² − Vol (x_c − x_r)] / (Sref c²)
//! ```
//!
//! Yaw rate is the same with `c → b` (`Cn_r b² = Cm_q c²`, `CY_r b =
//! CL_q c`). The derivatives are the bodies' unit-rate sensitivities
//! (`BodyForce.u`, AVL's `CMBDY_U`), at α = β = 0.
//!
//! Findings:
//! - The closed form of AVL's Lagally force matches VOLAR's BDFORC port in
//!   yaw (Cn_r, CY_r) to 1e-6 on all three. In pitch it matches to 7e-5
//!   (bd) and 2e-4 (supra): their body axes bend in z (by 0.003 and
//!   0.06), which the closed form leaves out and yaw does not see.
//! - Against slender-body theory, AVL's body pitch and yaw damping is 1.9
//!   (bd), 1.35 (supra) and 2.01 (sub, closed) times larger, and its
//!   CL_q has the other sign where the body ends in an open base: slender
//!   theory's base force is positive, AVL's Lagally force negative
//!   (−4 Vol dominates). Logged as AVL behaviour (T443's finding, now on
//!   the samples).

use volar_theory::body_field::body_rates;

fn check(case: &str, lagally_tol: f64, slender: [f64; 2]) {
    let r = body_rates(case);
    let rel = |a: f64, b: f64| (a / b - 1.0).abs();
    let ratio = r.cmq / r.cmq_slender;
    println!(
        "{case}: CL_q {:.5e} (Lagally {:.5e}, slender {:.5e}); Cm_q {:.5e} (Lagally {:.5e}, \
         slender {:.5e}, ratio {ratio:.4}); Cn_r b²/c² {:.5e}, CY_r b/c {:.5e}",
        r.clq,
        r.clq_lagally,
        r.clq_slender,
        r.cmq,
        r.cmq_lagally,
        r.cmq_slender,
        r.cnr * r.b_over_c.powi(2),
        r.cyr * r.b_over_c
    );
    assert!(rel(r.clq, r.clq_lagally) < lagally_tol, "{case}: CL_q");
    assert!(rel(r.cmq, r.cmq_lagally) < lagally_tol, "{case}: Cm_q");
    // Yaw is pitch with b for c (the yaw sees the straight-axis body).
    assert!(
        rel(r.cnr * r.b_over_c.powi(2), r.cmq_lagally) < 1e-6,
        "{case}: Cn_r"
    );
    assert!(
        rel(r.cyr * r.b_over_c, r.clq_lagally) < 1e-6,
        "{case}: CY_r"
    );
    assert!(r.cmq < 0.0 && r.cnr < 0.0, "{case}: damping");
    assert!((slender[0]..slender[1]).contains(&ratio), "{case}: {ratio}");
    if r.clq_slender.abs() > 1e-12 {
        assert!(r.clq * r.clq_slender < 0.0, "{case}: CL_q sign");
    }
}

#[test]
fn bd() {
    check("bd", 1e-4, [1.89, 1.91]);
}

#[test]
fn supra() {
    check("supra", 3e-4, [1.34, 1.36]);
}

#[test]
fn sub_closed_body() {
    check("sub", 1e-6, [2.00, 2.02]);
}
