//! T172: the file name VOLAR takes from the line after an `AFILE` or `BFILE`
//! keyword is exactly the one AVL takes, on every line of the probe input
//! (`tools/probes/data/file_name_lines.txt`, probe `file_name`, which runs
//! AVL's own AFILE and BFILE blocks of `ainput.f` on each line).

use volar_io::avl::file_name;
use volar_io::lexer::significant_lines;
use volar_testdata::workspace_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap()
        .replace("\r\n", "\n")
}

/// AVL's result for one line: `Some(name)`, or `None` for bad quotes.
type Row = (usize, Option<String>);

/// The probe rows of one block (`'A'` for AFILE, `'B'` for BFILE) and the
/// line count of its end-of-file row.
fn probe_rows(probe: &str, block: char) -> (Vec<Row>, usize) {
    let prefix = format!("@{block} ");
    let mut rows = Vec::new();
    let mut eof = None;
    for row in probe.lines().filter_map(|r| r.strip_prefix(&prefix)) {
        if let Some(n) = row.strip_prefix("EOF ") {
            assert!(eof.is_none(), "two EOF rows for block {block}");
            eof = Some(n.parse().unwrap());
            continue;
        }
        let (iline, rest) = row.split_once(' ').unwrap();
        let name = match rest {
            "BAD" => None,
            _ => Some(
                rest.strip_prefix('[')
                    .and_then(|r| r.strip_suffix(']'))
                    .unwrap_or_else(|| panic!("bad probe row {row:?}"))
                    .to_string(),
            ),
        };
        rows.push((iline.parse().unwrap(), name));
    }
    (rows, eof.expect("an EOF row"))
}

#[test]
fn matches_avl_on_every_probe_line() {
    let input = read("tools/probes/data/file_name_lines.txt");
    let n_lines = input.lines().count();
    assert!(n_lines >= 300, "{n_lines} lines");
    let probe = read("tests/data/probes/file_name.txt");
    let raw: Vec<&str> = input.lines().collect();
    let rust: Vec<Row> = significant_lines(&input)
        .map(|l| (l.number, file_name(l.text)))
        .collect();
    for block in ['A', 'B'] {
        let (avl, eof) = probe_rows(&probe, block);
        assert_eq!(eof, n_lines, "block {block}: AVL read every line");
        assert_eq!(rust.len(), avl.len(), "block {block}");
        for (r, a) in rust.iter().zip(&avl) {
            assert_eq!(r, a, "block {block}, line {}: {:?}", a.0, raw[a.0 - 1]);
        }
    }
    // The input covers every branch: quoted, unquoted, bad quotes, empty
    // names, names that keep tabs or inner blanks, and long lines.
    let names: Vec<&str> = rust.iter().filter_map(|(_, n)| n.as_deref()).collect();
    assert!(rust.iter().filter(|(_, n)| n.is_none()).count() >= 10);
    assert!(names.iter().any(|n| n.is_empty()));
    assert!(names.iter().any(|n| n.contains('\t')));
    assert!(names.iter().any(|n| n.contains("  ")));
    assert!(names.iter().any(|n| n.len() >= 250));
    assert!(raw.iter().filter(|l| l.contains('"')).count() >= 100);
}

#[test]
fn probe_rows_reader() {
    let probe = "# header\n\n ** Bad quotes in file name    2 ...\n \"\n\
                 @A 1 [a b]\n@A 2 BAD\n@A 3 []\n@A EOF 4\n@B 1 [x]\n@B EOF 1\n";
    let (rows, eof) = probe_rows(probe, 'A');
    assert_eq!(
        rows,
        vec![(1, Some("a b".into())), (2, None), (3, Some(String::new()))]
    );
    assert_eq!(eof, 4);
    assert_eq!(probe_rows(probe, 'B'), (vec![(1, Some("x".into()))], 1));
}

mod properties {
    use super::file_name;
    use proptest::prelude::*;

    /// Text without double quotes: blanks, tabs, '!' and name characters.
    fn plain() -> impl Strategy<Value = String> {
        "[ \\ta-z0-9._/!#'-]{0,40}"
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2000))]

        #[test]
        fn unquoted_text_is_the_name_without_outer_blanks(t in plain()) {
            prop_assert_eq!(file_name(&t), Some(t.trim_matches(' ').to_string()));
        }

        #[test]
        fn the_first_quoted_pair_is_the_name(
            pre in plain(),
            inner in plain().prop_filter("not empty", |s| !s.is_empty()),
            post in "[ \\ta-z\"]{0,20}",
        ) {
            let line = format!("{pre}\"{inner}\"{post}");
            prop_assert_eq!(file_name(&line), Some(inner.trim_matches(' ').to_string()));
        }

        #[test]
        fn an_unclosed_or_empty_quote_is_bad(pre in plain(), rest in plain()) {
            prop_assert_eq!(file_name(&format!("{pre}\"{rest}")), None);
            prop_assert_eq!(file_name(&format!("{pre}\"\"{rest}")), None);
        }
    }
}
