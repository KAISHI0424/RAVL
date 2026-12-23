//! T933: `oper_session` on random sequences of its run-case commands
//! (numbers in and out of range, `+`, `-`, `N` with and without a name,
//! `L`, `?`): it never panics, a session that ends with its blank line
//! returns `Ok`, `NRUN` stays within 1 to `NRMAX`, and `IRUN` and `IRUNE`
//! within 1 to `NRUN` (`IRUNE` may stay 0 until a `-`).

use proptest::prelude::*;
use std::sync::OnceLock;
use volar_aero::oper::{OperContext, oper_session};
use volar_io::case::{Case, RunFile, load};
use volar_io::run::lines::NRMAX;
use volar_io::run::tables::UnitNames;
use volar_testdata::runs_dir;

fn sample(name: &str) -> &'static Case {
    static SUPRA: OnceLock<Case> = OnceLock::new();
    static PLANE: OnceLock<Case> = OnceLock::new();
    let cell = if name == "supra" { &SUPRA } else { &PLANE };
    cell.get_or_init(|| load(&runs_dir().join(format!("{name}.avl"))).unwrap())
}

fn command() -> impl Strategy<Value = Vec<&'static str>> {
    prop_oneof![
        4 => prop::sample::select(vec![
            "0", "1", "2", "3", "5", "9", "30", "1.5", "2,3", "2*4", "+", "+", "-", "-", "?",
            "l", "n a name", "n",
        ])
        .prop_map(|c| if c == "n" { vec!["n", "asked name"] } else { vec![c] }),
        1 => Just(vec!["n", ""]),
    ]
}

fn check(name: &str, commands: &[Vec<&str>]) -> Result<(), TestCaseError> {
    let case = sample(name);
    let RunFile::Read { tables, report } = &case.run else {
        panic!("{name} has a .run file");
    };
    let mut tables = tables.clone();
    let units = case
        .mass
        .as_ref()
        .map_or_else(UnitNames::default, UnitNames::from_mass);
    let (mut irun, mut irune) = (1, 0);
    let mut input: Vec<&str> = commands.iter().flatten().copied().collect();
    input.push("");
    let deletes = input.iter().filter(|l| **l == "-").count();
    let (_, end) = {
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
        oper_session(&mut cx, input.iter().copied())
    };
    prop_assert_eq!(end, Ok(()));
    prop_assert!((1..=NRMAX as usize).contains(&tables.nrun));
    prop_assert!((1..=tables.nrun).contains(&irun));
    prop_assert!(irune <= tables.nrun);
    if deletes == 0 {
        prop_assert_eq!(irune, 0);
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn random_sessions_on_supra(commands in prop::collection::vec(command(), 0..20)) {
        check("supra", &commands)?;
    }

    #[test]
    fn random_sessions_on_plane(commands in prop::collection::vec(command(), 0..20)) {
        check("plane", &commands)?;
    }
}

#[test]
fn adding_stops_at_nrmax() {
    let case = sample("supra");
    let RunFile::Read { tables, .. } = &case.run else {
        panic!()
    };
    let mut tables = tables.clone();
    let units = UnitNames::default();
    let (mut irun, mut irune) = (1, 0);
    let mut input = vec!["+"; 30];
    input.push("");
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
            solver: None,
        };
        oper_session(&mut cx, input)
    };
    assert_eq!(end, Ok(()));
    assert_eq!(tables.nrun, NRMAX as usize);
    assert_eq!(irun, NRMAX as usize - 4);
    let text = String::from_utf8(text).unwrap();
    // 5 cases to 25: 20 copies, then 10 refusals.
    assert_eq!(text.matches("Initializing new run case").count(), 20);
    assert_eq!(
        text.matches("c>  \n * Run case array limit NRMAX reached\n")
            .count(),
        10
    );
}
