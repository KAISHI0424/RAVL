//! T978: OPER's `X` with a failed trim (`tests/data/operxfail`, see its
//! README): plane trimmed to a CL it cannot reach, `FT`, alpha 0 from
//! the state the failure left, then trimmed to CL 0.5. AVL prints the
//! steps and the message, shows the prompt only, has no solution for
//! `FT`, and solves the next two. AVL's text apart from round-off numbers.
//!
//! T1017: the same past "Trim convergence failed" (`plane-nonconv`):
//! controls fixed, alpha trimmed to a Cm beyond the plane's lowest Cm, so
//! Newton wanders below 90 degrees for all 20 iterations.

mod common;

use volar_aero::oper::{OperContext, oper_session};
use volar_aero::operx::OperSolver;
use volar_io::case::RunFile;
use volar_io::run::mass::MassValues;
use volar_io::run::tables::UnitNames;
use volar_testdata::workspace_root;

fn read(path: &str) -> Vec<u8> {
    std::fs::read(workspace_root().join(path)).unwrap()
}

/// Replays `tests/data/operxfail/<name>.keys` on plane and returns the
/// text (checked against AVL's log) and the solver.
fn replay(name: &str) -> (String, OperSolver) {
    let keys = String::from_utf8(read(&format!("tests/data/operxfail/{name}.keys"))).unwrap();
    let log = read(&format!("tests/data/operxfail/{name}.log"));
    let (case, mesh) = common::load_case("plane");
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("plane has a .run file");
    };
    let units = case
        .mass
        .as_ref()
        .map_or_else(UnitNames::default, UnitNames::from_mass);
    let mass = MassValues::from_file(case.mass.as_ref());
    let (mut irun, mut irune) = (1, 0);
    let mut solver = OperSolver::new(case.clone(), mesh);
    let mut lines = keys.lines();
    assert_eq!(lines.next(), Some("oper"));
    let (text, end) = {
        let mut cx = OperContext {
            file: &case.avl,
            tables: &mut tables,
            irun: &mut irun,
            irune: &mut irune,
            units: &units,
            latin1: false,
            files: None,
            mass: Some(&mass),
            options: None,
            references: None,
            solver: Some(&mut solver),
        };
        oper_session(&mut cx, lines.by_ref())
    };
    assert_eq!(end, Ok(()));
    assert_eq!(lines.collect::<Vec<_>>(), ["quit"]);
    let noise = common::compare_replay(&log, &text);
    eprintln!("{noise} round-off numbers differ");
    (String::from_utf8(text).unwrap(), solver)
}

#[test]
fn plane_execute_past_a_failure() {
    let (text, solver) = replay("plane-xfail");
    assert_eq!(text.matches(" iter d(alpha)").count(), 3);
    assert_eq!(
        text.matches(" Cannot trim.  Alpha too large.  a =").count(),
        1
    );
    assert_eq!(text.matches("* Execute flow calculation first!").count(), 1);
    // The menu after OPER's entry, each constraint command, FT and the
    // two X that converged: 7; none after the failed X (label 810).
    assert_eq!(text.matches(" Operation of run case").count(), 7);
    assert_eq!(
        text.matches("Vortex Lattice Output -- Total Forces")
            .count(),
        2
    );
    assert!(solver.last.is_some());
}

#[test]
fn plane_execute_past_trim_convergence_failed() {
    let (text, solver) = replay("plane-nonconv");
    assert_eq!(text.matches(" iter d(alpha)").count(), 1);
    // 20 step rows: the header row is followed by rows numbered 1..=20.
    let steps: Vec<&str> = text
        .lines()
        .skip_while(|l| !l.starts_with(" iter d(alpha)"))
        .skip(1)
        .take_while(|l| !l.contains("Trim convergence failed"))
        .collect();
    assert_eq!(steps.len(), 20, "{steps:?}");
    for (i, row) in steps.iter().enumerate() {
        assert_eq!(row.get(..4), Some(format!(" {:3}", i + 1).as_str()));
    }
    assert_eq!(text.matches(" Trim convergence failed").count(), 1);
    assert!(!text.contains("Cannot trim"));
    // The prompt only after the failure (no menu), then FT has nothing.
    assert!(text.contains(
        " Trim convergence failed\n\n .OPER (case 1/1)   c>   * Execute flow calculation first!"
    ));
    assert_eq!(text.matches("* Execute flow calculation first!").count(), 1);
    assert_eq!(
        text.matches("Vortex Lattice Output -- Total Forces")
            .count(),
        0
    );
    // OPER's entry, four constraint commands and FT: 6 menus.
    assert_eq!(text.matches(" Operation of run case").count(), 6);
    assert!(solver.last.is_none());
}
