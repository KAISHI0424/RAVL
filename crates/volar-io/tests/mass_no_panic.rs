//! T162: the `.mass` parser never panics, and every warning it reports names
//! a line inside the file. Property tests on random text and on the AVL
//! sample `.mass` files with lines deleted, duplicated, swapped or replaced.
//! The mass properties, the report and the writer must not panic either.

use proptest::prelude::*;
use volar_io::mass::{MassFile, parse_mass};
use volar_testdata::runs_dir;

/// Pieces that reach every kind of `.mass` line: parameters, `*` and `+`
/// lines, table rows, comments.
const PIECES: &[&str] = &[
    "Lunit", "Munit", "Tunit", "g", "rho", "=", "*", "+", "#", "!", "0", "1", "-1", "0.5", "1e3",
    "2*", "3*1", ",", "/", ";", "m", "kg", "s", "inf", "nan", "1e400", "-0", "1.5+3", "\t", "é",
    "∞", "  ", "wing", "0.0254",
];

fn line() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => prop::collection::vec(
            (prop::sample::select(PIECES), prop::sample::select(&[" ", "  ", ",", "\t", ""][..])),
            0..14,
        )
        .prop_map(|v| v.into_iter().map(|(p, s)| format!("{p}{s}")).collect::<String>()),
        1 => any::<String>().prop_map(|s| s.replace(['\n', '\r'], " ")),
        1 => "[ -~]{0,140}",
    ]
}

fn check(src: &str) -> Result<MassFile, TestCaseError> {
    let n = src.lines().count();
    let f = parse_mass(src);
    for w in &f.warnings {
        prop_assert!(
            (1..=n).contains(&w.line),
            "warning at line {} of {n}: {}",
            w.line,
            w.message
        );
        prop_assert!(!w.message.is_empty());
    }
    for item in &f.items {
        prop_assert!(
            (1..=n).contains(&item.line),
            "row at line {} of {n}",
            item.line
        );
    }
    if let Some(p) = f.properties() {
        let _ = p.tensor();
    }
    let _ = f.report([0.0; 3]);
    let _ = f.derived_units();
    let _ = f.write();
    Ok(f)
}

fn samples() -> Vec<Vec<String>> {
    let mut files: Vec<_> = std::fs::read_dir(runs_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "mass"))
        .collect();
    files.sort();
    files
        .iter()
        .map(|p| {
            std::fs::read_to_string(p)
                .unwrap()
                .replace("\r\n", "\n")
                .lines()
                .map(str::to_string)
                .collect()
        })
        .collect()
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

#[test]
fn every_sample_passes_the_check() {
    let all = samples();
    assert_eq!(all.len(), 10);
    for s in &all {
        let f = check(&s.join("\n")).unwrap();
        assert!(f.warnings.is_empty() && !f.items.is_empty());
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
