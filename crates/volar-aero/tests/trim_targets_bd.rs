//! T781: random trim targets on bd, which has a body. Its run case 1 trims
//! CL by alpha, the rolling moment by beta, and the pitching and yawing
//! moments by elevator and rudder; the rates are set directly. With a
//! body, `EXEC`'s Jacobian misses the body's `-CD` in the lift row, so the
//! Newton loop converges more slowly than on plane (T773). Any CL target in
//! [0.3, 1.0], from any start (alpha, beta, the rates and the deflections
//! drawn at random; the rates are then set directly, as `EXEC` does),
//! either trims or fails with one of AVL's own messages. A converged trim
//! meets every constraint and ends at the symmetric state, all within the
//! last Newton step's quadratic remainder, max(1e-12, largest last step
//! squared): the loop stops at a step below 2e-5, whose error is quadratic
//! in it (Kaishi, 2026-12-07 for beta and the rudder, 2026-12-11 for CL
//! and the moments; a 3-step trim ended with a CL residual of 4.8e-12,
//! most trims of 4 steps stay below 1e-14). Beta and the rudder at zero are
//! the run case's
//! own reading of "beta exactly": beta is trimmed by the rolling moment
//! here, so its constraint is the rolling moment's), the rates at
//! round-off, and a fresh solve at its state with the same body setup
//! gives its solution bit for bit.

mod common;

use std::sync::OnceLock;

use common::{DTR, known_trim_message, load_case};
use proptest::prelude::*;
use volar_aero::{
    AxisOptions, OperatingPoint, RunConstraints, TRIM_ITERATIONS, TrimError, Trimmed,
    case_constraints, constraint_residuals, exec, references, solve_with_body_setup,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::case::Case;

/// CL's constraint (`ICCL`) and the moments' (`ICMOMX`..`ICMOMZ`).
const CL: usize = 6;
const MOMENTS: [usize; 3] = [8, 9, 10];

struct Bd {
    case: Case,
    mesh: Mesh,
    run: RunConstraints,
}

fn bd() -> &'static Bd {
    static BD: OnceLock<Bd> = OnceLock::new();
    BD.get_or_init(|| {
        let (case, mesh) = load_case("bd");
        let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
        Bd { case, mesh, run }
    })
}

/// The run case's constraint table: CL by alpha, the rolling moment by
/// beta, the rates direct, then elevator and rudder on Cm and Cn; and bd
/// has one body.
#[test]
fn the_run_case_trims_what_the_task_says() {
    let b = bd();
    assert_eq!(b.case.avl.control_names(), ["elevator", "rudder"]);
    assert_eq!(b.mesh.bodies.len(), 1);
    assert_eq!(b.mesh.n_designs, 0);
    assert_eq!(
        b.run.icon,
        [CL, MOMENTS[0], 3, 4, 5, MOMENTS[1], MOMENTS[2]]
    );
    assert_eq!(b.run.conval[CL - 1], 0.7);
    assert!(b.run.conval[2..5].iter().all(|&v| v == 0.0));
    assert!(MOMENTS.iter().all(|&m| b.run.conval[m - 1] == 0.0));
    assert_eq!(b.run.xyz_ref, [3.4, 0.0, 0.5]);
}

/// One trim of bd to `cl` from `start` (degrees for the angles and
/// deflections, `pb/2V`-style values for the rates), with the bodies set
/// up about the run case's point.
fn trim(
    cl: f64,
    alpha: f64,
    beta: f64,
    rates: [f64; 3],
    delcon: [f64; 2],
) -> Result<Trimmed, TrimError> {
    let b = bd();
    let mut conval = b.run.conval.clone();
    conval[CL - 1] = cl;
    let start = OperatingPoint {
        alpha: alpha * DTR,
        beta: beta * DTR,
        wrot: Vec3::new(rates[0], rates[1], rates[2]),
        delcon: delcon.to_vec(),
        mach: b.run.mach,
        xyz_ref: b.run.xyz_ref,
        cdref: b.run.cdref,
    };
    exec(
        &b.case.avl,
        &b.mesh,
        &b.run.icon,
        &conval,
        &start,
        &[],
        TRIM_ITERATIONS,
        AxisOptions::default(),
        b.run.xyz_ref,
    )
}

