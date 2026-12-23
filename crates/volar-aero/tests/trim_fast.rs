//! T792 (improvement plan B3c): trim inside the prepared model with the
//! fast solve (`exec_fast_with_setup`).
//!
//! Every run case of every sample is trimmed from a fresh start twice on
//! one setup: with `EXEC`'s own solves (`exec_with_setup`) and with the
//! fast ones. On every case that trims, the fast trim's state (alpha,
//! beta, rates per unit length, deflections) equals EXEC's to 1e-10, and
//! a case that fails fails the same way. The exact path is unchanged
//! (the trim tests pin it against AVL).

mod common;

use common::{DTR, load_case};
use volar_aero::{
    AxisOptions, OperatingPoint, Prepared, Session, TRIM_ITERATIONS, TrimError, case_constraints,
    exec_fast_with_setup, exec_with_setup,
};
use volar_testdata::sample_cases;

const TOL: f64 = 1e-10;

/// The largest difference of two states: angles in degrees, rates as
/// AVL's nondimensional pb/2V, qc/2V, rb/2V, deflections in degrees.
fn apart(a: &OperatingPoint, b: &OperatingPoint, bref: f64, cref: f64) -> f64 {
    let mut d = [
        (a.alpha - b.alpha).abs() / DTR,
        (a.beta - b.beta).abs() / DTR,
        (a.wrot.x - b.wrot.x).abs() * bref / 2.0,
        (a.wrot.y - b.wrot.y).abs() * cref / 2.0,
        (a.wrot.z - b.wrot.z).abs() * bref / 2.0,
    ]
    .into_iter()
    .fold(0.0f64, f64::max);
    for (x, y) in a.delcon.iter().zip(&b.delcon) {
        d = d.max((x - y).abs());
    }
    if d.is_nan() { f64::INFINITY } else { d }
}

fn kind(e: &TrimError) -> &'static str {
    match e {
        TrimError::Constraint(_) => "constraint",
        TrimError::Solve(_) => "solve",
        TrimError::Singular { .. } => "singular",
        TrimError::TooLarge { .. } => "too large",
        TrimError::NotConverged { .. } => "not converged",
    }
}

#[test]
fn the_fast_trim_reaches_execs_state() {
    use rayon::prelude::*;
    let results: Vec<(usize, usize, usize, f64)> = sample_cases()
        .par_iter()
        .map(|name| {
            let (case, mesh) = load_case(name);
            let h = &case.avl.header;
            let (bref, cref) = (h.bref_used(), h.cref_used());
            let d = vec![0.0; mesh.n_designs];
            let axes = AxisOptions::default();
            let (mut trimmed, mut failed, mut more_steps, mut worst) = (0, 0, 0, 0.0f64);
            for ir in 0.. {
                let Ok(run) = case_constraints(&case.run, h, mesh.n_controls, ir) else {
                    break;
                };
                let start = Session::new().start(&run, mesh.n_controls);
                let Ok(prep) = Prepared::new(&case.avl, &mesh, run.mach, run.xyz_ref, run.xyz_ref)
                else {
                    continue;
                };
                let go = |fast: bool| {
                    let f = if fast {
                        exec_fast_with_setup
                    } else {
                        exec_with_setup
                    };
                    f(
                        &prep,
                        &case.avl,
                        &mesh,
                        &run.icon,
                        &run.conval,
                        &start,
                        &d,
                        TRIM_ITERATIONS,
                        axes,
                    )
                };
                let what = format!("{name} case {}", ir + 1);
                match (go(false), go(true)) {
                    (Ok(e), Ok(f)) => {
                        let a = apart(&e.point, &f.point, bref, cref);
                        assert!(a <= TOL, "{what}: states {a:e} apart");
                        worst = worst.max(a);
                        trimmed += 1;
                        more_steps += usize::from(e.steps.len() != f.steps.len());
                    }
                    (Err(e), Err(f)) => {
                        assert_eq!(kind(&e), kind(&f), "{what}");
                        failed += 1;
                    }
                    (e, f) => panic!("{what}: {:?} vs {:?}", e.err(), f.err()),
                }
            }
            (trimmed, failed, more_steps, worst)
        })
        .collect();
    let trimmed: usize = results.iter().map(|r| r.0).sum();
    let failed: usize = results.iter().map(|r| r.1).sum();
    let other_steps: usize = results.iter().map(|r| r.2).sum();
    let worst = results.iter().map(|r| r.3).fold(0.0f64, f64::max);
    eprintln!(
        "{trimmed} cases trimmed, {failed} failed alike, {other_steps} with another step count, worst {worst:e}"
    );
    assert_eq!((trimmed, failed), (89, 0), "pin the counts");
}
