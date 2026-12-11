//! T960: OPER's `X` in `oper_session` (`tests/data/operx`, see its
//! README): plane's run case 1 (trimmed by its elevator) executed, the
//! `O` menu's print flags changed (totals and surfaces), a copied case
//! set to alpha 4 and executed in the same session. The text from OPER's
//! entry equals AVL's byte for byte apart from AVL's round-off: printed
//! numbers below 1e-9 on both sides (trim steps of zero and the signs of
//! zero totals) may differ, as in T776's check.

mod common;

use ravl_aero::oper::{OperContext, OperStop, oper_session};
use ravl_aero::operx::{OperSolver, SETUP_MESSAGES};
use ravl_aero::options::OperOptions;
use ravl_io::case::RunFile;
use ravl_io::run::mass::MassValues;
use ravl_io::run::tables::UnitNames;
use ravl_testdata::{GLIBC_MATH, workspace_root};

/// One unit in the last printed digit of `x` (`0.1234` or `0.123E-04`).
fn last_digit(x: &str) -> f64 {
    let (mantissa, exp) = match x.split_once(['E', 'e']) {
        Some((m, e)) => (m, e.parse::<i32>().unwrap()),
        None => (x, 0),
    };
    let decimals = mantissa.split_once('.').map_or(0, |(_, d)| d.len());
    10f64.powi(exp - i32::try_from(decimals).unwrap())
}

#[test]
fn plane_executes_two_cases() {
    let dir = workspace_root().join("tests/data/operx");
    let keys = std::fs::read_to_string(dir.join("plane-x.keys")).unwrap();
    let log = std::fs::read(dir.join("plane-x.log")).unwrap();
    let (case, mesh) = common::load_case("plane");
    let RunFile::Read { mut tables, report } = case.run.clone() else {
        panic!("plane has a .run file");
    };
    let units = case
        .mass
        .as_ref()
        .map_or_else(UnitNames::default, UnitNames::from_mass);
    let mass = MassValues::from_file(case.mass.as_ref());
    let mut lines = keys.lines();
    assert_eq!(lines.next(), Some("oper"));
    let (mut irun, mut irune) = (1, 0);
    let mut options = OperOptions::new(&case.avl);
    let mut solver = OperSolver::new(case.clone(), mesh);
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
            options: Some(&mut options),
            references: None,
            solver: Some(&mut solver),
        };
        oper_session(&mut cx, lines.by_ref())
    };
    assert_eq!(end, Ok(()));
    assert_eq!(lines.collect::<Vec<_>>(), ["quit"]);
    let mark = b" AVL   c>  ";
    let start = log.windows(mark.len()).position(|w| w == mark).unwrap() + mark.len();
    let avl = String::from_utf8_lossy(&log[start..]).to_string();
    let ours = String::from_utf8(text).unwrap();
    let avl_lines: Vec<&str> = avl.lines().collect();
    let our_lines: Vec<&str> = ours.lines().collect();
    let mut noise = 0;
    for (k, (a, o)) in avl_lines.iter().zip(&our_lines).enumerate() {
        if a == o {
            continue;
        }
        // Equal but for numbers that are round-off on both sides.
        let (wa, wo): (Vec<&str>, Vec<&str>) = (
            a.split_whitespace().collect(),
            o.split_whitespace().collect(),
        );
        assert_eq!(wa.len(), wo.len(), "line {k}:\nAVL:  {a}\nRAVL: {o}");
        assert_eq!(a.len(), o.len(), "line {k}:\nAVL:  {a}\nRAVL: {o}");
        for (x, y) in wa.iter().zip(&wo) {
            if x == y {
                continue;
            }
            let (p, q): (f64, f64) = (
                x.parse().unwrap_or_else(|_| panic!("line {k}: {a} vs {o}")),
                y.parse().unwrap_or_else(|_| panic!("line {k}: {a} vs {o}")),
            );
            let off_glibc = !GLIBC_MATH && (p - q).abs() <= 1.01 * last_digit(x);
            assert!(
                (p.abs() < 1e-9 && q.abs() < 1e-9) || off_glibc,
                "line {k}:\nAVL:  {a}\nRAVL: {o}"
            );
            noise += 1;
        }
    }
    // RAVL's text ends at the blank line that leaves OPER.
    assert_eq!(
        our_lines.len() + 1,
        avl_lines
            .iter()
            .position(|l| l.starts_with(" AVL   c>"))
            .map_or(0, |p| p + 1),
        "line count"
    );
    eprintln!("{noise} round-off numbers differ");
    assert_eq!(ours.matches(SETUP_MESSAGES).count(), 1, "one setup");
    assert_eq!(ours.matches(" iter d(alpha)").count(), 2);
    assert_eq!(ours.matches("Surface Forces (referred to Sref").count(), 1);
    // Label 191: the trimmed case's CL and alpha in the run cases.
    use ravl_io::run::tables::Parameter;
    assert!((tables.parval[0][Parameter::Cl as usize] - 0.39051).abs() < 5e-6);
    assert!((tables.parval[1][Parameter::Alpha as usize] - 4.0).abs() < 1e-12);
    assert_eq!((irun, irune, tables.nrun), (2, 0, 2));
}

#[test]
fn failures_and_no_solver() {
    let (case, mesh) = common::load_case("plane");
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("plane has a .run file");
    };
    let units = UnitNames::default();
    let (mut irun, mut irune) = (1, 0);
    let mut solver = OperSolver::new(case.clone(), mesh);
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
    // A CL the wing cannot reach: "Cannot trim" stops the replay.
    let (_, end) = oper_session(&mut cx, ["a c 100", "x"]);
    assert!(matches!(end, Err(OperStop::Trim(_))), "{end:?}");
    // Without options X prints the totals only.
    let (text, end) = oper_session(&mut cx, ["a c 0.5", "x", ""]);
    assert_eq!(end, Ok(()));
    let text = String::from_utf8(text).unwrap();
    assert!(text.contains(" Vortex Lattice Output -- Total Forces"));
    assert!(!text.contains("Surface Forces"));
    cx.solver = None;
    let (_, end) = oper_session(&mut cx, ["x"]);
    assert_eq!(end, Err(OperStop::Unsupported("X   ".into())));
}
