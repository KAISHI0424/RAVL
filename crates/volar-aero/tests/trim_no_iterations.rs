//! T771: `exec` with no iterations (AVL's `NITER = 0`, which MODE uses):
//! the state is solved as it is. At the state each of the 89 reference FT
//! outputs prints (with the session's body setup), `exec` with `niter` 0
//! must take no step, keep the state bit for bit and give exactly the
//! solution `solve_with_body_setup` gives there; and it must skip the
//! direct settings that `niter` > 0 makes.

mod common;

use common::{load_case, printed_point};
use volar_aero::{
    AxisOptions, TrimError, case_constraints, exec, session_body_reference, solve_with_body_setup,
};
use volar_testdata::{reference_case, sample_cases};

#[test]
fn no_iterations_solve_the_state_as_it_is() {
    use rayon::prelude::*;
    let counts: Vec<(usize, usize)> = sample_cases()
        .par_iter()
        .map(|name| {
            let (case, mesh) = load_case(name);
            let reference = reference_case(name).unwrap();
            let d = vec![0.0; mesh.n_designs];
            let axes = AxisOptions::default();
            let (mut cases, mut skipped) = (0, 0);
            for (ir, forces) in reference.forces.iter().enumerate() {
                let what = format!("{name} case {}", ir + 1);
                let p = printed_point(&case, forces, ir, &what);
                let mut run =
                    case_constraints(&case.run, &case.avl.header, mesh.n_controls, ir).unwrap();
                let body_ref = session_body_reference(&case.run, &case.avl.header, ir).unwrap();
                let t = exec(
                    &case.avl,
                    &mesh,
                    &run.icon,
                    &run.conval,
                    &p,
                    &d,
                    0,
                    axes,
                    body_ref,
                )
                .unwrap_or_else(|e| panic!("{what}: {e}"));
                assert!(t.steps.is_empty(), "{what}");
                assert_eq!(t.point, p, "{what}");
                let fresh = solve_with_body_setup(&case.avl, &mesh, &p, &d, body_ref).unwrap();
                assert_eq!(t.solution, fresh, "{what}");
                cases += 1;
                // Alpha set directly to another value: no iterations keep
                // the start's alpha; one iteration sets it first.
                if run.icon[0] == 1 {
                    run.conval[0] = p.alpha.to_degrees() + 1.0;
                    let t0 = exec(
                        &case.avl,
                        &mesh,
                        &run.icon,
                        &run.conval,
                        &p,
                        &d,
                        0,
                        axes,
                        body_ref,
                    )
                    .unwrap();
                    assert_eq!(t0.point.alpha.to_bits(), p.alpha.to_bits(), "{what}");
                    let t1 = exec(
                        &case.avl,
                        &mesh,
                        &run.icon,
                        &run.conval,
                        &p,
                        &d,
                        1,
                        axes,
                        body_ref,
                    );
                    let alpha1 = match &t1 {
                        Ok(t) => t.point.alpha,
                        Err(e @ TrimError::NotConverged { .. }) => e.point().unwrap().alpha,
                        Err(e) => panic!("{what}: {e}"),
                    };
                    assert!(
                        (alpha1 - p.alpha - 1f64.to_radians()).abs() < 1e-12,
                        "{what}: {alpha1}"
                    );
                    skipped += 1;
                }
            }
            (cases, skipped)
        })
        .collect();
    let cases: usize = counts.iter().map(|c| c.0).sum();
    let skipped: usize = counts.iter().map(|c| c.1).sum();
    // 44 of the cases give alpha directly.
    assert_eq!((counts.len(), cases, skipped), (55, 89, 44));
}
