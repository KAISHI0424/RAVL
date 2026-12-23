//! T620: the `.run` reader never panics, and every error it reports names a
//! line inside the file. Property tests (as T161 for `.avl` and T162 for
//! `.mass` files) on random bytes, on random lines built from `.run`
//! pieces, and on AVL's 16 sample `.run` files with lines deleted,
//! duplicated, swapped, replaced or inserted, each read with its own
//! `.avl` file's control names. What comes after reading must not panic
//! either: the `RUNSAV` writer, the Mach check and `MSET`'s mass put; and
//! a file that reads to the end without an error and sets every
//! variable's constraint, written by `RUNSAV`, reads back with the same
//! constraints and `NRUN`, and from the second write on `RUNSAV`'s bytes
//! stay the same.

use proptest::prelude::*;
use volar_io::case::load;
use volar_io::run::lines::NRMAX;
use volar_io::run::mass::{MassValues, mset_cases, put_mass};
use volar_io::run::names::RunNames;
use volar_io::run::read::{RunGetError, RunTables, read_run_bytes};
use volar_io::run::tables::UnitNames;
use volar_io::run::write::write_run;
use volar_testdata::runs_dir;

/// Pieces that reach every kind of `.run` line: case headers, constraint
/// and parameter lines, every table name, controls, numbers, separators.
const PIECES: &[&str] = &[
    "Run case",
    ":",
    " 1:",
    "25:",
    "26:",
    "0:",
    "-1:",
    "->",
    "=",
    "alpha",
    "beta",
    "pb/2V",
    "qc/2V",
    "rb/2V",
    "CL",
    "CY",
    "Cl roll mom",
    "Cm pitchmom",
    "Cn yaw  mom",
    "flap",
    "aileron",
    "elevator",
    "rudder",
    "slat",
    "Mach",
    "velocity",
    "density",
    "grav.acc.",
    "turn_rad.",
    "load fac.",
    "X_cg",
    "Y_cg",
    "Z_cg",
    "mass",
    "Ixx",
    "Iyy",
    "Izz",
    "Ixy",
    "Iyz",
    "Izx",
    "visc CL_a",
    "visc CL_u",
    "visc CM_a",
    "visc CM_u",
    "bank",
    "elevation",
    "heading",
    "CDo",
    "deg",
    "m/s",
    "kg/m^3",
    "0",
    "1",
    "-1",
    "0.5",
    "1e3",
    "1d2",
    "2*",
    "3*1",
    ",",
    "/",
    ";",
    "inf",
    "nan",
    "1e400",
    "-0",
    "1.5+3",
    "\t",
    "é",
    "∞",
    "  ",
    "-------",
    "\u{a0}",
    "x",
];

fn line() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![
        4 => prop::collection::vec(
            (prop::sample::select(PIECES), prop::sample::select(&[" ", "  ", ",", "\t", ""][..])),
            0..14,
        )
        .prop_map(|v| v.into_iter().map(|(p, s)| format!("{p}{s}")).collect::<String>().into_bytes()),
        1 => any::<String>().prop_map(|s| s.replace(['\n', '\r'], " ").into_bytes()),
        1 => prop::collection::vec(any::<u8>().prop_filter("no newline", |b| *b != b'\n'), 0..120),
        1 => "[ -~]{0,140}".prop_map(String::into_bytes),
    ]
}

/// The number of lines the reader sees (it splits as `str::lines` does).
fn line_count(bytes: &[u8]) -> usize {
    if bytes.is_empty() {
        return 0;
    }
    let body = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    body.split(|&b| b == b'\n').count()
}

