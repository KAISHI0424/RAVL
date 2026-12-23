//! T932: OPER's variable commands (`CONSET`) replayed with `oper_session`
//! on a recorded supra session (`tests/data/operconset`, see its README):
//! constraint and value on the line, the constraint menu, the value asked
//! (a word asks again, a blank line keeps it), `d 4` with a blank, an
//! unknown constraint at the menu, two controls on one constraint (`**`),
//! byte for byte from OPER's entry to the blank line that leaves it.

use volar_aero::oper::{OperContext, OperStop, oper_session};
use volar_io::case::{RunFile, load};
use volar_io::run::tables::UnitNames;
use volar_testdata::{runs_dir, workspace_root};

#[test]
fn supra_constraint_commands() {
    let dir = workspace_root().join("tests/data/operconset");
    let keys = std::fs::read_to_string(dir.join("supra-conset.keys")).unwrap();
    let log = std::fs::read(dir.join("supra-conset.log")).unwrap();
    let case = load(&runs_dir().join("supra.avl")).unwrap();
    let RunFile::Read { mut tables, report } = case.run.clone() else {
        panic!("supra has a .run file");
    };
    let units = UnitNames::from_mass(case.mass.as_ref().unwrap());
    let mut lines = keys.lines();
    assert_eq!(lines.next(), Some("oper"));
    let (mut irun, mut irune) = (1, 0);
    let (text, end) = {
        let mut cx = OperContext {
            file: &case.avl,
            tables: &mut tables,
            irun: &mut irun,
            irune: &mut irune,
            units: &units,
            latin1: report.latin1,
            files: None,
            mass: None,
            options: None,
            references: None,
            solver: None,
        };
        oper_session(&mut cx, lines.by_ref())
    };
    assert_eq!(end, Ok(()));
    assert_eq!(lines.collect::<Vec<_>>(), ["", "quit"]);
    let mark = b" AVL   c>  ";
    let start = log.windows(mark.len()).position(|w| w == mark).unwrap() + mark.len();
    let got = &log[start..(start + text.len()).min(log.len())];
    if got != text.as_slice() {
        let k = got
            .iter()
            .zip(&text)
            .position(|(a, b)| a != b)
            .unwrap_or(got.len().min(text.len()));
        panic!(
            "differs at byte {k}:\nAVL:  {:?}\nVOLAR: {:?}",
            String::from_utf8_lossy(&got[k.saturating_sub(300)..(k + 80).min(got.len())]),
            String::from_utf8_lossy(&text[k.saturating_sub(300)..(k + 80).min(text.len())])
        );
    }
    assert!(log[start + text.len()..].starts_with(b"\n AVL   c>  "));
    // Case 1's constraints: alpha on alpha = 3, beta = -1, D1 and D3 on
    // Cm, D2 on itself = 5, roll rate on Cl roll = 0.01, yaw rate = 7,
    // D4 on Cl roll, pitch rate on Cm = 0.2.
    let icon = &tables.icon[0];
    assert_eq!(&icon[..9], [1, 2, 8, 9, 5, 9, 12, 9, 8]);
    let cv = &tables.conval[0];
    assert_eq!(
        (cv[0], cv[1], cv[4], cv[7], cv[8], cv[11]),
        (3.0, -1.0, 7.0, 0.01, 0.2, 5.0)
    );
}

#[test]
fn keys_and_refusals() {
    let case = load(&runs_dir().join("plane.avl")).unwrap();
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!()
    };
    let units = UnitNames::default();
    let (mut irun, mut irune) = (1, 0);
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
    // A key must match the whole command: "al" is not "A lpha"'s "A", and
    // OPER does not know it (T961).
    let (text, end) = oper_session(&mut cx, ["al c 1", ""]);
    assert_eq!(end, Ok(()));
    assert!(
        String::from_utf8(text)
            .unwrap()
            .contains("c>  \n * Option not recognized\n")
    );
    // The value asked: the input ends.
    assert_eq!(oper_session(&mut cx, ["a c"]).1, Err(OperStop::InputEnded));
    assert_eq!(cx.tables.icon[0][0], 6);
    // "2 x" is not READR's number: asked again, then 4.
    let (text, end) = oper_session(&mut cx, ["a c", "2 x", "4", ""]);
    assert_eq!(end, Ok(()));
    assert_eq!(cx.tables.conval[0][5], 4.0);
    let text = String::from_utf8(text).unwrap();
    assert_eq!(text.matches(" Enter specified CL          :").count(), 2);
    // A null value asks (AVL would read a stale number).
    let (_, end) = oper_session(&mut cx, ["a c ,", "", ""]);
    assert_eq!(end, Ok(()));
    assert_eq!(cx.tables.conval[0][5], 4.0);
}
