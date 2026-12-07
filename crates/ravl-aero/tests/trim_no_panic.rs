//! T775: `exec` never panics. Arbitrary constraint tables on vanilla and bd
//! (each variable on any constraint, shared ones included, as `X` runs
//! them; values large, small, zero, NaN and infinite) always give a trim or
//! a `TrimError` whose message is one of AVL's (or RAVL's singular-system
//! error, T767). A converged trim has a finite state.
//!
//! One session per sample keeps the solver setup; OPER's `I`
//! (`Session::clear_state`) makes every case start from zero.

mod common;

use std::sync::{Mutex, OnceLock};

use common::load_case;
use proptest::prelude::*;
use ravl_aero::{AxisOptions, RunConstraints, Session, TRIM_ITERATIONS, case_constraints};
use ravl_geom::mesh::Mesh;
use ravl_io::case::Case;

struct Sample {
    case: Case,
    mesh: Mesh,
    run: RunConstraints,
    session: Mutex<Session>,
}

fn sample(name: &str) -> &'static Sample {
    static SAMPLES: OnceLock<Vec<(String, Sample)>> = OnceLock::new();
    let all = SAMPLES.get_or_init(|| {
        ["vanilla", "bd"]
            .iter()
            .map(|n| {
                let (case, mesh) = load_case(n);
                let run =
                    case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
                let sample = Sample {
                    case,
                    mesh,
                    run,
                    session: Mutex::new(Session::new()),
                };
                (n.to_string(), sample)
            })
            .collect()
    });
    &all.iter().find(|(n, _)| n == name).unwrap().1
}

/// Whether `message` is one `EXEC` can print (or RAVL's singular system).
fn known_message(message: &str, n_variables: usize) -> bool {
    const LIMITS: [&str; 5] = [
        " Cannot trim.  Alpha too large.  a =",
        " Cannot trim.  Beta too large.  b =",
        " Cannot trim.  Roll rate too large.  pb/2V =",
        " Cannot trim.  Pitch rate too large.  qc/2V =",
        " Cannot trim.  Yaw rate too large.  rb/2V =",
    ];
    if let Some(head) = LIMITS.iter().find(|h| message.starts_with(*h)) {
        // AVL's list-directed value follows.
        return message[head.len()..].trim().parse::<f64>().is_ok();
    }
    if message == " Trim convergence failed" {
        return true;
    }
    message
        .strip_prefix(" matrix is singular: zero pivot in column ")
        .and_then(|c| c.parse::<usize>().ok())
        .is_some_and(|c| (1..=n_variables).contains(&c))
}

fn value() -> impl Strategy<Value = f64> {
    prop_oneof![
        4 => -1e3f64..1e3,
        4 => -1.0f64..1.0,
        1 => Just(0.0),
        1 => Just(f64::NAN),
        1 => Just(f64::INFINITY),
        1 => Just(f64::NEG_INFINITY),
    ]
}

/// Each variable's constraint (taken modulo the constraint count;
/// `usize::MAX` keeps the run case's own): some tables are the run case's,
/// some give every variable a constraint of its own (a shuffle), some are
/// drawn freely, so shared constraints are common.
fn constraints(n_variables: usize, n_constraints: usize) -> impl Strategy<Value = Vec<usize>> {
    prop_oneof![
        Just(vec![usize::MAX; n_variables]),
        Just((0..n_constraints).collect::<Vec<_>>())
            .prop_shuffle()
            .prop_map(move |v| v[..n_variables].to_vec()),
        prop::collection::vec(0usize..100, n_variables),
    ]
}

/// The constraint values: any (large, NaN, infinite) or all small.
fn values(n: usize) -> impl Strategy<Value = Vec<f64>> {
    prop_oneof![
        prop::collection::vec(value(), n),
        prop::collection::vec(-0.2f64..0.2, n),
    ]
}

fn check(name: &str, constraint: &[usize], values: &[f64]) -> Result<(), TestCaseError> {
    let s = sample(name);
    let n = s.mesh.n_controls;
    let mut run = s.run.clone();
    // Each variable on any constraint: the five flight ones and the
    // controls' own (1..=10+n).
    for (iv, &c) in constraint.iter().enumerate().take(5 + n) {
        if c != usize::MAX {
            run.icon[iv] = 1 + c % (10 + n);
        }
    }
    run.conval.copy_from_slice(&values[..10 + n]);
    let mut session = s
        .session
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    session.clear_state();
    let r = session.exec(
        &s.case.avl,
        &s.mesh,
        &run,
        &vec![0.0; s.mesh.n_designs],
        TRIM_ITERATIONS,
        AxisOptions::default(),
    );
    eprintln!(
        "OUTCOME {name} {}",
        match &r {
            Ok(_) => "ok".to_string(),
            Err(e) => e.message().split('=').next().unwrap().to_string(),
        }
    );
    match r {
        Ok(t) => {
            let p = &t.point;
            let mut state = vec![p.alpha, p.beta, p.wrot.x, p.wrot.y, p.wrot.z];
            state.extend(&p.delcon);
            prop_assert!(state.iter().all(|x| x.is_finite()), "{name}: {state:?}");
        }
        Err(e) => {
            let m = e.message();
            prop_assert!(known_message(&m, 5 + n), "{name}: {m:?} ({e:?})");
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn vanilla_trims_or_fails_as_avl_does(
        constraint in constraints(9, 14),
        values in values(14),
    ) {
        check("vanilla", &constraint, &values)?;
    }

    #[test]
    fn bd_trims_or_fails_as_avl_does(
        constraint in constraints(7, 12),
        values in values(12),
    ) {
        check("bd", &constraint, &values)?;
    }
}

#[test]
fn the_message_check_can_fail() {
    assert!(known_message(" Trim convergence failed", 9));
    assert!(known_message(
        " Cannot trim.  Alpha too large.  a =   95.0000000",
        9
    ));
    assert!(known_message(
        " matrix is singular: zero pivot in column 6",
        9
    ));
    assert!(!known_message(
        " matrix is singular: zero pivot in column 10",
        9
    ));
    assert!(!known_message(" Cannot trim.  Alpha too large.  a =  x", 9));
    assert!(!known_message(
        " ? the run case gives 3 controls; the file has 4",
        9
    ));
    assert!(!known_message("Trim convergence failed", 9));
}
