//! T751: EXEC builds the influence matrices, unit solutions, velocity
//! matrices and body setup once per trim ([`volar_aero::Prepared`]), as AVL
//! keeps them across its Newton iterations. One setup serves any number
//! of states with results bit for bit equal to a fresh solve, and a Newton
//! iteration then costs a small part of a full solve.

mod common;

use common::load_case;
use volar_aero::{
    AxisOptions, CaseOutcome, OperatingPoint, Prepared, Session, TRIM_ITERATIONS, case_constraints,
    exec, solve_with_body_setup,
};
use volar_geom::Vec3;
use volar_testdata::sample_cases;

/// The timing tests and the test that keeps every core busy take turns,
/// so no timing is measured while the machine is loaded by this file.
static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn turn() -> std::sync::MutexGuard<'static, ()> {
    TURN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn state(run: &volar_aero::RunConstraints, n: usize, k: f64) -> OperatingPoint {
    OperatingPoint {
        alpha: 0.03 * k,
        beta: -0.02 * k,
        wrot: Vec3::new(0.01 * k, -0.004 * k, 0.006 * k),
        delcon: (0..n).map(|i| k * (i as f64 + 1.0)).collect(),
        mach: run.mach,
        xyz_ref: run.xyz_ref,
        cdref: run.cdref,
    }
}

#[test]
fn one_setup_serves_every_state_bit_for_bit() {
    for name in ["plane", "bd", "supra"] {
        let (case, mesh) = load_case(name);
        let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
        let d = vec![0.0; mesh.n_designs];
        // The bodies' setup point may differ from the reference point
        // (T098): use another one.
        let body_ref = [run.xyz_ref[0] + 0.3, run.xyz_ref[1], run.xyz_ref[2] - 0.1];
        let prepared = Prepared::new(&case.avl, &mesh, run.mach, run.xyz_ref, body_ref).unwrap();
        for k in [0.0, 1.0, -2.0, 0.5] {
            let p = state(&run, mesh.n_controls, k);
            assert!(prepared.serves(&p));
            let fresh = solve_with_body_setup(&case.avl, &mesh, &p, &d, body_ref).unwrap();
            assert_eq!(
                prepared.solve(&case.avl, &mesh, &p, &d).unwrap(),
                fresh,
                "{name} {k}"
            );
        }
        // Another Mach number or reference point is not served.
        let mut other = state(&run, mesh.n_controls, 1.0);
        other.mach += 0.1;
        assert!(!prepared.serves(&other));
        let mut other = state(&run, mesh.n_controls, 1.0);
        other.xyz_ref[0] += 1e-12;
        assert!(!prepared.serves(&other));
    }
}

#[test]
#[should_panic(expected = "another Mach number or reference point")]
fn a_setup_refuses_another_mach_number() {
    let (case, mesh) = load_case("plane");
    let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let prepared = Prepared::new(&case.avl, &mesh, run.mach, run.xyz_ref, run.xyz_ref).unwrap();
    let mut p = state(&run, mesh.n_controls, 1.0);
    p.mach = 0.3;
    let _ = prepared.solve(&case.avl, &mesh, &p, &[]);
}

/// A Newton iteration (a solve from the setup) costs under half of a
/// full solve on bd (484 vortices, bodies). The solver crates build
/// optimised in tests too (T908), where an iteration is about a tenth of
/// a full solve alone and came to 1/4.8 once under load; Kaishi approved
/// this looser margin (was a fifth) on 2026-12-11. The fastest of three
/// runs is compared.
#[test]
fn an_iteration_costs_a_small_part_of_a_full_solve() {
    let _turn = turn();
    let (case, mesh) = load_case("bd");
    let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let p = state(&run, mesh.n_controls, 1.0);
    let d = vec![0.0; mesh.n_designs];
    let fastest = |f: &dyn Fn()| {
        (0..3)
            .map(|_| {
                let t = std::time::Instant::now();
                f();
                t.elapsed()
            })
            .min()
            .unwrap()
    };
    let prepared = Prepared::new(&case.avl, &mesh, run.mach, run.xyz_ref, run.xyz_ref).unwrap();
    let iteration = fastest(&|| {
        prepared.solve(&case.avl, &mesh, &p, &d).unwrap();
    });
    let full = fastest(&|| {
        solve_with_body_setup(&case.avl, &mesh, &p, &d, run.xyz_ref).unwrap();
    });
    eprintln!("bd: iteration {iteration:?}, full solve {full:?}");
    assert!(
        iteration * 2 < full,
        "iteration {iteration:?}, full solve {full:?}"
    );
}

