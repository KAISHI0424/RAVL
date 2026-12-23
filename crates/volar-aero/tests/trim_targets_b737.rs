//! T784: random trim targets on b737 at its run case's Mach 0.7 (so every
//! solve goes through the Prandtl-Glauert stretch). Run case 1 trims CL by
//! alpha and the pitching moment by the elevator, with every other
//! variable set directly; here the aileron and the rudder trim the rolling
//! and yawing moments too, so each moment has a control. Any CL target in
//! [0.2, 0.9], from any start (alpha, beta, the rates and the five
//! deflections drawn at random; the directly set ones are then set, as
//! `EXEC` does), either trims or fails with one of AVL's own messages. A
//! converged trim meets CL and the three moments, and holds aileron and
//! rudder at zero (b737 is mirrored), within the last Newton step's
//! quadratic remainder (max(1e-12, largest last step squared); most
//! residuals are below 1e-15, in 3 or 4 steps), and ends with the rates
//! and the directly set controls at their values (the rates to round-off),
//! and the setup's solve at its state gives its solution bit for bit.
//!
//! A b737 setup (influence matrix, factorization, unit solutions) takes
//! about 15 s in a debug build, so the trims share one setup through
//! `exec_with_setup`, as AVL's session does while `LAIC`, `LSRD` and
//! `LVEL` stay true. That this changes nothing is checked here too: a trim
//! on the shared setup equals `exec`'s (its own setup) bit for bit, and at
//! three targets a fresh `solve_with_body_setup` at the trimmed state
//! equals the trim's solution bit for bit.

mod common;

use std::sync::OnceLock;

use common::{DTR, known_trim_message, load_case};
use proptest::prelude::*;
use volar_aero::{
    AxisOptions, OperatingPoint, Prepared, RunConstraints, TRIM_ITERATIONS, TrimError, Trimmed,
    case_constraints, constraint_residuals, exec, exec_with_setup, references,
    solve_with_body_setup,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::case::Case;

/// CL's constraint (`ICCL`) and the moments' (`ICMOMX`..`ICMOMZ`).
const CL: usize = 6;
const MOMENTS: [usize; 3] = [8, 9, 10];
/// The controls (variables 6 to 10, from 1): slat, flap, aileron,
/// elevator, rudder; a control's own constraint is 10 + its number.
const AILERON: usize = 7;
const RUDDER: usize = 9;

struct B737 {
    case: Case,
    mesh: Mesh,
    run: RunConstraints,
    /// The run case's table with aileron on Cl and rudder on Cn.
    icon: Vec<usize>,
    /// The one setup every trim here shares (Mach 0.7, the run case's
    /// point for the reference and the bodies' setup).
    setup: Prepared,
}

fn b737() -> &'static B737 {
    static B: OnceLock<B737> = OnceLock::new();
    B.get_or_init(|| {
        let (case, mesh) = load_case("b737");
        let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
        let mut icon = run.icon.clone();
        icon[AILERON] = MOMENTS[0];
        icon[RUDDER] = MOMENTS[2];
        let setup = Prepared::new(&case.avl, &mesh, run.mach, run.xyz_ref, run.xyz_ref).unwrap();
        B737 {
            case,
            mesh,
            run,
            icon,
            setup,
        }
    })
}

/// The run case as the task reads it: alpha on CL, elevator on Cm, the
/// rest direct (all zero), at Mach 0.7; b737 has no body and no design.
#[test]
fn the_run_case_trims_what_the_task_says() {
    let b = b737();
    assert_eq!(
        b.case.avl.control_names(),
        ["slat", "flap", "aileron", "elevator", "rudder"]
    );
    assert!(b.mesh.bodies.is_empty());
    assert_eq!(b.mesh.n_designs, 0);
    assert_eq!(b.run.icon, [CL, 2, 3, 4, 5, 11, 12, 13, MOMENTS[1], 15]);
    assert_eq!(b.run.conval[CL - 1], 0.544438);
    assert!(b.run.conval[1..5].iter().all(|&v| v == 0.0));
    assert!(b.run.conval[10..].iter().all(|&v| v == 0.0));
    assert!(MOMENTS.iter().all(|&m| b.run.conval[m - 1] == 0.0));
    assert_eq!(b.run.mach, 0.7);
    assert_eq!(b.icon, [CL, 2, 3, 4, 5, 11, 12, 8, 9, 10]);
}

