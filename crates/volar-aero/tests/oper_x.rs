//! T960: OPER's `X` in `oper_session` (`tests/data/operx`, see its
//! README): plane's run case 1 (trimmed by its elevator) executed, the
//! `O` menu's print flags changed (totals and surfaces), a copied case
//! set to alpha 4 and executed in the same session. The text from OPER's
//! entry equals AVL's byte for byte apart from AVL's round-off: printed
//! numbers below 1e-9 on both sides (trim steps of zero and the signs of
//! zero totals) may differ, as in T776's check.

mod common;

use volar_aero::oper::{OperContext, OperStop, oper_session};
use volar_aero::operx::{OperSolver, SETUP_MESSAGES};
use volar_aero::options::OperOptions;
use volar_io::case::RunFile;
use volar_io::run::mass::MassValues;
use volar_io::run::tables::UnitNames;
use volar_testdata::workspace_root;

#[test]
fn plane_executes_two_cases() {
    let dir = workspace_root().join("tests/data/operx");
    let keys = std::fs::read_to_string(dir.join("plane-x.keys")).unwrap();
    let log = std::fs::read(dir.join("plane-x.log")).unwrap();
    let (case, mesh) = common::load_case("plane");
    let RunFile::Read { mut tables, report } = case.run.clone() else {
        panic!("plane has a .run file");
    };
    let units = case
        .mass
        .as_ref()
        .map_or_else(UnitNames::default, UnitNames::from_mass);
    let mass = MassValues::from_file(case.mass.as_ref());
    let mut lines = keys.lines();
    assert_eq!(lines.next(), Some("oper"));
    let (mut irun, mut irune) = (1, 0);
    let mut options = OperOptions::new(&case.avl);
    let mut solver = OperSolver::new(case.clone(), mesh);
    let (text, end) = {
        let mut cx = OperContext {
            file: &case.avl,
            tables: &mut tables,
            irun: &mut irun,
            irune: &mut irune,
            units: &units,
            latin1: report.latin1,
            files: None,
            mass: Some(&mass),
            options: Some(&mut options),
            references: None,
            solver: Some(&mut solver),
        };
        oper_session(&mut cx, lines.by_ref())
    };
    assert_eq!(end, Ok(()));
    assert_eq!(lines.collect::<Vec<_>>(), ["quit"]);
    let ours = String::from_utf8(text.clone()).unwrap();
    let noise = common::compare_replay(&log, &text);
    eprintln!("{noise} round-off numbers differ");
    assert_eq!(ours.matches(SETUP_MESSAGES).count(), 1, "one setup");
    assert_eq!(ours.matches(" iter d(alpha)").count(), 2);
    assert_eq!(ours.matches("Surface Forces (referred to Sref").count(), 1);
    // Label 191: the trimmed case's CL and alpha in the run cases.
    use volar_io::run::tables::Parameter;
    assert!((tables.parval[0][Parameter::Cl as usize] - 0.39051).abs() < 5e-6);
    assert!((tables.parval[1][Parameter::Alpha as usize] - 4.0).abs() < 1e-12);
    assert_eq!((irun, irune, tables.nrun), (2, 0, 2));
}

#[test]
fn failures_and_no_solver() {
    let (case, mesh) = common::load_case("plane");
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("plane has a .run file");
    };
    let units = UnitNames::default();
    let (mut irun, mut irune) = (1, 0);
    let mut solver = OperSolver::new(case.clone(), mesh);
    let mut cx = OperContext {
        file: &case.avl,
        tables: &mut tables,
        irun: &mut irun,
        irune: &mut irune,
        units: &units,
        latin1: false,
        files: None,
        mass: None,
        options: None,
        references: None,
        solver: Some(&mut solver),
    };
    // A CL the wing cannot reach: "Cannot trim", then the prompt again
    // (T978, Kaishi's OK 2026-12-11); FT has no solution to list.
    let (text, end) = oper_session(&mut cx, ["a c 100", "x", "ft", ""]);
    assert_eq!(end, Ok(()));
    let text = String::from_utf8(text).unwrap();
    assert!(
        text.contains(" Cannot trim.  Alpha too large.  a ="),
        "{text}"
    );
    assert!(
        text.contains(" * Execute flow calculation first!"),
        "{text}"
    );
    // Without options X prints the totals only (alpha back to 0 first:
    // AVL starts the trim from the state the failure left).
    let (text, end) = oper_session(&mut cx, ["a a 0", "x", "a c 0.5", "x", ""]);
    assert_eq!(end, Ok(()));
    let text = String::from_utf8(text).unwrap();
    assert!(text.contains(" Vortex Lattice Output -- Total Forces"));
    assert!(!text.contains("Surface Forces"));
    cx.solver = None;
    let (_, end) = oper_session(&mut cx, ["x"]);
    assert_eq!(end, Err(OperStop::Unsupported("X   ".into())));
}
