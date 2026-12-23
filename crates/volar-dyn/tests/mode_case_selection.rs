//! T898: MODE's run-case selection replayed on recorded AVL 3.52 sessions
//! (`tests/data/modecase`, see its README): every command line's text
//! (the menu with its `>` marks, "* Selected new run case is not
//! defined", "* Option not recognized") equals AVL's byte for byte from
//! MODE's entry to the blank line that leaves it.

use volar_dyn::modemenu::{
    CASE_NOT_DEFINED, CaseSelection, LastInteger, MODE_PROMPT, OPTION_NOT_RECOGNIZED,
    arguments_first_integer, mode_entry_line, mode_menu, select_run_case,
};
use volar_dyn::modetime::{TimeMenu, time_menu};
use volar_io::case::{RunFile, load};
use volar_io::userio::askc_split;
use volar_testdata::{runs_dir, workspace_root};

/// Replays a session; returns `IRUNE` after each command line.
fn replay(scenario: &str) -> Vec<usize> {
    let dir = workspace_root().join("tests/data/modecase");
    let keys = std::fs::read_to_string(dir.join(format!("{scenario}.keys"))).unwrap();
    let log = std::fs::read_to_string(dir.join(format!("{scenario}.log"))).unwrap();
    let case = load(&runs_dir().join("supra.avl")).unwrap();
    let RunFile::Read { tables, .. } = case.run else {
        panic!("supra has a .run file");
    };
    let units = volar_io::run::tables::UnitNames::from_mass(case.mass.as_ref().unwrap());
    let parval = &tables.parval[..tables.nrun];
    let lines: Vec<&str> = keys.lines().collect();
    assert_eq!(lines[0], "mode");
    let mut text = mode_entry_line(&units);
    let (mut irune, mut last, mut timing) = (0, LastInteger::default(), TimeMenu::default());
    let mut trace = Vec::new();
    let mut menu = true;
    let mut k = 1;
    loop {
        if menu {
            text.push_str(&mode_menu(parval, &units, irune, false));
        }
        text.push_str(MODE_PROMPT);
        menu = true;
        let (com, arg) = askc_split(lines[k]);
        k += 1;
        if com == "    " {
            break;
        }
        match select_run_case(&com, tables.nrun, &mut last) {
            CaseSelection::Selected(ir) => irune = ir,
            CaseSelection::Undefined => text.push_str(CASE_NOT_DEFINED),
            CaseSelection::NotANumber => {
                arguments_first_integer(&arg, &mut last);
                if com == "T   " {
                    // The scenarios leave the T menu at once; it returns
                    // to the prompt without the menu.
                    assert_eq!(lines[k], "");
                    let (t, end) = time_menu(&mut timing, [lines[k]]);
                    assert_eq!(end, Ok(()));
                    text.push_str(&t);
                    k += 1;
                    menu = false;
                } else {
                    text.push_str(OPTION_NOT_RECOGNIZED);
                }
            }
        }
        trace.push(irune);
    }
    let start = log.find(" AVL   c>  ").unwrap() + " AVL   c>  ".len();
    let got = &log[start..(start + text.len()).min(log.len())];
    if got != text {
        let k = got
            .bytes()
            .zip(text.bytes())
            .position(|(a, b)| a != b)
            .unwrap_or(got.len().min(text.len()));
        panic!(
            "{scenario}: differs at byte {k}:\nAVL:  {:?}\nVOLAR: {:?}",
            &got[k.saturating_sub(300)..(k + 80).min(got.len())],
            &text[k.saturating_sub(300)..(k + 80).min(text.len())]
        );
    }
    assert!(
        log[start + text.len()..].starts_with("\n AVL   c>  "),
        "{scenario}"
    );
    trace
}

#[test]
fn selections_on_supra() {
    // , 2 0 -1 6 5 1.5 2,3 F1 "q 4" , +3 " 3" t "1 2"
    assert_eq!(
        replay("supra-select"),
        [0, 2, 0, 0, 0, 5, 5, 2, 2, 2, 4, 3, 3, 3, 1]
    );
}

#[test]
fn stale_integer_on_supra() {
    // "q 3 x" , "q 2.5" , "q 4,,5" , q ,
    assert_eq!(replay("supra-stale"), [0, 3, 3, 0, 0, 4, 4, 0]);
}

#[test]
fn selection_rules() {
    let sel = |com: &str, last: &mut LastInteger| select_run_case(com, 5, last);
    let mut last = LastInteger::default();
    assert_eq!(sel(",   ", &mut last), CaseSelection::Undefined);
    for (com, want) in [
        ("0   ", CaseSelection::Selected(0)),
        ("5   ", CaseSelection::Selected(5)),
        ("+5  ", CaseSelection::Selected(5)),
        ("6   ", CaseSelection::Undefined),
        ("-1  ", CaseSelection::Undefined),
        ("-0  ", CaseSelection::Selected(0)),
        ("1.5 ", CaseSelection::NotANumber),
        ("1E0 ", CaseSelection::NotANumber),
        ("F1  ", CaseSelection::NotANumber),
        ("T   ", CaseSelection::NotANumber),
        ("M   ", CaseSelection::NotANumber),
        ("    ", CaseSelection::NotANumber),
        ("2,3 ", CaseSelection::Selected(2)),
        ("4 X ", CaseSelection::Selected(4)),
    ] {
        assert_eq!(sel(com, &mut last), want, "{com:?}");
    }
    // The last number read stays for an empty field.
    assert_eq!(sel("3   ", &mut last), CaseSelection::Selected(3));
    assert_eq!(sel(",   ", &mut last), CaseSelection::Selected(3));
    assert_eq!(sel("9   ", &mut last), CaseSelection::Undefined);
    assert_eq!(sel(",   ", &mut last), CaseSelection::Undefined);
    for (arg, want) in [
        ("", 0),
        ("2", 2),
        ("2.5", 0),
        ("x 2", 0),
        ("3 x", 3),
        (",4", 0),
        ("7,,8", 7),
    ] {
        arguments_first_integer(arg, &mut last);
        assert_eq!(last, LastInteger(Some(want)), "{arg:?}");
    }
}