/// The start state (degrees for the angles and deflections,
/// `pb/2V`-style values for the rates) and the constraint values for `cl`.
fn start(
    cl: f64,
    alpha: f64,
    beta: f64,
    rates: [f64; 3],
    delcon: [f64; 5],
) -> (OperatingPoint, Vec<f64>) {
    let b = b737();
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
    (start, conval)
}

/// One trim of b737 to `cl` from a start, on the shared setup.
fn trim(
    cl: f64,
    alpha: f64,
    beta: f64,
    rates: [f64; 3],
    delcon: [f64; 5],
) -> Result<Trimmed, TrimError> {
    let b = b737();
    let (start, conval) = start(cl, alpha, beta, rates, delcon);
    exec_with_setup(
        &b.setup,
        &b.case.avl,
        &b.mesh,
        &b.icon,
        &conval,
        &start,
        &[],
        TRIM_ITERATIONS,
        AxisOptions::default(),
    )
}

/// What a converged trim must hold; the largest CL and moment residuals.
fn check_trimmed(cl: f64, t: &Trimmed) -> Result<(f64, f64), TestCaseError> {
    let b = b737();
    let mut conval = b.run.conval.clone();
    conval[CL - 1] = cl;
    let refs = references(&b.case.avl.header);
    let res = constraint_residuals(
        &b.icon,
        &conval,
        &t.point,
        &t.solution.totals.loads,
        &refs,
        AxisOptions::default(),
    )
    .unwrap();
    prop_assert_eq!(res.len(), 10);
    prop_assert_eq!(t.point.mach, 0.7);
    // Beta, slat and flap are set directly and stay exactly zero; the
    // rates are set directly too, but the Newton step solves their rows
    // with the others, so they pick up round-off.
    prop_assert_eq!(t.point.beta, 0.0);
    prop_assert_eq!(res[1], 0.0);
    prop_assert_eq!((t.point.delcon[0], t.point.delcon[1]), (0.0, 0.0));
    let w = t.point.wrot;
    for r in [res[2], res[3], res[4], w.x, w.y, w.z] {
        prop_assert!(r.abs() <= 1e-20, "CL {cl}: rate {r:e}");
    }
    let cl_res = res[0].abs();
    let m_res = [res[7], res[8], res[9]]
        .iter()
        .fold(0.0f64, |m, r| m.max(r.abs()));
    prop_assert_eq!(t.solution.totals.loads.cl - cl, res[0]);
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
    // The loop stops once every step is below EPS, so CL, the moments and
    // the variables trimmed to zero by symmetry keep the last step's
    // quadratic remainder, not round-off: bound them by the largest last
    // step squared (Kaishi, 2026-12-11, as on bd; a 3-step trim ended with
    // the rudder at 1.75e-12).
    let biggest = last.step.iter().fold(0.0f64, |m, s| m.max(s.abs()));
    let remainder = 1e-12f64.max(biggest * biggest);
    prop_assert!(
        cl_res <= remainder,
        "CL {cl}: residual {cl_res:e} > {remainder:e}"
    );
    prop_assert!(
        m_res <= remainder,
        "CL {cl}: moment residual {m_res:e} > {remainder:e}"
    );
    // b737 is mirrored: no aileron and no rudder at the trim.
    for k in [2, 4] {
        prop_assert!(
            t.point.delcon[k].abs() <= remainder,
            "CL {cl}: control {k} at {:e}",
            t.point.delcon[k]
        );
    }
    // The last step was below EXEC's limit.
    // The setup's solve at the state gives the trim's solution bit for
    // bit.
    let again = b.setup.solve(&b.case.avl, &b.mesh, &t.point, &[]).unwrap();
    prop_assert!(again == t.solution, "CL {cl}: the re-solve differs");
    Ok((cl_res, m_res))
}

