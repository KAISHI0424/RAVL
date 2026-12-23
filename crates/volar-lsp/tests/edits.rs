//! T502 property test: any sequence of edits, sent as LSP ranges in UTF-16
//! units, gives the same text as editing the string directly.

use lsp_types::TextDocumentContentChangeEvent;
use proptest::prelude::*;
use volar_lsp::document::{Document, range};

/// Text with every kind of line end and characters of 1 to 4 bytes.
fn text() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        prop_oneof![
            Just("a"),
            Just("SURFACE"),
            Just(" 1.0 "),
            Just("\n"),
            Just("\r\n"),
            Just("\r"),
            Just("é"),
            Just("中"),
            Just("\u{1F600}"),
        ],
        0..30,
    )
    .prop_map(|v| v.concat())
}

/// Snap a byte offset down to a char boundary that does not split "\r\n".
fn boundary(s: &str, mut i: usize) -> usize {
    i = i.min(s.len());
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    let b = s.as_bytes();
    if i > 0 && i < b.len() && b[i - 1] == b'\r' && b[i] == b'\n' {
        i -= 1;
    }
    i
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn random_edits_match_direct_string_edits(
        start in text(),
        edits in proptest::collection::vec((any::<usize>(), any::<usize>(), text()), 1..8),
    ) {
        let mut doc = Document::new(start.clone(), 0);
        let mut expect = start;
        for (k, (a, b, insert)) in edits.into_iter().enumerate() {
            let a = boundary(&expect, a % (expect.len() + 1));
            let b = boundary(&expect, b % (expect.len() + 1));
            let (lo, hi) = (a.min(b), a.max(b));
            let change = TextDocumentContentChangeEvent {
                range: Some(range(&expect, lo, hi)),
                range_length: None,
                text: insert.clone(),
            };
            doc.apply(&[change], k as i32 + 1).unwrap();
            expect.replace_range(lo..hi, &insert);
            prop_assert_eq!(doc.text(), expect.as_str());
            prop_assert_eq!(doc.version(), k as i32 + 1);
        }
    }
}
