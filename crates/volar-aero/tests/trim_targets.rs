//! T773: random trim targets on plane. Plane's run case trims CL by alpha
//! and the roll, pitch and yaw moments to zero by aileron, elevator and
//! rudder. Any CL target in [0.2, 1.0], from any start (alpha, the rates
//! and the deflections drawn at random; beta and the rates are then set
//! directly, as `EXEC` does), either trims or fails with one of AVL's own
//! messages. A converged trim meets every constraint (CL and the moments
//! to 1e-12, tighter than the task's 1e-8 and 1e-10, as the quadratic
//! convergence leaves at most 2e-15; beta exactly; the rates to
//! round-off), and a fresh solve at its state gives its solution bit for
//! bit.

mod common;

use std::sync::OnceLock;

use common::{DTR, known_trim_message, load_case};
use proptest::prelude::*;
use volar_aero::{
    AxisOptions, OperatingPoint, RunConstraints, TRIM_ITERATIONS, TrimError, Trimmed,
    case_constraints, constraint_residuals, exec, references, solve,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::case::Case;

/// CL's constraint (`ICCL`) and the moments' (`ICMOMX`..`ICMOMZ`).
const CL: usize = 6;
const MOMENTS: [usize; 3] = [8, 9, 10];

struct Plane {
    case: Case,
    mesh: Mesh,
    run: RunConstraints,
}

fn plane() -> &'static Plane {
    static PLANE: OnceLock<Plane> = OnceLock::new();
    PLANE.get_or_init(|| {
        let (case, mesh) = load_case("plane");
        let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
        Plane { case, mesh, run }
    })
}

/// The run case's constraint table: CL by alpha, beta and the rates
/// direct, then aileron, elevator and rudder on Cl, Cm and Cn.
#[test]
fn the_run_case_trims_what_the_task_says() {
    let p = plane();
    assert_eq!(
        p.case.avl.control_names(),
        ["aileron", "elevator", "rudder"]
    );
    assert_eq!(
        p.run.icon,
        [CL, 2, 3, 4, 5, MOMENTS[0], MOMENTS[1], MOMENTS[2]]
    );
    assert_eq!(p.run.conval[CL - 1], 0.390_510);
    assert!(p.run.conval[1..5].iter().all(|&v| v == 0.0));
    assert!(MOMENTS.iter().all(|&m| p.run.conval[m - 1] == 0.0));
}

/// One trim of plane to `cl` from `start` (degrees for the angles and
/// deflections, `pb/2V`-style values for the rates).
fn trim(
    cl: f64,
    alpha: f64,
    beta: f64,
    rates: [f64; 3],
    delcon: [f64; 3],
) -> Result<Trimmed, TrimError> {
    let p = plane();
    let mut conval = p.run.conval.clone();
    conval[CL - 1] = cl;
    let start = OperatingPoint {
        alpha: alpha * DTR,
        beta: beta * DTR,
        wrot: Vec3::new(rates[0], rates[1], rates[2]),
        delcon: delcon.to_vec(),
        mach: p.run.mach,
        xyz_ref: p.run.xyz_ref,
        cdref: p.run.cdref,
    };
    exec(
        &p.case.avl,
        &p.mesh,
        &p.run.icon,
        &conval,
        &start,
        &[0.0; 0],
        TRIM_ITERATIONS,
        AxisOptions::default(),
        p.run.xyz_ref,
    )
}

/// What a converged trim must hold; the largest CL and moment residuals.
fn check_trimmed(cl: f64, t: &Trimmed) -> Result<(f64, f64), TestCaseError> {
    let p = plane();
    let mut conval = p.run.conval.clone();
    conval[CL - 1] = cl;
    let refs = references(&p.case.avl.header);
    let res = constraint_residuals(
        &p.run.icon,
        &conval,
        &t.point,
        &t.solution.totals.loads,
        &refs,
        AxisOptions::default(),
    )
    .unwrap();
    // Beta is set directly and never moves. The rates are set directly
    // too, but the Newton step solves their rows with the others (in
    // stability axes), so they pick up round-off: at most 1e-20 here
    // (the largest seen is 3e-29).
    prop_assert_eq!(res[1], 0.0);
    prop_assert_eq!(t.point.beta, 0.0);
    let w = t.point.wrot;
    for r in [res[2], res[3], res[4], w.x, w.y, w.z] {
        prop_assert!(r.abs() <= 1e-20, "CL {cl}: rate {r:e}");
    }
    let cl_res = res[0].abs();
    let m_res = res[5..].iter().fold(0.0f64, |m, r| m.max(r.abs()));
    prop_assert!(cl_res <= 1e-12, "CL {cl}: residual {cl_res:e}");
    prop_assert!(m_res <= 1e-12, "CL {cl}: moment residual {m_res:e}");
    prop_assert_eq!(t.solution.totals.loads.cl - cl, res[0]);
    // The last step was below EXEC's limit.
    let last = t.steps.last().unwrap();
    prop_assert!(last.step.iter().all(|s| s.abs() < volar_aero::TRIM_EPS));
    // A fresh solve at the state gives the trim's solution bit for bit.
    let fresh = solve(&p.case.avl, &p.mesh, &t.point, &[]).unwrap();
    prop_assert!(fresh == t.solution, "CL {cl}: the re-solve differs");
    Ok((cl_res, m_res))
}

fn check(
    cl: f64,
    alpha: f64,
    beta: f64,
    rates: [f64; 3],
    delcon: [f64; 3],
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
            prop_assert!(known_trim_message(&m, 8), "CL {cl}: {m:?} ({e:?})");
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn random_targets_trim_or_fail_as_avl_does(
        cl in 0.2f64..=1.0,
        alpha in -10.0f64..15.0,
        beta in -10.0f64..10.0,
        rates in prop::array::uniform3(-0.1f64..0.1),
        delcon in prop::array::uniform3(-20.0f64..20.0),
    ) {
        check(cl, alpha, beta, rates, delcon)?;
    }
}

/// From a zero start every CL from 0.2 to 1.0 (step 0.05) trims, in a
/// handful of steps, and alpha grows with the target.
#[test]
fn every_target_trims_from_rest() {
    let mut last_alpha = f64::NEG_INFINITY;
    let mut trimmed = 0;
    for k in 0..=16 {
        let cl = 0.2 + 0.05 * f64::from(k);
        let t = trim(cl, 0.0, 0.0, [0.0; 3], [0.0; 3])
            .unwrap_or_else(|e| panic!("CL {cl}: {}", e.message()));
        check_trimmed(cl, &t).unwrap();
        assert!(
            (2..=6).contains(&t.steps.len()),
            "CL {cl}: {} steps",
            t.steps.len()
        );
        assert!(t.point.alpha > last_alpha, "CL {cl}");
        last_alpha = t.point.alpha;
        trimmed += 1;
    }
    assert_eq!(trimmed, 17);
}

/// The checks can fail: a trim to another CL misses its target.
#[test]
fn a_wrong_target_is_caught() {
    let t = trim(0.5, 0.0, 0.0, [0.0; 3], [0.0; 3]).unwrap();
    assert!(check_trimmed(0.5, &t).is_ok());
    assert!(check_trimmed(0.5 + 1e-7, &t).is_err());
}
