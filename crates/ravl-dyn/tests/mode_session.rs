//! T921: one whole MODE session replayed with `mode_session`
//! (`tests/data/modesession`, see its README): run-case numbers, `M`
//! (with `-`), `T`, `D`, `G`, `Z`, `?`, unknown commands and the empty
//! field, byte for byte from MODE's entry to the blank line that leaves
//! it, and the state after it equals what AVL printed last.

use ravl_dyn::modemenu::{LastInteger, ModeContext, ModeSession, ModeStop, mode_session};
use ravl_io::case::{RunFile, load};
use ravl_io::run::read::RunTables;
use ravl_io::run::tables::UnitNames;
use ravl_testdata::{runs_dir, workspace_root};

fn supra() -> (RunTables, UnitNames) {
    let case = load(&runs_dir().join("supra.avl")).unwrap();
    let RunFile::Read { tables, .. } = case.run else {
        panic!("supra has a .run file");
    };
    (tables, UnitNames::from_mass(case.mass.as_ref().unwrap()))
}

fn read_in_runs(name: &str) -> std::io::Result<String> {
    std::fs::read_to_string(runs_dir().join(name))
}

#[test]
fn supra_session() {
    let dir = workspace_root().join("tests/data/modesession");
    let keys = std::fs::read_to_string(dir.join("supra-session.keys")).unwrap();
    let log = std::fs::read_to_string(dir.join("supra-session.log")).unwrap();
    let (mut tables, units) = supra();
    let mut irun = 1;
    let mut s = ModeSession::default();
    let mut lines = keys.lines();
    assert_eq!(lines.next(), Some("mode"));
    let (text, end) = {
        let mut cx = ModeContext {
            tables: &mut tables,
            irun: &mut irun,
            units: &units,
            fildef: "supra",
            solver: None,
        };
        mode_session(&mut s, &mut cx, lines.by_ref(), read_in_runs)
    };
    assert_eq!(end, Ok(()));
    // The rest is AVL's own menu: a blank line and `quit`.
    assert_eq!(lines.collect::<Vec<_>>(), ["", "quit"]);
    let start = log.find(" AVL   c>  ").unwrap() + " AVL   c>  ".len();
    let got = &log[start..(start + text.len()).min(log.len())];
    if got != text {
        let k = got
            .bytes()
            .zip(text.bytes())
            .position(|(a, b)| a != b)
            .unwrap_or(got.len().min(text.len()));
        panic!(
            "differs at byte {k}:\nAVL:  {:?}\nRAVL: {:?}",
            &got[k.saturating_sub(300)..(k + 80).min(got.len())],
            &text[k.saturating_sub(300)..(k + 80).min(text.len())]
        );
    }
    assert!(log[start + text.len()..].starts_with("\n AVL   c>  "));
    // AVL's last menu: `M`'s `-` moved IRUNE from 0 (all) to 1, movie
    // toggle F, four run cases left.
    assert_eq!(s.irune, 1);
    assert!(!s.lsvmov);
    assert_eq!(tables.nrun, 4);
    assert_eq!(s.time.settings.dt_integration, 0.1);
    assert!(!s.overlay.on);
    assert_eq!(s.overlay.file, "supra.eig");
    assert_eq!(s.last, LastInteger(Some(0)));
    assert_eq!(irun, 1);
    // `v 9` changed run case 2, which is case 1 after `-` deleted case 1.
    assert_eq!(tables.parval[0][ravl_dyn::sysmat::ip::VEE], 9.0);
    assert!(text.contains("Option not recognized"));
    assert_eq!(text.matches("No plot to zoom").count(), 1);
}

#[test]
fn stops_and_unsupported_commands() {
    let (mut tables, units) = supra();
    let mut irun = 1;
    let mut run = |input: &[&str]| {
        let mut s = ModeSession::default();
        let mut cx = ModeContext {
            tables: &mut tables,
            irun: &mut irun,
            units: &units,
            fildef: "supra",
            solver: None,
        };
        mode_session(&mut s, &mut cx, input.iter().copied(), read_in_runs).1
    };
    assert_eq!(run(&[]), Err(ModeStop::InputEnded));
    assert_eq!(run(&["g"]), Err(ModeStop::InputEnded));
    assert_eq!(run(&["t"]), Err(ModeStop::InputEnded));
    assert_eq!(run(&["d"]), Err(ModeStop::InputEnded));
    for c in [
        "n", "c", "s", "sc", "w x.eig", "p", "b", "r", "x", "a", "h", "u",
    ] {
        let want = format!("{:<4}", c.split(' ').next().unwrap().to_uppercase());
        assert_eq!(run(&[c, ""]), Err(ModeStop::Unsupported(want)), "{c}");
    }
    assert_eq!(run(&["?", "z", "k", "3", ""]), Ok(()));
}