fn check(bytes: &[u8], controls: &[Vec<u8>]) -> Result<(), TestCaseError> {
    let refs: Vec<&[u8]> = controls.iter().map(Vec::as_slice).collect();
    let names = RunNames::new(&refs);
    let mut tables = RunTables::zeroed(controls.len());
    let report = read_run_bytes(bytes, &names, &mut tables);
    let n = line_count(bytes);
    match &report.error {
        Some(RunGetError::ReadError { line, .. }) | Some(RunGetError::AvlCrash { line }) => {
            prop_assert!((1..=n).contains(line), "error at line {line} of {n}");
        }
        None => {}
    }
    if matches!(report.error, Some(RunGetError::ReadError { .. })) {
        prop_assert_eq!(tables.nrun, 0, "a read error leaves NRUN = 0");
    }
    prop_assert!(tables.nrun <= NRMAX as usize);
    for m in &report.messages {
        prop_assert!(!m.is_empty());
    }
    let _ = tables.mach_problems(|m| {
        if (0.0..1.0).contains(&m) {
            Ok(())
        } else {
            Err("Mach out of range")
        }
    });
    let written = write_run(&tables, &refs, &UnitNames::default(), report.latin1);
    // A variable whose constraint was never set (ICON 0: no line for it,
    // and AVL calls no RUNINI before RUNGET at start-up) is written with a
    // blank constraint name, which reads back as the first constraint (an
    // empty name matches the first table entry, as in AVL). So the round
    // trip below holds once every variable of cases 1..NRUN is set.
    let all_set = tables.icon[..tables.nrun]
        .iter()
        .all(|row| row.iter().all(|&ic| ic != 0));
    if report.error.is_none() && all_set {
        // RUNSAV prints values to 6 digits and its title line puts two
        // blanks after the colon, which RUNGET's 40-byte title window then
        // counts (a 39- or 40-byte title loses its end, see
        // `a_long_title_loses_its_end_on_a_round_trip`). So the file reads
        // back with the same constraint choices and NRUN, and from the
        // second write on the bytes no longer change.
        let read = |bytes: &[u8]| {
            let mut t = RunTables::zeroed(controls.len());
            let r = read_run_bytes(bytes, &names, &mut t);
            (t, r)
        };
        let (again, r2) = read(&written);
        prop_assert_eq!(&r2.error, &None, "{}", String::from_utf8_lossy(&written));
        prop_assert_eq!(again.nrun, tables.nrun);
        for k in 0..tables.nrun {
            prop_assert_eq!(&again.icon[k], &tables.icon[k], "case {} ICON", k + 1);
        }
        let second = write_run(&again, &refs, &UnitNames::default(), r2.latin1);
        let (third_tables, r3) = read(&second);
        let third = write_run(&third_tables, &refs, &UnitNames::default(), r3.latin1);
        prop_assert!(
            third == second,
            "third write differs:\n{}\n---\n{}",
            String::from_utf8_lossy(&second),
            String::from_utf8_lossy(&third)
        );
    }
    let mut t = tables.clone();
    if let Some(cases) = mset_cases(0, t.nrun) {
        put_mass(&mut t, cases, &MassValues::default());
    }
    Ok(())
}

/// A sample `.run` file's lines and its `.avl` file's control names.
type Sample = (Vec<Vec<u8>>, Vec<Vec<u8>>);

/// Every sample `.run` file's lines, with its `.avl` file's control names.
fn samples() -> Vec<Sample> {
    let mut files: Vec<_> = std::fs::read_dir(runs_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "run"))
        .collect();
    files.sort();
    files
        .iter()
        .map(|p| {
            let case = load(&p.with_extension("avl")).unwrap();
            let controls = case
                .avl
                .control_name_bytes()
                .into_iter()
                .map(<[u8]>::to_vec)
                .collect();
            let bytes = std::fs::read(p).unwrap();
            let body = bytes.strip_suffix(b"\n").unwrap_or(&bytes);
            let lines = body
                .split(|&b| b == b'\n')
                .map(|l| l.strip_suffix(b"\r").unwrap_or(l).to_vec())
                .collect();
            (lines, controls)
        })
        .collect()
}

#[derive(Debug, Clone)]
enum Edit {
    Delete(prop::sample::Index),
    Duplicate(prop::sample::Index),
    Swap(prop::sample::Index, prop::sample::Index),
    Replace(prop::sample::Index, Vec<u8>),
    Insert(prop::sample::Index, Vec<u8>),
}

