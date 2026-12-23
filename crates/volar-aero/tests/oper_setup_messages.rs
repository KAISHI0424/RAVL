//! T974: OPER's `X` prints only the setup messages AVL prints
//! (`tests/data/opersetup`, see its README): plane with `X`, then `RE`'s
//! `X 0.1` (the bodies' setup point: the two source+doublet lines), the
//! `M` menu's `X 0.3` (the moment reference point: nothing), `O`'s
//! `CS 0.5` (all five lines). AVL's text apart from round-off numbers.

mod common;

use volar_aero::oper::{OperContext, oper_session};
use volar_aero::operx::{OperSolver, SETUP_MESSAGES, setup_messages};
use volar_aero::options::OperOptions;
use volar_aero::refmenu::References;
use volar_io::case::RunFile;
use volar_io::run::mass::MassValues;
use volar_io::run::tables::UnitNames;
use volar_testdata::workspace_root;

#[test]
fn plane_setup_messages() {
    let dir = workspace_root().join("tests/data/opersetup");
    let keys = std::fs::read_to_string(dir.join("plane-setup.keys")).unwrap();
    let log = std::fs::read(dir.join("plane-setup.log")).unwrap();
    let (case, mesh) = common::load_case("plane");
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("plane has a .run file");
    };
    let units = case
        .mass
        .as_ref()
        .map_or_else(UnitNames::default, UnitNames::from_mass);
    let mass = MassValues::from_file(case.mass.as_ref());
    let mut options = OperOptions::new(&case.avl);
    let mut refs = References::new(&case.avl);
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
            options: Some(&mut options),
            references: Some(&mut refs),
            solver: Some(&mut solver),
        };
        oper_session(&mut cx, lines.by_ref())
    };
    assert_eq!(end, Ok(()));
    assert_eq!(lines.collect::<Vec<_>>(), ["quit"]);
    let noise = common::compare_replay(&log, &text);
    eprintln!("{noise} round-off numbers differ");
    let text = String::from_utf8(text).unwrap();
    assert_eq!(text.matches(SETUP_MESSAGES).count(), 2);
    assert_eq!(
        text.matches("  Building source+doublet strength AIC matrix...\n")
            .count(),
        3
    );
    assert!(!refs.body_setup_stale);
}

#[test]
fn message_parts() {
    assert_eq!(setup_messages([true; 3]), SETUP_MESSAGES);
    assert_eq!(setup_messages([false; 3]), "");
    assert_eq!(
        setup_messages([false, true, false]),
        "  Building source+doublet strength AIC matrix...\n  Building source+doublet velocity AIC matrix...\n"
    );
    assert_eq!(
        setup_messages([true, false, true]),
        "  Building normalwash AIC matrix...\n  Factoring normalwash AIC matrix...\n  Building bound-vortex velocity matrix...\n"
    );
}
