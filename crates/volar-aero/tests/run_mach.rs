//! T147: run cases with a Mach number the Prandtl-Glauert correction
//! can't use (>= 1, negative or NaN) are reported with their case number
//! and `prandtl_glauert`'s error text; subsonic cases are read unchanged.

use volar_aero::mach::prandtl_glauert;
use volar_io::run::names::RunNames;
use volar_io::run::read::{MachProblem, RunTables, read_run};
use volar_io::run::tables::Parameter;

fn tables(text: &str) -> RunTables {
    let mut t = RunTables::zeroed(0);
    let report = read_run(text, &RunNames::new(&[]), &mut t);
    assert_eq!(report.error, None);
    assert!(report.messages.is_empty(), "{:?}", report.messages);
    t
}

fn case(n: usize, mach: &str) -> String {
    format!(" Run case {n:>2}:  case {n}\n alpha -> alpha = 1.0\n Mach = {mach}\n")
}

const TEXT: &str = "is outside the subsonic range 0 <= Mach < 1 that the Prandtl-Glauert \
                    correction needs";

#[test]
fn supersonic_and_negative_cases_are_reported_exactly() {
    let text: String = [
        case(1, "0.5"),
        case(2, "1.0"),
        case(3, "1.5"),
        case(4, "0.0"),
        case(5, "-0.2"),
        case(6, "0.99"),
        case(7, "NaN"),
    ]
    .concat();
    let t = tables(&text);
    assert_eq!(t.nrun, 7);
    let problems = t.mach_problems(prandtl_glauert);
    let shown: Vec<String> = problems.iter().map(MachProblem::to_string).collect();
    assert_eq!(
        shown,
        [
            format!("run case 2: Mach 1 {TEXT}"),
            format!("run case 3: Mach 1.5 {TEXT}"),
            format!("run case 5: Mach -0.2 {TEXT}"),
            format!("run case 7: Mach NaN {TEXT}"),
        ]
    );
    // The message is prandtl_glauert's own.
    assert_eq!(
        problems[1].message,
        prandtl_glauert(1.5).unwrap_err().to_string()
    );
    assert_eq!(
        problems.iter().map(|p| p.case).collect::<Vec<_>>(),
        [2, 3, 5, 7]
    );
}

#[test]
fn subsonic_cases_parse_unchanged() {
    let machs = ["0", "0.0", "0.3", "0.5", "0.8", "0.9", "0.99", "0.999999"];
    let text: String = machs
        .iter()
        .enumerate()
        .map(|(i, m)| case(i + 1, m))
        .collect();
    let t = tables(&text);
    assert!(t.mach_problems(prandtl_glauert).is_empty());
    // Checking changes nothing: the values are those written.
    let k = Parameter::Mach.index() - 1;
    for (i, m) in machs.iter().enumerate() {
        assert_eq!(t.parval[i][k], m.parse::<f64>().unwrap(), "case {}", i + 1);
    }
    let again = tables(&text);
    assert_eq!(t, again);
}

#[test]
fn only_cases_up_to_nrun_are_checked() {
    // A case number past NRUN can't exist; cases not setting Mach keep 0.
    let mut t = tables(&case(1, "0.2"));
    let k = Parameter::Mach.index() - 1;
    t.parval[3][k] = 2.0; // beyond NRUN = 1
    assert!(t.mach_problems(prandtl_glauert).is_empty());
    let t = tables(" Run case  1:  no Mach\n alpha -> alpha = 1.0\n");
    assert_eq!(t.parval[0][k], 0.0);
    assert!(t.mach_problems(prandtl_glauert).is_empty());
    // After a read error, NRUN is 0 and nothing is reported.
    let mut t = RunTables::zeroed(0);
    let r = read_run(
        &(case(1, "1.5") + " alpha -> alpha = x\n"),
        &RunNames::new(&[]),
        &mut t,
    );
    assert!(r.error.is_some());
    assert!(t.mach_problems(prandtl_glauert).is_empty());
}