/// What a converged trim must hold; the largest CL and moment residuals.
fn check_trimmed(cl: f64, t: &Trimmed) -> Result<(f64, f64), TestCaseError> {
    let b = bd();
    let mut conval = b.run.conval.clone();
    conval[CL - 1] = cl;
    let refs = references(&b.case.avl.header);
    let res = constraint_residuals(
        &b.run.icon,
        &conval,
        &t.point,
        &t.solution.totals.loads,
        &refs,
        AxisOptions::default(),
    )
    .unwrap();
    // The rates are set directly, but the Newton step solves their rows
    // with the others, so they pick up round-off (at most 1e-20).
    let w = t.point.wrot;
    for r in [res[2], res[3], res[4], w.x, w.y, w.z] {
        prop_assert!(r.abs() <= 1e-20, "CL {cl}: rate {r:e}");
    }
    let cl_res = res[0].abs();
    let m_res = [res[1], res[5], res[6]]
        .iter()
        .fold(0.0f64, |m, r| m.max(r.abs()));
    prop_assert_eq!(t.solution.totals.loads.cl - cl, res[0]);
    // The loop stops once every step is below EPS (2e-5), so a variable
    // trimmed to zero by symmetry keeps the last step's quadratic
    // remainder, not round-off: bound it by the largest last step squared
    // (Kaishi, 2026-12-07; a bd trim of 3 steps ended at 2.5e-12).
    // EXEC's EPS test reads alpha and beta in radians (the step holds
    // them in degrees, as AVL prints them) and the rest as they are.
    let last = t.steps.last().unwrap();
    prop_assert!(
        last.step
            .iter()
            .enumerate()
            .all(|(k, s)| s.abs() * if k < 2 { DTR } else { 1.0 } < volar_aero::TRIM_EPS),
        "CL {cl}: the last step {:?} is not below EPS",
        last.step
    );
    let biggest = last.step.iter().fold(0.0f64, |m, s| m.max(s.abs()));
    let remainder = 1e-12f64.max(biggest * biggest);
    // The CL and moment residuals keep the same remainder (Kaishi,
    // 2026-12-11; a 3-step trim ended at CL residual 4.8e-12).
    prop_assert!(
        cl_res <= remainder,
        "CL {cl}: residual {cl_res:e} > {remainder:e}"
    );
    prop_assert!(
        m_res <= remainder,
        "CL {cl}: moment residual {m_res:e} > {remainder:e}"
    );
    // bd is symmetric: no sideslip and no rudder at the trim.
    prop_assert!(
        t.point.beta.abs() <= remainder,
        "CL {cl}: beta {:e}",
        t.point.beta
    );
    prop_assert!(
        t.point.delcon[1].abs() <= remainder,
        "CL {cl}: rudder {:e}",
        t.point.delcon[1]
    );
    // A fresh solve at the state, bodies about the same point, gives the
    // trim's solution bit for bit.
    let fresh = solve_with_body_setup(&b.case.avl, &b.mesh, &t.point, &[], b.run.xyz_ref).unwrap();
    prop_assert!(fresh == t.solution, "CL {cl}: the re-solve differs");
    Ok((cl_res, m_res))
}

fn check(
    cl: f64,
    alpha: f64,
    beta: f64,
    rates: [f64; 3],
    delcon: [f64; 2],
) -> Result<(), TestCaseError> {
    match trim(cl, alpha, beta, rates, delcon) {
        Ok(t) => {
            let (r, m) = check_trimmed(cl, &t)?;
            eprintln!(
                "TRIMMED CL {cl:.4} in {} steps: residuals {r:.1e} {m:.1e}",
                t.steps.len()
            );
        }
        Err(e) => {
            let m = e.message();
            eprintln!("FAILED CL {cl:.4}: {m}");
            prop_assert!(known_trim_message(&m, 7), "CL {cl}: {m:?} ({e:?})");
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn random_targets_trim_or_fail_as_avl_does(
        cl in 0.3f64..=1.0,
        alpha in -10.0f64..15.0,
        beta in -10.0f64..10.0,
        rates in prop::array::uniform3(-0.1f64..0.1),
        delcon in prop::array::uniform2(-20.0f64..20.0),
    ) {
        check(cl, alpha, beta, rates, delcon)?;
    }
}

/// From a zero start every CL from 0.3 to 1.0 (step 0.05) trims, and
/// alpha and the elevator's magnitude grow with the target.
#[test]
fn every_target_trims_from_rest() {
    let mut last_alpha = f64::NEG_INFINITY;
    let mut steps = Vec::new();
    for k in 0..=14 {
        let cl = 0.3 + 0.05 * f64::from(k);
        let t = trim(cl, 0.0, 0.0, [0.0; 3], [0.0; 2])
            .unwrap_or_else(|e| panic!("CL {cl}: {}", e.message()));
        check_trimmed(cl, &t).unwrap();
        assert!(t.point.alpha > last_alpha, "CL {cl}");
        last_alpha = t.point.alpha;
        steps.push(t.steps.len());
    }
    eprintln!("steps {steps:?}");
    assert_eq!(steps.len(), 15);
    // The missing body term costs bd no step from rest at these targets.
    assert!(steps.iter().all(|n| (3..=4).contains(n)), "{steps:?}");
}

/// The checks can fail: a trim to another CL misses its target, and a
/// solve with the bodies about another point is not the trim's.
#[test]
fn a_wrong_target_or_body_setup_is_caught() {
    let b = bd();
    let t = trim(0.7, 0.0, 0.0, [0.0; 3], [0.0; 2]).unwrap();
    assert!(check_trimmed(0.7, &t).is_ok());
    assert!(check_trimmed(0.7 + 1e-7, &t).is_err());
    let other =
        solve_with_body_setup(&b.case.avl, &b.mesh, &t.point, &[], [3.0, 0.0, 0.5]).unwrap();
    assert!(other != t.solution);
}

/// The case CI drew on 2026-12-07: 3 steps, the rudder at 2.5e-12 (the last
/// step's remainder), within the bound.
#[test]
fn a_three_step_trim_keeps_the_last_steps_remainder() {
    let t = trim(
        0.645280447136646,
        0.0,
        1.195720364182636,
        [0.0; 3],
        [0.0, -5.575029083711764],
    )
    .unwrap();
    assert_eq!(t.steps.len(), 3);
    assert!(t.point.delcon[1].abs() > 1e-12);
    check_trimmed(0.645280447136646, &t).unwrap();
}
