//! T964: OPER's `XX` in `oper_session` (`tests/data/operxx`, see its
//! README): plane with three named run cases, the third sharing a
//! constraint, executed from case 1. AVL's text apart from round-off
//! numbers: the shared-constraint message for case 3, and both FTs show
//! case 1's title (`RTITLE(IRUN)`).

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

#[test]
fn plane_execute_all() {
    let keys = String::from_utf8(read("tests/data/operxx/plane-xx.keys")).unwrap();
    let log = read("tests/data/operxx/plane-xx.log");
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
    assert_eq!(text.matches(" iter d(alpha)").count(), 2);
    assert_eq!(text.matches(" Run case: one ").count(), 2);
    assert_eq!(text.matches(" ** Run case           3  ...\n").count(), 1);
    assert_eq!((irun, tables.nrun), (1, 3));
    let titles: Vec<_> = tables.titles[..3]
        .iter()
        .map(|t| t.clone().unwrap())
        .collect();
    assert_eq!(titles, ["one", "two", "three"]);
}
