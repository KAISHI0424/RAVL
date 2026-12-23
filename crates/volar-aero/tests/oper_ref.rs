//! T939: OPER's `RE` menu in `oper_session` (`tests/data/operref`, see
//! its README): every item with its value on the line and asked, a bad
//! answer asked again over a blank line, a null answer, an unknown item,
//! replayed byte for byte from OPER's entry, and the run cases afterwards
//! equal to AVL's `L` listing.

use volar_aero::oper::{OperContext, oper_session};
use volar_aero::refmenu::References;
use volar_io::case::{RunFile, load};
use volar_io::run::mass::MassValues;
use volar_io::run::tables::UnitNames;
use volar_io::run::write::write_run;
use volar_testdata::{runs_dir, workspace_root};

#[test]
fn bd_reference_menu() {
    let dir = workspace_root().join("tests/data/operref");
    let keys = std::fs::read_to_string(dir.join("bd-re.keys")).unwrap();
    let log = std::fs::read(dir.join("bd-re.log")).unwrap();
    let case = load(&runs_dir().join("bd.avl")).unwrap();
    let RunFile::Read { mut tables, report } = case.run.clone() else {
        panic!("bd has a .run file");
    };
    let units = case
        .mass
        .as_ref()
        .map_or_else(UnitNames::default, UnitNames::from_mass);
    let mass = MassValues::from_file(case.mass.as_ref());
    let mut lines = keys.lines();
    assert_eq!(lines.next(), Some("oper"));
    let (mut irun, mut irune) = (1, 0);
    let mut refs = References::new(&case.avl);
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
            references: Some(&mut refs),
            solver: None,
        };
        oper_session(&mut cx, lines.by_ref())
    };
    assert_eq!(end, Ok(()));
    assert_eq!(lines.collect::<Vec<_>>(), ["quit"]);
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
    assert_eq!((refs.sref, refs.cref, refs.bref), (120.0, 3.5, 11.0));
    assert!(refs.solution_stale && refs.body_setup_stale);
    let p = &tables.parval[0];
    use volar_io::run::tables::Parameter;
    assert_eq!(p[Parameter::XCg as usize], 3.2);
    assert_eq!(p[Parameter::YCg as usize], 0.05);
    assert_eq!(p[Parameter::ZCg as usize], -0.1);
    assert_eq!(p[Parameter::Cd0 as usize], 0.012);
    // The text holds the session's own `L` listing; it equals RUNSAV of
    // the tables as they ended.
    let controls = case.avl.control_name_bytes();
    let listing = write_run(&tables, &controls, &units, report.latin1);
    assert!(
        text.windows(listing.len()).any(|w| w == listing.as_slice()),
        "the final run cases differ from AVL's L listing"
    );
    let text = String::from_utf8(text).unwrap();
    for msg in [
        " Enter new reference span Bref:  Enter new reference span Bref: \n",
        " Item not recognized\n",
        " CD ref: 0.12000E-01\n",
    ] {
        assert!(text.contains(msg), "{msg}");
    }
}

#[test]
fn y_slip_and_null_answers() {
    let case = load(&runs_dir().join("bd.avl")).unwrap();
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("bd has a .run file");
    };
    let mut refs = References::new(&case.avl);
    let mut out = String::new();
    use volar_aero::refmenu::reference_menu;
    use volar_io::run::tables::Parameter;
    // `y 0.1` stores the local YREF (0 at the start) and sets the local
    // ZREF; Z is unchanged.
    let z0 = tables.parval[0][Parameter::ZCg as usize];
    let mut input = ["y 0.1", "x", ",", ""].into_iter();
    reference_menu(&mut refs, &mut tables, 1, &mut input, &mut out).unwrap();
    assert_eq!(tables.parval[0][Parameter::YCg as usize], 0.0);
    assert_eq!(tables.parval[0][Parameter::ZCg as usize], z0);
    assert_eq!(refs.locals, [0.0, 0.0, 0.1]);
    // A null answer to X stores the local XREF (0).
    assert_eq!(tables.parval[0][Parameter::XCg as usize], 0.0);
    // The input ending at a question.
    let mut input = ["s"].into_iter();
    assert!(reference_menu(&mut refs, &mut tables, 1, &mut input, &mut out).is_err());
}