fn edit() -> impl Strategy<Value = Edit> {
    use prop::sample::Index;
    prop_oneof![
        any::<Index>().prop_map(Edit::Delete),
        any::<Index>().prop_map(Edit::Duplicate),
        (any::<Index>(), any::<Index>()).prop_map(|(a, b)| Edit::Swap(a, b)),
        (any::<Index>(), line()).prop_map(|(a, l)| Edit::Replace(a, l)),
        (any::<Index>(), line()).prop_map(|(a, l)| Edit::Insert(a, l)),
    ]
}

fn apply(lines: &mut Vec<Vec<u8>>, e: &Edit) {
    if lines.is_empty() {
        return;
    }
    match e {
        Edit::Delete(i) => {
            lines.remove(i.index(lines.len()));
        }
        Edit::Duplicate(i) => {
            let k = i.index(lines.len());
            lines.insert(k, lines[k].clone());
        }
        Edit::Swap(a, b) => {
            let (a, b) = (a.index(lines.len()), b.index(lines.len()));
            lines.swap(a, b);
        }
        Edit::Replace(i, l) => {
            let k = i.index(lines.len());
            lines[k] = l.clone();
        }
        Edit::Insert(i, l) => {
            let k = i.index(lines.len() + 1);
            lines.insert(k, l.clone());
        }
    }
}

fn join(lines: &[Vec<u8>], crlf: bool) -> Vec<u8> {
    lines.join(if crlf { &b"\r\n"[..] } else { &b"\n"[..] })
}

#[test]
fn every_sample_passes_the_check() {
    let all = samples();
    assert_eq!(all.len(), 16);
    for (lines, controls) in &all {
        check(&join(lines, false), controls).unwrap();
        check(&join(lines, true), controls).unwrap();
    }
}

#[test]
fn a_long_title_loses_its_end_on_a_round_trip() {
    // RUNGET keeps LINE(KCOL+1:80) in the 40-byte RTITLE, then strips it;
    // RUNSAV writes ' Run case', I3, ':  ', RTITLE. A 40-byte title right
    // after the colon reads whole, but its RUNSAV line puts two blanks in
    // the window, so the title comes back 38 bytes long.
    let names = RunNames::new(&[]);
    let title = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abcd";
    assert_eq!(title.len(), 40);
    let mut t = RunTables::zeroed(0);
    let src = format!(" 1:{title}xyz\n alpha -> alpha = 1\n");
    let r = read_run_bytes(src.as_bytes(), &names, &mut t);
    assert_eq!(r.error, None);
    assert_eq!(t.titles[0].as_deref(), Some(title));
    let w = write_run(&t, &[], &UnitNames::default(), false);
    let line = String::from_utf8_lossy(&w)
        .lines()
        .find(|l| l.contains("Run case"))
        .unwrap()
        .to_string();
    assert_eq!(line, format!(" Run case  1:  {title}"));
    let mut t2 = RunTables::zeroed(0);
    read_run_bytes(&w, &names, &mut t2);
    assert_eq!(t2.titles[0].as_deref(), Some(&title[..38]));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(5000))]

    #[test]
    fn random_bytes_never_panic(bytes in prop::collection::vec(any::<u8>(), 0..400)) {
        check(&bytes, &[b"flap".to_vec(), b"elevator".to_vec()])?;
    }

    #[test]
    fn random_lines_never_panic(
        lines in prop::collection::vec(line(), 0..40),
        crlf in any::<bool>(),
        n_controls in 0usize..4,
    ) {
        let controls: Vec<Vec<u8>> = ["flap", "aileron", "elevator", "rudder"][..n_controls]
            .iter()
            .map(|s| s.as_bytes().to_vec())
            .collect();
        check(&join(&lines, crlf), &controls)?;
    }

    #[test]
    fn edited_samples_never_panic(
        pick in any::<prop::sample::Index>(),
        edits in prop::collection::vec(edit(), 1..6),
        crlf in any::<bool>(),
    ) {
        thread_local! {
            static SAMPLES: Vec<Sample> = samples();
        }
        let (mut lines, controls) = SAMPLES.with(|s| s[pick.index(s.len())].clone());
        for e in &edits {
            apply(&mut lines, e);
        }
        check(&join(&lines, crlf), &controls)?;
    }
}
