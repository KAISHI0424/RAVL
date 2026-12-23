//! T928: OPER's run-case commands at its own prompt (`tests/data/opercase`,
//! see its README): numbers in and out of range, `1.5`, `2,3`, `2*4`, `N`
//! asked and with an argument, `L`, `+`, `-` down to one case and past it,
//! replayed with `oper_session` byte for byte from OPER's entry to the
//! blank line that leaves it.

use volar_aero::oper::{OperContext, OperStop, oper_session};
use volar_io::case::{RunFile, load};
use volar_io::run::tables::UnitNames;
use volar_testdata::{runs_dir, workspace_root};

#[test]
fn supra_case_commands() {
    let dir = workspace_root().join("tests/data/opercase");
    let keys = std::fs::read_to_string(dir.join("supra-cases.keys")).unwrap();
    let log = std::fs::read(dir.join("supra-cases.log")).unwrap();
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
    assert_eq!((irun, irune, tables.nrun), (1, 1, 1));
    let text = String::from_utf8(text).unwrap();
    for msg in [
        "* Run case index was limited to available range",
        "* Invalid command: 1.5 \n",
        "Initializing new run case from current one",
        "* Cannot delete one remaining run case",
        " Enter run case name:  ",
    ] {
        assert!(text.contains(msg), "{msg}");
    }
}

#[test]
fn other_commands_stop_the_replay() {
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
    for (input, want) in [
        (&["x"][..], Err(OperStop::Unsupported("X   ".into()))),
        (&["s"][..], Err(OperStop::Unsupported("S   ".into()))),
        // A variable command with no constraint key shows the menu (T932).
        (&["a 5"][..], Err(OperStop::InputEnded)),
        (&["?"][..], Err(OperStop::InputEnded)),
        (&["n"][..], Err(OperStop::InputEnded)),
        (&["n", "  lead"][..], Err(OperStop::InputEnded)),
        (&[""][..], Ok(())),
    ] {
        assert_eq!(
            oper_session(&mut cx, input.iter().copied()).1,
            want,
            "{input:?}"
        );
    }
    // The answer to N keeps its leading blanks; a long argument is cut to 40.
    assert_eq!(cx.tables.titles[0].as_deref(), Some("  lead"));
    let long = format!("n {}", "y".repeat(60));
    assert_eq!(oper_session(&mut cx, [long.as_str(), ""]).1, Ok(()));
    assert_eq!(
        cx.tables.titles[0].as_deref(),
        Some("y".repeat(40).as_str())
    );
}
