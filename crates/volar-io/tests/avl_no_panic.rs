//! T161: `parse_avl` never panics, and every error and warning it reports
//! names a line inside the file. Property tests on random text and on the
//! AVL samples with lines deleted, duplicated, swapped or replaced.

use proptest::prelude::*;
use volar_io::avl::parse_avl;
use volar_testdata::{sample_cases, sample_path};

/// Keywords, numbers and junk that make random lines reach deep into the parser.
const PIECES: &[&str] = &[
    "SURFACE",
    "SECTION",
    "BODY",
    "YDUPLICATE",
    "COMPONENT",
    "INDEX",
    "SCALE",
    "TRANSLATE",
    "ANGLE",
    "NOWAKE",
    "NOALBE",
    "NOLOAD",
    "NACA",
    "AIRFOIL",
    "AFILE",
    "BFILE",
    "CLAF",
    "CDCL",
    "CONTROL",
    "DESIGN",
    "EOF",
    "#",
    "!",
    "0",
    "1",
    "-1",
    "0.5",
    "1e3",
    "2*",
    ",",
    "/",
    "\"",
    "x.dat",
    "\"a b.dat\"",
    "flap",
    "inf",
    "nan",
    "1e400",
    "-0",
    "99999999999",
    "1.5+3",
    "\t",
    "é",
    "∞",
    "  ",
];

/// One random line: pieces joined by blanks, commas or tabs, or any text.
fn line() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => prop::collection::vec(
            (prop::sample::select(PIECES), prop::sample::select(&[" ", "  ", ",", "\t", ""][..])),
            0..8,
        )
        .prop_map(|v| v.into_iter().map(|(p, s)| format!("{p}{s}")).collect::<String>()),
        1 => any::<String>().prop_map(|s| s.replace(['\n', '\r'], " ")),
        1 => "[ -~]{0,40}",
    ]
}

/// The number of lines an error may point at: every line of the file, and
/// line 1 of an empty file.
fn line_count(src: &str) -> usize {
    src.lines().count().max(1)
}

fn check(src: &str) -> Result<(), TestCaseError> {
    let n = line_count(src);
    match parse_avl(src) {
        Ok(file) => {
            for w in &file.warnings {
                prop_assert!(
                    (1..=n).contains(&w.line),
                    "warning at line {} of {n}: {}",
                    w.line,
                    w.message
                );
            }
        }
        Err(e) => {
            prop_assert!(
                (1..=n).contains(&e.line),
                "error at line {} of {n}: {}",
                e.line,
                e.message
            );
            prop_assert!(e.column >= 1, "error at column 0: {}", e);
            prop_assert!(!e.message.is_empty());
        }
    }
    Ok(())
}

fn samples() -> Vec<Vec<String>> {
    sample_cases()
        .iter()
        .map(|c| {
            std::fs::read_to_string(sample_path(&format!("{c}.avl")))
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
    Truncate(prop::sample::Index),
}

fn edit() -> impl Strategy<Value = Edit> {
    use prop::sample::Index;
    prop_oneof![
        any::<Index>().prop_map(Edit::Delete),
        any::<Index>().prop_map(Edit::Duplicate),
        (any::<Index>(), any::<Index>()).prop_map(|(a, b)| Edit::Swap(a, b)),
        (any::<Index>(), line()).prop_map(|(a, l)| Edit::Replace(a, l)),
        (any::<Index>(), line()).prop_map(|(a, l)| Edit::Insert(a, l)),
        any::<Index>().prop_map(Edit::Truncate),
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
        Edit::Truncate(i) => {
            let k = i.index(lines.len());
            lines.truncate(k);
        }
    }
}

#[test]
fn every_sample_parses_cleanly_and_passes_the_check() {
    let all = samples();
    assert!(all.len() >= 50, "{} samples", all.len());
    for s in &all {
        let src = s.join("\n");
        check(&src).unwrap();
        // The samples are ASCII: no non-ASCII warning (T168).
        let f = parse_avl(&src).unwrap();
        assert!(
            !f.warnings
                .iter()
                .any(|w| w.message.starts_with("non-ASCII"))
        );
    }
}

#[test]
fn errors_at_the_end_of_an_empty_file_point_at_line_1() {
    for src in ["", "\n", "   \n", "# only a comment\n"] {
        let e = parse_avl(src).unwrap_err();
        assert_eq!(e.line, 1.max(src.lines().count()), "{src:?}");
        assert_eq!(e.message, "file ended; expected the configuration title");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(5000))]

    #[test]
    fn random_text_never_panics(lines in prop::collection::vec(line(), 0..40), crlf in any::<bool>()) {
        let src = lines.join(if crlf { "\r\n" } else { "\n" });
        check(&src)?;
    }

    /// A valid header first, so the random lines reach the keyword parser.
    #[test]
    fn random_lines_after_a_header_never_panic(lines in prop::collection::vec(line(), 0..60)) {
        let mut src = String::from("Random\n0.0\n0 0 0.0\n1 1 1\n0 0 0\n");
        src.push_str(&lines.join("\n"));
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
