//! T174: VOLAR splits a text file into lines exactly as the gfortran-built
//! AVL splits it into records, on the probe input
//! (`tools/probes/data/records.txt`, probe `records`), which mixes Unix (LF),
//! Windows (CR LF) and lone CR line ends. Read without any line-end
//! conversion: the file is marked `-text` in `.gitattributes`.

use volar_io::lexer::{LINE_LENGTH, records, significant_lines};
use volar_testdata::workspace_root;

#[test]
fn matches_avl_on_every_record() {
    let bytes = std::fs::read(workspace_root().join("tools/probes/data/records.txt")).unwrap();
    let input = String::from_utf8(bytes).unwrap();
    assert!(input.contains("\r\n") && input.contains("\r\r\n") && input.contains("\n\r"));
    let probe = std::fs::read_to_string(workspace_root().join("tests/data/probes/records.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut avl = Vec::new();
    let mut eof = None;
    for row in probe.lines().filter(|r| !r.starts_with('#')) {
        let mut parts = row.splitn(3, ' ');
        let a = parts.next().unwrap();
        let b = parts.next().unwrap();
        if a == "EOF" {
            eof = Some(b.parse::<usize>().unwrap());
            continue;
        }
        let hex = parts.next().unwrap_or("");
        let text: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        assert_eq!(text.len(), b.parse::<usize>().unwrap(), "{row}");
        assert_eq!(a.parse::<usize>().unwrap(), avl.len() + 1);
        avl.push(String::from_utf8(text).unwrap());
    }
    let ours: Vec<&str> = records(&input).collect();
    assert_eq!(eof, Some(ours.len()), "same number of records");
    assert_eq!(ours.len(), avl.len());
    for (i, (r, a)) in ours.iter().zip(&avl).enumerate() {
        // AVL reads 256 characters into LINE; LEN_TRIM drops trailing blanks.
        let r = &r[..r.len().min(LINE_LENGTH)];
        assert_eq!(r.trim_end_matches(' '), a, "record {}", i + 1);
    }
    // Lone CRs make lines here: far more records than LF characters alone.
    assert!(ours.len() > input.matches('\n').count() + 100);
    // The significant lines are numbered by record, as AVL's ILINE is.
    let last = significant_lines(&input).last().unwrap();
    assert_eq!(last.number, ours.len());
    assert_eq!(last.text, "last line, no line end");
}

#[test]
fn file_ends_match_gfortran() {
    // Checked with gfortran 13.3 (READ (LU,'(A)') LINE, one row per record).
    let cases: &[(&str, &[&str])] = &[
        ("", &[]),
        ("a", &["a"]),
        ("a\n", &["a"]),
        ("a\r", &["a"]),
        ("a\r\n", &["a"]),
        ("\r", &[""]),
        ("\n", &[""]),
        ("\r\n", &[""]),
        ("a\rb", &["a", "b"]),
        ("a\rb\nc", &["a", "b", "c"]),
        ("a\r\r\nb", &["a", "", "b"]),
        ("a\n\rb", &["a", "", "b"]),
        ("a\r\n\r\nb", &["a", "", "b"]),
        ("a\tb\r\n", &["a\tb"]),
        ("a\x0cb\n", &["a\x0cb"]),
    ];
    for (text, want) in cases {
        assert_eq!(records(text).collect::<Vec<_>>(), *want, "{text:?}");
    }
}

mod properties {
    use super::records;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2000))]

        /// Joining the records with LF and splitting again gives them back,
        /// and LF, CR LF and lone CR give the same records.
        #[test]
        fn line_ends_do_not_matter(lines in prop::collection::vec("[a-z !\t]{0,8}", 1..10)) {
            for end in ["\n", "\r\n", "\r"] {
                let text: String = lines.iter().map(|l| format!("{l}{end}")).collect();
                prop_assert_eq!(records(&text).collect::<Vec<_>>(), lines.clone());
            }
        }

        /// Without CRs, records are exactly `str::lines`.
        #[test]
        fn without_cr_records_are_lines(text in "[a-z \n]{0,40}") {
            prop_assert_eq!(records(&text).collect::<Vec<_>>(), text.lines().collect::<Vec<_>>());
        }
    }
}
