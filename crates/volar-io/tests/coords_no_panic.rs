//! T167: `read_coordinates` and `read_body_shape` never panic, and every error
//! names a line inside the file. Property tests on random text and on the AVL
//! sample coordinate files (`*.dat`) with lines deleted, duplicated, swapped
//! or replaced.

use proptest::prelude::*;
use volar_io::coords::{read_body_shape, read_coordinates};
use volar_testdata::runs_dir;

/// Pieces that reach every branch: numbers in every Fortran form, the 999
/// marker, nulls, slashes, repeat counts, `;`, names and junk.
const PIECES: &[&str] = &[
    "0", "1", "-1", "0.5", ".25", "1e-3", "2D-2", "1.5+3", "999", "999.0", "2*", "3*0.5", ",", "/",
    ";", "x", "NACA", "inf", "nan", "1e400", "-0", "\t", "é", "∞", "  ", "!",
];

fn line() -> impl Strategy<Value = String> {
    prop_oneof![
        4 => prop::collection::vec(
            (prop::sample::select(PIECES), prop::sample::select(&[" ", "  ", ",", "\t", ""][..])),
            0..6,
        )
        .prop_map(|v| v.into_iter().map(|(p, s)| format!("{p}{s}")).collect::<String>()),
        1 => any::<String>().prop_map(|s| s.replace(['\n', '\r'], " ")),
        1 => "[ -~]{0,100}",
    ]
}

fn check(src: &str) -> Result<(), TestCaseError> {
    let n = src.lines().count().max(1);
    for (what, got) in [
        ("airfoil", read_coordinates(src)),
        ("body", read_body_shape(src)),
    ] {
        match got {
            Ok(f) => {
                prop_assert!(
                    f.points
                        .iter()
                        .flatten()
                        .all(|v| !v.is_nan() || src.to_ascii_lowercase().contains("nan"))
                );
            }
            Err(e) => {
                prop_assert!(
                    (1..=n).contains(&e.line),
                    "{what}: error at line {} of {n}: {}",
                    e.line,
                    e.message
                );
                prop_assert!(e.column >= 1, "{what}: column 0: {e}");
                prop_assert!(!e.message.is_empty());
            }
        }
    }
    Ok(())
}

/// Sample `.dat` files with their names.
fn named_samples() -> Vec<(String, Vec<String>)> {
    let mut files: Vec<_> = std::fs::read_dir(runs_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "dat"))
        .collect();
    files.sort();
    files
        .iter()
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            let lines = String::from_utf8_lossy(&std::fs::read(p).unwrap())
                .replace("\r\n", "\n")
                .lines()
                .map(str::to_string)
                .collect();
            (name, lines)
        })
        .collect()
}

fn samples() -> Vec<Vec<String>> {
    named_samples().into_iter().map(|(_, l)| l).collect()
}

#[derive(Debug, Clone)]
enum Edit {
    Delete(prop::sample::Index),
    Duplicate(prop::sample::Index),
    Swap(prop::sample::Index, prop::sample::Index),
    Replace(prop::sample::Index, String),
    Insert(prop::sample::Index, String),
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

fn apply(lines: &mut Vec<String>, e: &Edit) {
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

/// `w04.dat` and `w10.dat` hold span-loading data, not coordinates: their
/// second line is `#`, which AVL's READBL also fails to read.
const NOT_COORDINATES: [&str; 2] = ["w04.dat", "w10.dat"];

#[test]
fn every_sample_reads_and_passes_the_check() {
    let all = named_samples();
    assert!(all.len() >= 30, "{} samples", all.len());
    for (name, s) in &all {
        let src = s.join("\n");
        check(&src).unwrap();
        match read_coordinates(&src) {
            Ok(f) => {
                assert!(!NOT_COORDINATES.contains(&name.as_str()), "{name}");
                assert!(f.points.len() > 2, "{name}");
                assert!(f.warnings.is_empty(), "{name}: {:?}", f.warnings);
            }
            Err(e) => {
                assert!(NOT_COORDINATES.contains(&name.as_str()), "{name}: {e}");
                assert_eq!(
                    e.to_string(),
                    "line 2, column 1: expected a number, found '#' (AVL: File READ error)"
                );
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(5000))]

    #[test]
    fn random_text_never_panics(lines in prop::collection::vec(line(), 0..40), crlf in any::<bool>()) {
        let src = lines.join(if crlf { "\r\n" } else { "\n" });
        check(&src)?;
    }

    #[test]
    fn edited_samples_never_panic(
        pick in any::<prop::sample::Index>(),
        edits in prop::collection::vec(edit(), 1..6),
    ) {
        thread_local! {
            static SAMPLES: Vec<Vec<String>> = samples();
        }
        let mut lines = SAMPLES.with(|s| s[pick.index(s.len())].clone());
        for e in &edits {
            apply(&mut lines, e);
        }
        check(&lines.join("\n"))?;
    }
}
