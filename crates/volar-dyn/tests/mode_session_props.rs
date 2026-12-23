//! T925: `mode_session` on random sequences of the commands it replays
//! (run-case numbers, `,`, `?`, `M` with parameter lines, `T` with item
//! lines, `D` with file names, `G`, `Z`, unknown words): it never panics,
//! a session that ends with its blank line returns `Ok`, `IRUNE` stays
//! within 0 to `NRUN`, at least one run case is left, and `IRUN` comes
//! back unchanged.

use proptest::prelude::*;
use volar_dyn::modemenu::{ModeContext, ModeSession, mode_session};
use volar_io::case::{RunFile, load};
use volar_io::run::read::RunTables;
use volar_io::run::tables::UnitNames;
use volar_testdata::runs_dir;

/// The sample's tables and units, loaded once per test binary.
fn sample(name: &str) -> (RunTables, UnitNames) {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<String, (RunTables, UnitNames)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let mut map = cache.lock().unwrap();
    map.entry(name.to_string())
        .or_insert_with(|| load_sample(name))
        .clone()
}

fn load_sample(name: &str) -> (RunTables, UnitNames) {
    let case = load(&runs_dir().join(format!("{name}.avl"))).unwrap();
    let RunFile::Read { tables, .. } = case.run else {
        panic!("{name} has a .run file");
    };
    (tables, UnitNames::from_mass(case.mass.as_ref().unwrap()))
}

fn read_in_runs(name: &str) -> std::io::Result<String> {
    std::fs::read_to_string(runs_dir().join(name))
}

/// One MODE command with the lines it reads after it.
fn command() -> impl Strategy<Value = Vec<&'static str>> {
    // PARMOD lines that never ask for a value (valid values only).
    let parmod_line = prop::sample::select(vec![
        "v 10", "x 3", "+", "-", "1", "2", "3", "n name", "zz 1", "qq", "bb 10", "mn 0.3", "d 1.2",
        "e 5", "ixx 2",
    ]);
    let time_line = prop::sample::select(vec!["i 0.1", "m 3", "o 0.5", "x", "/", "M ,"]);
    let simple = prop::sample::select(vec![
        "0", "1", "2", "3", "4", "5", "6", "-1", ",", "?", "g", "z", "xyz 2", "-", "1.5", "q 3 x",
    ]);
    prop_oneof![
        4 => simple.prop_map(|c| vec![c]),
        2 => prop::collection::vec(parmod_line, 0..6).prop_map(|mut v| {
            v.insert(0, "m");
            v.push("");
            v
        }),
        1 => prop::collection::vec(time_line, 0..4).prop_map(|mut v| {
            v.insert(0, "t");
            v.push("");
            v
        }),
        1 => prop::sample::select(vec!["", "supra.eig", "missing.eig"]).prop_map(|f| vec!["d", f]),
    ]
}

fn check(name: &str, commands: &[Vec<&str>]) -> Result<(), TestCaseError> {
    let (mut tables, units) = sample(name);
    let mut irun = 1;
    let mut s = ModeSession::default();
    let mut input: Vec<&str> = commands.iter().flatten().copied().collect();
    input.push("");
    let (_, end) = {
        let mut cx = ModeContext {
            tables: &mut tables,
            irun: &mut irun,
            units: &units,
            fildef: name,
            solver: None,
        };
        mode_session(&mut s, &mut cx, input.iter().copied(), read_in_runs)
    };
    prop_assert_eq!(end, Ok(()));
    prop_assert!(tables.nrun >= 1);
    prop_assert!(
        s.irune <= tables.nrun,
        "IRUNE {} of {}",
        s.irune,
        tables.nrun
    );
    prop_assert_eq!(irun, 1);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn random_sessions_on_supra(commands in prop::collection::vec(command(), 0..12)) {
        check("supra", &commands)?;
    }

    #[test]
    fn random_sessions_on_plane(commands in prop::collection::vec(command(), 0..12)) {
        check("plane", &commands)?;
    }
}
