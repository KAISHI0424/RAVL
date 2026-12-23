//! T921: one whole MODE session replayed with `mode_session`
//! (`tests/data/modesession`, see its README): run-case numbers, `M`
//! (with `-`), `T`, `D`, `G`, `Z`, `?`, unknown commands and the empty
//! field, byte for byte from MODE's entry to the blank line that leaves
//! it, and the state after it equals what AVL printed last.

use volar_dyn::eigen::{Complex, Eigenvalue, Mode};
use volar_dyn::modemenu::{LastInteger, ModeContext, ModeSession, ModeStop, mode_session};
use volar_dyn::sysmat::NSYS;
use volar_io::case::{RunFile, load};
use volar_io::run::read::RunTables;
use volar_io::run::tables::UnitNames;
use volar_testdata::{runs_dir, workspace_root};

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
            "differs at byte {k}:\nAVL:  {:?}\nVOLAR: {:?}",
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
    assert_eq!(tables.parval[0][volar_dyn::sysmat::ip::VEE], 9.0);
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
    for c in ["n", "c", "s", "sc", "w x.eig"] {
        let want = format!("{:<4}", c.split(' ').next().unwrap().to_uppercase());
        assert_eq!(run(&[c, ""]), Err(ModeStop::Unsupported(want)), "{c}");
    }
    assert_eq!(run(&["?", "z", "k", "3", ""]), Ok(()));
    // T1055: without modes or a plot the plot commands only answer.
    assert_eq!(run(&["p", "x", "r", "a", "b", "h", "u", ""]), Ok(()));
}

fn mode(re: f64, im: f64) -> Mode {
    Mode {
        value: Eigenvalue { re, im },
        vector: [Complex { re: 0.0, im: 0.0 }; NSYS],
    }
}

/// Runs MODE on supra with `s` and `input`; returns text and result.
fn run_with(s: &mut ModeSession, input: &[&str]) -> (String, Result<(), ModeStop>) {
    let (mut tables, units) = supra();
    let mut irun = 1;
    let mut cx = ModeContext {
        tables: &mut tables,
        irun: &mut irun,
        units: &units,
        fildef: "supra",
        solver: None,
    };
    mode_session(s, &mut cx, input.iter().copied(), read_in_runs)
}

#[test]
fn plot_commands_follow_avls_plot_state() {
    const NO_MODES: &str = " .MODE   c>   First compute eigenmodes with N command\n";
    // Modes only for run case 3 of supra's four.
    let with_modes = || ModeSession {
        modes: vec![
            vec![],
            vec![],
            vec![mode(-1.0, 2.0), mode(-1.0, -2.0)],
            vec![],
        ],
        ..ModeSession::default()
    };
    // Case 2 selected: no modes there, so P, R, X answer and stay at the
    // prompt (no menu between), while "all" (0) finds case 3's.
    let mut s = with_modes();
    let (text, end) = run_with(&mut s, &["2", "p", "r", "x", "0", "p", ""]);
    assert_eq!(end, Ok(()));
    assert_eq!(text.matches(NO_MODES).count(), 3);
    assert!(text.contains(&format!("{NO_MODES}\n{NO_MODES}\n{NO_MODES}\n .MODE   c>")));
    assert!(s.plotted, "P on all cases draws case 3's roots");
    // Before a plot in this MODE call: B and Z refuse, A has no plot; H
    // and U have none in the session either.
    let mut s = with_modes();
    let (text, end) = run_with(&mut s, &["b", "z", "a", "h", "u", ""]);
    assert_eq!(end, Ok(()));
    assert_eq!(text.matches(" No plot to blow up\n").count(), 1);
    assert_eq!(text.matches(" No plot to zoom\n").count(), 1);
    assert_eq!(text.matches(" No active plot\n").count(), 3);
    assert!(!s.plotted);
    // After P the cursor, annotation and hardcopy need a screen.
    for c in ["x", "b", "z", "a", "h"] {
        let mut s = with_modes();
        let want = format!("{c:<4}").to_uppercase();
        assert_eq!(
            run_with(&mut s, &["p", c, ""]).1,
            Err(ModeStop::Unsupported(want)),
            "{c}"
        );
    }
    // R and U redraw silently; a plot of an earlier MODE call still
    // counts for H's and U's REPLOT but not for A (LPLOT is reset).
    let mut s = with_modes();
    let (_, end) = run_with(&mut s, &["p", "r", "u", ""]);
    assert_eq!(end, Ok(()));
    let (text, end) = run_with(&mut s, &["u", "a", ""]);
    assert_eq!(end, Ok(()));
    assert_eq!(text.matches(" No active plot\n").count(), 1);
    assert_eq!(
        run_with(&mut s, &["h", ""]).1,
        Err(ModeStop::Unsupported("H   ".into()))
    );
}
