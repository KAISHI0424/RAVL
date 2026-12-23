//! T975: OPER's `RE` X on a sample with bodies (`tests/data/operrebody`,
//! see its README): bd with `X`, `ST`; `RE`'s `X 3.0` (AVL's `LSRD`
//! false: the next `X` builds the bodies' setup about the new point, so
//! the rate derivatives follow it), `X`, `ST`; the `M` menu's `X 3.5`
//! (flags kept: the bodies' setup stays at 3.0), `X`, `ST`. AVL's text
//! apart from round-off numbers.

mod common;

use volar_aero::oper::{OperContext, oper_session};
use volar_aero::operx::OperSolver;
use volar_aero::options::OperOptions;
use volar_aero::refmenu::References;
use volar_io::case::RunFile;
use volar_io::run::mass::MassValues;
use volar_io::run::tables::UnitNames;
use volar_testdata::workspace_root;

#[test]
fn bd_reference_point_and_bodies() {
    let dir = workspace_root().join("tests/data/operrebody");
    let keys = std::fs::read_to_string(dir.join("bd-rebody.keys")).unwrap();
    let log = std::fs::read(dir.join("bd-rebody.log")).unwrap();
    let (case, mesh) = common::load_case("bd");
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("bd has a .run file");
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
    for cmq in ["-12.192474", "-12.582315", "-12.099494"] {
        assert_eq!(text.matches(&format!("Cmq = {cmq}")).count(), 1, "{cmq}");
    }
    assert_eq!(solver.session.body_reference(), Some([3.0, 0.0, 0.5]));
}
