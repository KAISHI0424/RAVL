//! T937: OPER's `M` command (`PARMOD` on `IRUN`) in `oper_session`: the
//! recorded `tests/data/operparmod` session (see its README) replayed byte
//! for byte from OPER's entry to the blank line that leaves it, both `M`
//! sessions and OPER's menus around them.

use volar_aero::oper::{OperContext, OperStop, oper_session};
use volar_io::case::{RunFile, load};
use volar_io::run::mass::MassValues;
use volar_io::run::tables::UnitNames;
use volar_testdata::{runs_dir, workspace_root};

#[test]
fn supra_parmod_in_oper() {
    let dir = workspace_root().join("tests/data/operparmod");
    let keys = std::fs::read_to_string(dir.join("supra-oper.keys")).unwrap();
    let log = std::fs::read(dir.join("supra-oper.log")).unwrap();
    let case = load(&runs_dir().join("supra.avl")).unwrap();
    let RunFile::Read { mut tables, report } = case.run.clone() else {
        panic!("supra has a .run file");
    };
    let units = UnitNames::from_mass(case.mass.as_ref().unwrap());
    let mass = MassValues::from_file(case.mass.as_ref());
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
            mass: Some(&mass),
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
    // PARMOD's `-` deleted case 4 of 6: OPER keeps case 3 of 5, and
    // IRUNE (0) becomes 1.
    assert_eq!((irun, irune, tables.nrun), (3, 1, 5));
    let text = String::from_utf8(text).unwrap();
    assert_eq!(text.matches("     Parameters of run case ").count(), 7);
    assert!(text.contains("     Parameters of run case 4/5:"));
    assert_eq!(tables.titles[3].as_deref(), Some("oper case"));
}

#[test]
fn mach_loop_and_input_end() {
    let case = load(&runs_dir().join("plane.avl")).unwrap();
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("plane has a .run file");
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
    // PARMOD refuses a Mach number of 2 given on its line forever.
    let (text, end) = oper_session(&mut cx, ["m", "mn 2"]);
    assert_eq!(end, Err(OperStop::MachLoop));
    assert!(
        String::from_utf8(text)
            .unwrap()
            .ends_with("* Must have 0 < Mach < 0.999\n")
    );
    let (_, end) = oper_session(&mut cx, ["m", "v 3"]);
    assert_eq!(end, Err(OperStop::InputEnded));
    // Asked and answered, the value stays in the run case.
    let (_, end) = oper_session(&mut cx, ["m", "mn", "0.3", "", ""]);
    assert_eq!(end, Ok(()));
    assert_eq!(
        cx.tables.parval[0][volar_io::run::tables::Parameter::Mach as usize],
        0.3
    );
    assert_eq!(
        cx.tables.parval[0][volar_io::run::tables::Parameter::Velocity as usize],
        3.0
    );
}
