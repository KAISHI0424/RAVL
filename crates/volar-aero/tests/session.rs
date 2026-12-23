//! T708: `Session` runs the reference cases in order as AVL's session did
//! and keeps the bodies' setup between them, equal bit for bit to
//! `solve_with_body_setup` at `session_body_reference`.

mod common;

use common::{load_case, printed_point, solved};
use volar_aero::{Session, Solution, SolveError, session_body_reference, solve_with_body_setup};
use volar_testdata::{reference_case, sample_cases};

/// Reference ST outputs (run cases) and samples with bodies among them.
const COVERED: (usize, usize) = (89, 9);

/// Runs every ST output of `name` in order through one session; returns
/// the number of cases and whether the sample has bodies.
fn run_sample(name: &str) -> Result<(usize, bool), String> {
    let (case, mesh) = load_case(name);
    let outputs = reference_case(name).unwrap().stability;
    let deldes = vec![0.0; mesh.n_designs];
    let mut session = Session::new();
    for (ir, st) in outputs.iter().enumerate() {
        let what = format!("{name} st-{}", ir + 1);
        let p = printed_point(&case, st, ir, &what);
        let got: Result<Solution, SolveError> = session.solve(&case.avl, &mesh, &p, &deldes);
        let held = session_body_reference(&case.run, &case.avl.header, ir);
        if session.body_reference() != held {
            return Err(format!(
                "{what}: the session holds {:?}, the run file gives {held:?}",
                session.body_reference()
            ));
        }
        let want = solved(&case, &mesh, &p, ir, true);
        if got != want {
            return Err(format!("{what}: the session's solve differs"));
        }
    }
    Ok((outputs.len(), !mesh.bodies.is_empty()))
}

#[test]
fn a_session_runs_every_reference_case_as_the_reference_session_did() {
    use rayon::prelude::*;
    let names = sample_cases();
    let results: Vec<Result<(usize, bool), String>> =
        names.par_iter().map(|n| run_sample(n)).collect();
    let bad: Vec<&String> = results.iter().filter_map(|r| r.as_ref().err()).collect();
    assert!(bad.is_empty(), "{bad:#?}");
    let ok: Vec<(usize, bool)> = results.into_iter().flatten().collect();
    let cases = ok.iter().map(|c| c.0).sum::<usize>();
    let bodies = ok.iter().filter(|c| c.1).count();
    assert_eq!((cases, bodies), COVERED);
}

/// A session that starts at bd2's case 2 builds the setup there, so case
/// 3 gets another body setup (and other rate derivatives) than in the
/// reference session, which started at case 1.
#[test]
fn a_session_that_skips_case_1_gives_bd2_case_3_another_setup() {
    let name = "bd2";
    let (case, mesh) = load_case(name);
    let outputs = reference_case(name).unwrap().stability;
    let deldes = vec![0.0; mesh.n_designs];
    let p: Vec<_> = (0..3)
        .map(|ir| printed_point(&case, &outputs[ir], ir, name))
        .collect();
    assert_ne!(p[0].xyz_ref, p[1].xyz_ref, "case 2 moves the CG");
    assert_eq!(p[0].mach, p[1].mach);
    assert_eq!(p[1].mach, p[2].mach);

    let mut skipped = Session::new();
    skipped.solve(&case.avl, &mesh, &p[1], &deldes).unwrap();
    let got = skipped.solve(&case.avl, &mesh, &p[2], &deldes).unwrap();
    assert_eq!(skipped.body_reference(), Some(p[1].xyz_ref));
    let at_case_2 = solve_with_body_setup(&case.avl, &mesh, &p[2], &deldes, p[1].xyz_ref).unwrap();
    assert_eq!(got, at_case_2);

    let reference = solved(&case, &mesh, &p[2], 2, true).unwrap();
    assert_eq!(
        session_body_reference(&case.run, &case.avl.header, 2),
        Some(p[0].xyz_ref)
    );
    assert_ne!(got, reference);
    // Only the rate derivatives move: the forces stay the same at a state
    // without rotation.
    let rates = |s: &Solution| s.totals.derivs.u[3..6].to_vec();
    assert_ne!(rates(&got), rates(&reference));

    // A reset (the M menu's X, Y, Z) after case 1 gives the skipped
    // session's setup.
    let mut reset = Session::new();
    reset.solve(&case.avl, &mesh, &p[0], &deldes).unwrap();
    reset.reset_body_setup();
    reset.solve(&case.avl, &mesh, &p[1], &deldes).unwrap();
    assert_eq!(reset.solve(&case.avl, &mesh, &p[2], &deldes).unwrap(), got);
}
