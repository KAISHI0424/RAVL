//! T970: OPER's `O` options reach `X` (`tests/data/operz`, see its
//! README): testdes at alpha 3 with a ground plane set in `O` (`Z 1
//! -0.5`), `X` and `FT`, then `CW 0.5` and `X` again: each change builds
//! a new setup ("Building ..." lines) and the forces carry the ground
//! effect. AVL's text apart from round-off numbers.

mod common;

use volar_aero::oper::{OperContext, oper_session};
use volar_aero::operx::OperSolver;
use volar_aero::options::OperOptions;
use volar_io::run::tables::UnitNames;
use volar_testdata::workspace_root;

fn data(name: &str) -> Vec<u8> {
    std::fs::read(workspace_root().join("tests/data/operz").join(name)).unwrap()
}

#[test]
fn testdes_ground_plane_and_core() {
    let keys = String::from_utf8(data("testdes-z.keys")).unwrap();
    let (case, mesh) = common::load_case("testdes");
    let mut tables = common::runini_tables(&case.avl, mesh.n_controls);
    let units = UnitNames::default();
    let mut options = OperOptions::new(&case.avl);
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
            mass: None,
            options: Some(&mut options),
            references: None,
            solver: Some(&mut solver),
        };
        oper_session(&mut cx, lines.by_ref())
    };
    assert_eq!(end, Ok(()));
    assert_eq!(lines.collect::<Vec<_>>(), ["quit"]);
    let noise = common::compare_replay(&data("testdes-z.log"), &text);
    eprintln!("{noise} round-off numbers differ");
    let text = String::from_utf8(text).unwrap();
    assert_eq!(
        text.matches("  Building normalwash AIC matrix...\n")
            .count(),
        2
    );
    assert_eq!(text.matches("  CLtot =   0.26650\n").count(), 3);
    assert_eq!(solver.case.avl.header.izsym, 1);
    assert_eq!(solver.case.avl.header.core.unwrap().width_factor, 0.5);
}
