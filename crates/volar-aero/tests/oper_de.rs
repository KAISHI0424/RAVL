//! T968: OPER's `DE` in `oper_session` (`tests/data/operde`, see its
//! README): design changes set with pairs (only a line's first pair
//! counts), `?`, "* Bad input", a lone `k` taking the change the last
//! line left, then `X` solving with them and `DE` again, on testdes (five
//! designs) and supra (one); plane, which has no design parameters; and
//! testdes's edge cases. AVL's text apart from round-off numbers.

mod common;

use volar_aero::oper::{OperContext, OperStop, oper_session};
use volar_aero::operx::OperSolver;
use volar_io::case::RunFile;
use volar_io::run::mass::MassValues;
use volar_io::run::read::RunTables;
use volar_io::run::tables::{CaseDefaults, ICTOT, RunCase, Slot, UnitNames};
use volar_testdata::workspace_root;

fn data(name: &str) -> Vec<u8> {
    std::fs::read(workspace_root().join("tests/data/operde").join(name)).unwrap()
}

/// Replays `keys` (after its `oper` line) on `sample`; the text, how it
/// ended, the lines left and the solver's `DELDES`.
fn replay(sample: &str, keys: &str) -> (Vec<u8>, Result<(), OperStop>, Vec<String>, Vec<f64>) {
    let (case, mesh) = common::load_case(sample);
    let mut tables = match case.run.clone() {
        RunFile::Read { tables, .. } => tables,
        _ => runini(&case.avl, mesh.n_controls),
    };
    let units = case
        .mass
        .as_ref()
        .map_or_else(UnitNames::default, UnitNames::from_mass);
    let mass = MassValues::from_file(case.mass.as_ref());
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
            options: None,
            references: None,
            solver: Some(&mut solver),
        };
        oper_session(&mut cx, lines.by_ref())
    };
    (
        text,
        end,
        lines.map(str::to_string).collect(),
        solver.deldes,
    )
}

/// AVL's run cases without a `.run` file: one `RUNINI` case from the
/// `.avl` file's header (no mass file).
fn runini(file: &volar_io::avl::AvlFile, n_controls: usize) -> RunTables {
    let h = &file.header;
    let d = CaseDefaults {
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cd_ref: h.cdp_used(),
        ..CaseDefaults::default()
    };
    let rc = RunCase::initial(n_controls, &d);
    let mut t = RunTables::zeroed(n_controls);
    t.nrun = 1;
    t.icon[0] = rc
        .constraints
        .iter()
        .map(|c| match c {
            Slot::Fixed(c) => c.index(),
            Slot::Control(n) => ICTOT + n,
        })
        .collect();
    t.conval[0] = rc.constraint_values;
    t.parval[0] = rc.parameters;
    t.titles[0] = Some(rc.title);
    t
}

#[test]
fn testdes_design_changes() {
    let keys = String::from_utf8(data("testdes-de.keys")).unwrap();
    let (text, end, rest, deldes) = replay("testdes", &keys);
    assert_eq!(end, Ok(()));
    assert_eq!(rest, ["quit"]);
    let noise = common::compare_replay(&data("testdes-de.log"), &text);
    eprintln!("{noise} round-off numbers differ");
    assert_eq!(deldes, [0.5, -0.3, 1.0, 0.0, 1.0]);
    let text = String::from_utf8(text).unwrap();
    assert_eq!(
        text.matches(" Current design parameter changes:\n").count(),
        3
    );
    assert_eq!(text.matches(" * Bad input\n").count(), 1);
}

#[test]
fn supra_twist_change() {
    let keys = String::from_utf8(data("supra-de.keys")).unwrap();
    let (text, end, rest, deldes) = replay("supra", &keys);
    assert_eq!(end, Ok(()));
    assert_eq!(rest, ["quit"]);
    let noise = common::compare_replay(&data("supra-de.log"), &text);
    eprintln!("{noise} round-off numbers differ");
    assert_eq!(deldes, [1.0]);
    let text = String::from_utf8(text).unwrap();
    assert_eq!(text.matches(" * Bad input\n").count(), 1);
}

#[test]
fn plane_has_no_designs() {
    let keys = String::from_utf8(data("plane-de.keys")).unwrap();
    let (text, end, rest, deldes) = replay("plane", &keys);
    assert_eq!(end, Ok(()));
    assert_eq!(rest, ["quit"]);
    common::compare_replay(&data("plane-de.log"), &text);
    assert!(deldes.is_empty());
}

/// Indices out of range are refused, `k` is truncated, a line of empty
/// fields (`,`) keeps the last pair (`RINP`), `I` zeroes the changes, and
/// a change makes the listings wait for a new `X`: a recorded testdes
/// session (`testdes-edge`).
#[test]
fn edge_cases() {
    let keys = String::from_utf8(data("testdes-edge.keys")).unwrap();
    let (text, end, rest, deldes) = replay("testdes", &keys);
    assert_eq!(end, Ok(()));
    assert_eq!(rest, ["quit"]);
    common::compare_replay(&data("testdes-edge.log"), &text);
    assert_eq!(deldes, [0.0; 5]);
    let text = String::from_utf8(text).unwrap();
    assert_eq!(
        text.matches(" Index k out of bounds. Input ignored.\n")
            .count(),
        3
    );
    assert_eq!(
        text.matches(" Current design parameter changes:\n").count(),
        2
    );
    assert!(text.contains("c>   * Execute flow calculation first!\n"));
    let (_, _, _, deldes) = replay("testdes", "oper\nde\n2.9 4\n\n\nquit\n");
    assert_eq!(deldes, [0.0, 4.0, 0.0, 0.0, 0.0]);
}

/// T1059: design changes through `DE`, then `XX` (the run case solved
/// with them), `ST`, `SB`, `MRF` and `ST` again (`testdes-dexx`): the
/// design-derivative blocks (`CLd01` ..) at the changed state, in the
/// printed listings and to full precision in the MRF one.
#[test]
fn design_changes_through_xx_and_derivatives() {
    let keys = String::from_utf8(data("testdes-dexx.keys")).unwrap();
    let (text, end, rest, deldes) = replay("testdes", &keys);
    assert_eq!(end, Ok(()));
    assert_eq!(rest, ["quit"]);
    let noise = common::compare_replay(&data("testdes-dexx.log"), &text);
    eprintln!("{noise} round-off numbers differ");
    assert_eq!(deldes, [0.5, 0.0, -0.2, 0.0, 0.0]);
    let text = String::from_utf8(text).unwrap();
    // Two ST listings (printed, then MRF) and one SB.
    assert_eq!(text.matches("Stability-axis derivatives...").count(), 2);
    assert_eq!(
        text.matches(" Geometry-axis derivatives...").count()
            + text.matches("Body-axis derivatives...").count(),
        1
    );
    // The printed listings name the five designs' derivative columns,
    // and every listing shows the changes.
    assert_eq!(
        text.matches("Des1         g01     Des2         g02     Des3         g03")
            .count(),
        2
    );
    assert!(text.contains("   Des3            =  -0.20000\n"));
    assert!(text.contains(" 5.000000000000000E-01  Des1"));
    assert!(
        text.contains("MRF: all subsequent output in full-precision machine readable format\n")
    );
}
