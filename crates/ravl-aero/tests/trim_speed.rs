//! T751: EXEC builds the influence matrices, unit solutions, velocity
//! matrices and body setup once per trim ([`ravl_aero::Prepared`]), as AVL
//! keeps them across its Newton iterations. One setup serves any number
//! of states with results bit for bit equal to a fresh solve, and a Newton
//! iteration then costs a small part of a full solve.

mod common;

use common::load_case;
use ravl_aero::{OperatingPoint, Prepared, case_constraints, solve_with_body_setup};
use ravl_geom::Vec3;

fn state(run: &ravl_aero::RunConstraints, n: usize, k: f64) -> OperatingPoint {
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

/// A Newton iteration (a solve from the setup) costs under a fifth of a
/// full solve on bd (484 vortices, bodies): in release about an eighth.
/// The fastest of three runs is compared.
#[test]
fn an_iteration_costs_a_small_part_of_a_full_solve() {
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
        iteration * 5 < full,
        "iteration {iteration:?}, full solve {full:?}"
    );
}
