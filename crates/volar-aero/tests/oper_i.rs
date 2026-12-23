//! T961: OPER's `I` and its message for an unknown command in
//! `oper_session`. T776's recorded plane session (`tests/data/operi`:
//! `X`, CL 0.8, `X`, `I`, `X`) replayed from OPER's entry with an
//! `OperSolver` (AVL's text apart from round-off numbers), and
//! `tests/data/operunknown` (see its README): `zz`, `c 3` and `c1x` each
//! give "* Option not recognized" and OPER's menu, byte for byte. The
//! commands VOLAR does not port still stop the replay.

mod common;

use volar_aero::oper::{LISTINGS, NEEDS_CONTEXT, NOT_PORTED, OperContext, OperStop, oper_session};
use volar_aero::operx::OperSolver;
use volar_io::case::RunFile;
use volar_io::run::tables::UnitNames;
use volar_testdata::workspace_root;

fn read(path: &str) -> Vec<u8> {
    std::fs::read(workspace_root().join(path)).unwrap()
}

#[test]
fn x_i_x_session() {
    let keys = String::from_utf8(read("tests/data/operi/plane-x-i-x.keys")).unwrap();
    let log = read("tests/data/operi/plane-x-i-x.log");
    let (case, mesh) = common::load_case("plane");
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("plane has a .run file");
    };
    let units = UnitNames::default();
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
    // The third X starts again from zero: three steps, as the first.
    let steps = |k: usize| {
        text.split(" iter d(alpha)")
            .nth(k)
            .unwrap()
            .lines()
            .skip(1)
            .take_while(|l| l.starts_with("   "))
            .count()
    };
    assert_eq!((steps(1), steps(2), steps(3)), (3, 3, 3));
}

#[test]
fn unknown_commands() {
    let keys = String::from_utf8(read("tests/data/operunknown/plane-unknown.keys")).unwrap();
    let log = read("tests/data/operunknown/plane-unknown.log");
    let (case, _) = common::load_case("plane");
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("plane has a .run file");
    };
    let units = UnitNames::default();
    let (mut irun, mut irune) = (1, 0);
    let mut lines = keys.lines();
    assert_eq!(lines.next(), Some("oper"));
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
        solver: None,
    };
    let (text, end) = oper_session(&mut cx, lines.by_ref());
    assert_eq!(end, Ok(()));
    assert_eq!(lines.collect::<Vec<_>>(), ["quit"]);
    let mark = b" AVL   c>  ";
    let start = log.windows(mark.len()).position(|w| w == mark).unwrap() + mark.len();
    assert_eq!(
        String::from_utf8_lossy(&log[start..start + text.len()]),
        String::from_utf8_lossy(&text)
    );
    assert!(log[start + text.len()..].starts_with(b"\n AVL   c>  "));
    assert_eq!(
        String::from_utf8(text)
            .unwrap()
            .matches("\n * Option not recognized\n")
            .count(),
        3
    );
    // `I` without a solver has nothing to clear; the commands not ported
    // stop the replay.
    assert_eq!(oper_session(&mut cx, ["i", ""]).1, Ok(()));
    let listings = LISTINGS.map(|(c, _)| c);
    for c in NOT_PORTED.iter().chain(&NEEDS_CONTEXT).chain(&listings) {
        assert_eq!(
            oper_session(&mut cx, [*c]).1,
            Err(OperStop::Unsupported((*c).to_string())),
            "{c}"
        );
    }
}