fn check(
    cl: f64,
    alpha: f64,
    beta: f64,
    rates: [f64; 3],
    delcon: [f64; 5],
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
            prop_assert!(known_trim_message(&m, 10), "CL {cl}: {m:?} ({e:?})");
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn random_targets_trim_or_fail_as_avl_does(
        cl in 0.2f64..=0.9,
        alpha in -10.0f64..15.0,
        beta in -10.0f64..10.0,
        rates in prop::array::uniform3(-0.1f64..0.1),
        delcon in prop::array::uniform5(-20.0f64..20.0),
    ) {
        check(cl, alpha, beta, rates, delcon)?;
    }
}

/// From a zero start every CL from 0.2 to 0.9 (step 0.05) trims, and
/// alpha grows with the target.
#[test]
fn every_target_trims_from_rest() {
    let mut last_alpha = f64::NEG_INFINITY;
    let mut steps = Vec::new();
    for k in 0..=14 {
        let cl = 0.2 + 0.05 * f64::from(k);
        let t = trim(cl, 0.0, 0.0, [0.0; 3], [0.0; 5])
            .unwrap_or_else(|e| panic!("CL {cl}: {}", e.message()));
        check_trimmed(cl, &t).unwrap();
        assert!(t.point.alpha > last_alpha, "CL {cl}");
        last_alpha = t.point.alpha;
        steps.push(t.steps.len());
    }
    eprintln!("steps {steps:?}");
    assert_eq!(steps.len(), 15);
    assert!(steps.iter().all(|n| (3..=4).contains(n)), "{steps:?}");
}

/// The shared setup changes nothing: at three targets, from rest and from
/// a disturbed start, the trim equals `exec`'s with its own setup, and a
/// fresh solve at the trimmed state gives its solution, bit for bit.
#[test]
fn the_shared_setup_is_a_fresh_one() {
    let b = b737();
    let starts = [
        (0.2, 0.0, 0.0, [0.0; 3], [0.0; 5]),
        (
            0.544438,
            3.0,
            -2.0,
            [0.01, -0.02, 0.03],
            [1.0, -2.0, 3.0, -4.0, 5.0],
        ),
        (
            0.9,
            12.0,
            5.0,
            [-0.05, 0.05, -0.05],
            [-10.0, 10.0, -10.0, 10.0, -10.0],
        ),
    ];
    for (cl, alpha, beta, rates, delcon) in starts {
        let shared = trim(cl, alpha, beta, rates, delcon).unwrap();
        let (p, conval) = start(cl, alpha, beta, rates, delcon);
        let own = exec(
            &b.case.avl,
            &b.mesh,
            &b.icon,
            &conval,
            &p,
            &[],
            TRIM_ITERATIONS,
            AxisOptions::default(),
            b.run.xyz_ref,
        )
        .unwrap();
        assert!(own == shared, "CL {cl}: exec differs");
        let fresh =
            solve_with_body_setup(&b.case.avl, &b.mesh, &shared.point, &[], b.run.xyz_ref).unwrap();
        assert!(fresh == shared.solution, "CL {cl}: the fresh solve differs");
    }
}

/// The checks can fail: a trim to another CL misses its target, and a
/// solution off by one rounding in CL is not the trim's.
#[test]
fn a_wrong_target_or_solution_is_caught() {
    let t = trim(0.544438, 0.0, 0.0, [0.0; 3], [0.0; 5]).unwrap();
    assert!(check_trimmed(0.544438, &t).is_ok());
    assert!(check_trimmed(0.544438 + 1e-7, &t).is_err());
    let mut wrong = t.clone();
    wrong.solution.totals.loads.cl += 1e-15;
    assert!(check_trimmed(0.544438, &wrong).is_err());
}

/// A setup for another Mach number is refused.
#[test]
#[should_panic(expected = "the setup is for another Mach number")]
fn a_setup_for_another_mach_number_is_refused() {
    let b = b737();
    let (mut p, conval) = start(0.544438, 0.0, 0.0, [0.0; 3], [0.0; 5]);
    p.mach = 0.0;
    let _ = exec_with_setup(
        &b.setup,
        &b.case.avl,
        &b.mesh,
        &b.icon,
        &conval,
        &p,
        &[],
        TRIM_ITERATIONS,
        AxisOptions::default(),
    );
}
