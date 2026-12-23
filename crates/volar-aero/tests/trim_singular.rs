//! T767: a trim whose Newton system is singular. `tests/data/trimsing/`
//! holds AVL's plane with the aileron's gain set to 0, and a recorded AVL
//! session that drives alpha by a CL of 0.5 and the aileron by the rolling
//! moment. The aileron's column of the Newton system is exactly zero.
//!
//! AVL divides by zero in `LUDCMP`: its first step is NaN for alpha, beta
//! and the rates and -Infinity for the aileron, it takes it (a NaN passes
//! every limit test), and after 20 NaN steps prints "Trim convergence
//! failed", leaving a NaN state in the session.
//!
//! VOLAR stops at the first system instead, with `TrimError::Singular`
//! ("matrix is singular: zero pivot in column 6", the aileron's column)
//! and no step taken, so its session keeps the finite state it had: a
//! clear error rather than AVL's NaN state (`Lu` reports a zero pivot; see
//! `linsolve.rs`). The test pins AVL's log, the keys it came from, and
//! VOLAR's outcome.

use volar_aero::{
    AxisOptions, Session, TRIM_ITERATIONS, TrimError, case_constraints, newton_system, references,
};
use volar_aero::{LuError, Prepared};
use volar_geom::mesh::Mesh;
use volar_io::case::load;
use volar_testdata::workspace_root;

fn read(name: &str) -> String {
    std::fs::read_to_string(workspace_root().join("tests/data/trimsing").join(name))
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn a_singular_system_stops_with_a_clear_error() {
    // The keys AVL ran: alpha by CL 0.5, the aileron by the rolling moment.
    assert_eq!(read("plane-g0.keys"), "oper\na c 0.5\nd1 rm 0\nx\n\nquit\n");
    let log = read("plane-g0.log");
    let lines: Vec<&str> = log.lines().collect();
    let head = lines
        .iter()
        .position(|l| l.starts_with(" iter d(alpha)"))
        .unwrap();
    assert_eq!(
        lines[head + 1],
        "   1        NaN        NaN        NaN        NaN        NaN  -Infinity -0.000E+00 -0.000E+00"
    );
    for (k, l) in lines[head + 2..head + 21].iter().enumerate() {
        assert_eq!(
            *l,
            format!("{:4}{}", k + 2, "        NaN".repeat(8)),
            "step {}",
            k + 2
        );
    }
    assert_eq!(lines[head + 21], " Trim convergence failed");
    assert!(log.contains("IEEE_DIVIDE_BY_ZERO"));

    let dir = workspace_root().join("tests/data/trimsing");
    let path = dir.join("plane-g0.avl");
    let case = load(&path).unwrap();
    let mesh = Mesh::from_avl(&case.avl, &dir, false).unwrap();
    let mut run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    // RUNINI's case (no run file): every variable on its own constraint.
    assert_eq!(run.icon, [1, 2, 3, 4, 5, 11, 12, 13]);
    (run.icon[0], run.conval[5]) = (6, 0.5);
    (run.icon[5], run.conval[7]) = (8, 0.0);

    // The aileron's column of the system is exactly zero.
    let refs = references(&case.avl.header);
    let start = Session::new().start(&run, mesh.n_controls);
    let prepared = Prepared::new(&case.avl, &mesh, run.mach, run.xyz_ref, run.xyz_ref).unwrap();
    let sol = prepared
        .solve(&case.avl, &mesh, &start, &vec![0.0; mesh.n_designs])
        .unwrap();
    let axes = AxisOptions::default();
    let (_, vsys) =
        newton_system(&run.icon, &run.conval, &start, &sol.totals, &refs, axes).unwrap();
    assert!(vsys.iter().all(|row| row[5] == 0.0));
    // ... and only that one.
    for c in (0..vsys.len()).filter(|&c| c != 5) {
        assert!(vsys.iter().any(|row| row[c] != 0.0), "column {}", c + 1);
    }

    let mut session = Session::new();
    let r = session.exec(&case.avl, &mesh, &run, &[], TRIM_ITERATIONS, axes);
    let Err(
        e @ TrimError::Singular {
            steps,
            error,
            point,
        },
    ) = &r
    else {
        panic!("{r:?}");
    };
    assert_eq!(*error, LuError::Singular { column: 5 });
    assert_eq!(e.message(), " matrix is singular: zero pivot in column 6");
    assert!(steps.is_empty());
    assert_eq!(**point, start);

    // The session keeps that finite state: with the aileron back on its own
    // deflection the same session trims (AVL's would stay NaN).
    (run.icon[5], run.conval[10]) = (11, 0.0);
    let t = session
        .exec(&case.avl, &mesh, &run, &[], TRIM_ITERATIONS, axes)
        .unwrap();
    // Converged to AVL's step limit: CL 0.5 to 4.1e-11, in 2 steps.
    assert!((t.solution.totals.loads.cl - 0.5).abs() < 1e-10);
    assert_eq!(t.steps.len(), 2);
}