/// T768: a [`Session`] keeps its setup from one run case to the next while
/// the Mach number and the points stay the same. `execute_all` on every
/// reference session must give exactly what a loop of fresh [`exec`]
/// calls gives, with the state and the bodies' setup point carried by
/// hand. 22 of the 89 cases run at the previous case's Mach number and
/// points, so they reuse its setup.
#[test]
fn a_kept_setup_changes_no_result() {
    let _turn = turn();
    use rayon::prelude::*;
    let counts: Vec<(usize, usize)> = sample_cases()
        .par_iter()
        .map(|name| {
            let (case, mesh) = load_case(name);
            let d = vec![0.0; mesh.n_designs];
            let axes = AxisOptions::default();
            let kept = Session::new()
                .execute_all(&case.avl, &mesh, &case.run, &d, axes)
                .unwrap();
            let mut bodies = Session::new();
            let mut left: Option<OperatingPoint> = None;
            let mut reused = 0;
            let mut last: Option<(f64, [f64; 3], [f64; 3])> = None;
            for (ir, outcome) in kept.iter().enumerate() {
                let run =
                    case_constraints(&case.run, &case.avl.header, mesh.n_controls, ir).unwrap();
                assert!(!matches!(outcome, CaseOutcome::SharedConstraint), "{name}");
                let mut start = Session::new().start(&run, mesh.n_controls);
                if let Some(l) = &left {
                    start.alpha = l.alpha;
                    start.beta = l.beta;
                    start.wrot = l.wrot;
                    start.delcon.clone_from(&l.delcon);
                }
                let body_ref = bodies.enter(run.mach, run.xyz_ref);
                let key = (run.mach, run.xyz_ref, body_ref);
                reused += usize::from(last == Some(key));
                last = Some(key);
                let fresh = exec(
                    &case.avl,
                    &mesh,
                    &run.icon,
                    &run.conval,
                    &start,
                    &d,
                    TRIM_ITERATIONS,
                    axes,
                    body_ref,
                );
                let same = match (&fresh, outcome) {
                    (Ok(f), CaseOutcome::Trimmed(k)) => f == k.as_ref(),
                    (Err(f), CaseOutcome::Failed(k)) => f == k,
                    _ => false,
                };
                assert!(same, "{name} case {}", ir + 1);
                left = match &fresh {
                    Ok(t) => Some(t.point.clone()),
                    Err(e) => e.point().cloned(),
                };
            }
            (kept.len(), reused)
        })
        .collect();
    let cases: usize = counts.iter().map(|c| c.0).sum();
    let reused: usize = counts.iter().map(|c| c.1).sum();
    eprintln!("{cases} run cases, {reused} with the previous case's setup");
    assert_eq!((counts.len(), cases, reused), (55, 89, 22));
}

/// T768: the second of two run cases at the same Mach number and points
/// reuses the first one's setup and costs under half of it (bd's case 1
/// executed twice; the fastest of three sessions is compared).
#[test]
fn the_next_case_reuses_the_setup() {
    let _turn = turn();
    let (case, mesh) = load_case("bd");
    let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let d = vec![0.0; mesh.n_designs];
    let axes = AxisOptions::default();
    let mut times = Vec::new();
    for _ in 0..3 {
        let mut session = Session::new();
        let t = std::time::Instant::now();
        let first = session
            .exec(&case.avl, &mesh, &run, &d, TRIM_ITERATIONS, axes)
            .unwrap();
        let t1 = t.elapsed();
        let t = std::time::Instant::now();
        let second = session
            .exec(&case.avl, &mesh, &run, &d, TRIM_ITERATIONS, axes)
            .unwrap();
        let t2 = t.elapsed();
        // The second starts where the first ended: one round-off step.
        assert_eq!(second.steps.len(), 1);
        assert!((second.point.alpha - first.point.alpha).abs() < 1e-12);
        times.push((t1, t2));
    }
    let first = times.iter().map(|t| t.0).min().unwrap();
    let second = times.iter().map(|t| t.1).min().unwrap();
    eprintln!("bd: first case {first:?}, the same case again {second:?}");
    assert!(second * 2 < first, "first {first:?}, second {second:?}");
}
