//! T978: OPER's `X` with a failed trim (`tests/data/operxfail`, see its
//! README): plane trimmed to a CL it cannot reach, `FT`, alpha 0 from
//! the state the failure left, then trimmed to CL 0.5. AVL prints the
//! steps and the message, shows the prompt only, has no solution for
//! `FT`, and solves the next two. AVL's text apart from round-off numbers.

mod common;

use ravl_aero::oper::{OperContext, oper_session};
use ravl_aero::operx::OperSolver;
use ravl_io::case::RunFile;
use ravl_io::run::mass::MassValues;
use ravl_io::run::tables::UnitNames;
use ravl_testdata::workspace_root;

fn read(path: &str) -> Vec<u8> {
    std::fs::read(workspace_root().join(path)).unwrap()
}

#[test]
fn plane_execute_past_a_failure() {
    let keys = String::from_utf8(read("tests/data/operxfail/plane-xfail.keys")).unwrap();
    let log = read("tests/data/operxfail/plane-xfail.log");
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
    let text = String::from_utf8(text).unwrap();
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
