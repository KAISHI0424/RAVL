//! T654: `.run` titles live in AVL's 40-byte window (`RTITLE`), counted in
//! bytes. A UTF-8 character that the cut at byte 40 (or at the line's 80
//! columns) splits is dropped with a warning naming the limit and the
//! leftover bytes; never a panic or broken text. Titles of 1 to 40 ASCII
//! bytes are kept whole; Latin-1 files (one byte per character) never get
//! the warning; any title read back is a prefix of the one written.

use proptest::prelude::*;
use volar_io::run::names::RunNames;
use volar_io::run::read::{RunGetReport, RunTables, RunWarningKind, read_run_bytes};

fn read(bytes: &[u8]) -> (RunGetReport, RunTables) {
    let names = RunNames::new(&[]);
    let mut t = RunTables::zeroed(0);
    let r = read_run_bytes(bytes, &names, &mut t);
    (r, t)
}

/// A one-case file whose header title is `title` (after `: `).
fn file(title: &str) -> Vec<u8> {
    format!(" Run case  1: {title}\n alpha -> alpha = 1.0\n").into_bytes()
}

fn title_of(t: &RunTables) -> String {
    t.titles[0].clone().unwrap()
}

#[test]
fn a_character_straddling_byte_40() {
    // The title window starts right after the colon, so the blank after it
    // is byte 1 and the title text starts at byte 2.
    for ch in ['é', '€', '😀'] {
        let n = ch.len_utf8();
        for split in 1..n {
            // `pad` ASCII bytes, then `ch` with `split` of its bytes inside
            // the window: 1 + pad + split = 40.
            let pad = 39 - split;
            let title = format!("{}{ch}tail", "A".repeat(pad));
            let (r, t) = read(&file(&title));
            assert_eq!(r.error, None);
            assert_eq!(title_of(&t), "A".repeat(pad), "{ch} split {split}");
            let w: Vec<String> = r.warnings.iter().map(|w| w.text()).collect();
            let bytes = if split == 1 { "byte" } else { "bytes" };
            assert_eq!(
                w,
                [format!(
                    "line 1: the run case title is cut inside a character at the end of \
                     AVL's title's 40 bytes; VOLAR drops the character's {split} leftover {bytes}"
                )],
                "{ch} split {split}"
            );
            assert_eq!(
                r.warnings[0].kind,
                RunWarningKind::TitleCut {
                    dropped: split,
                    limit: 40
                }
            );
        }
        // The whole character inside the window: kept, no warning.
        let title = format!("{}{ch}tail", "A".repeat(39 - n));
        let (r, t) = read(&file(&title));
        assert!(r.warnings.is_empty(), "{ch}: {:?}", r.warnings);
        assert_eq!(title_of(&t), format!("{}{ch}", "A".repeat(39 - n)));
    }
}

/// A header placed so that the line's 80 columns, not the title's 40
/// bytes, cut the character.
#[test]
fn a_character_straddling_column_80() {
    // The colon at column 60, the blank after it at 61, so the title text
    // has columns 62-80 (19 bytes): 17 'B', then '€' at columns 79-81.
    let head = format!("{} 1:", " ".repeat(57));
    assert_eq!(head.len(), 60);
    let title = format!("{}€x", "B".repeat(17));
    let line = format!("{head} {title}\n alpha -> alpha = 1.0\n");
    let (r, t) = read(line.as_bytes());
    assert_eq!(title_of(&t), "B".repeat(17));
    let kinds: Vec<RunWarningKind> = r.warnings.iter().map(|w| w.kind.clone()).collect();
    assert_eq!(
        kinds,
        [
            RunWarningKind::PastColumn80,
            RunWarningKind::TitleCut {
                dropped: 2,
                limit: 80
            }
        ]
    );
    assert_eq!(
        r.warnings[1].text(),
        "line 1: the run case title is cut inside a character at the end of AVL's line's \
         80 columns; VOLAR drops the character's 2 leftover bytes"
    );
}

#[test]
fn ascii_titles_of_every_length() {
    for len in 0..=45 {
        let title: String = (0..len)
            .map(|i| char::from(b'a' + (i % 26) as u8))
            .collect();
        let (r, t) = read(&file(&title));
        assert!(r.warnings.is_empty(), "{len}: {:?}", r.warnings);
        // The blank after the colon takes byte 1 of 40.
        let kept = &title[..len.min(39)];
        assert_eq!(title_of(&t), kept, "{len}");
    }
}

#[test]
fn latin1_files_count_one_byte_per_character() {
    // 'é' as one Latin-1 byte: 39 of them fill the window after the blank.
    let mut bytes = b" Run case  1: ".to_vec();
    bytes.extend_from_slice(&[0xe9; 45]);
    bytes.extend_from_slice(b"\n alpha -> alpha = 1.0\n");
    let (r, t) = read(&bytes);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(title_of(&t), "é".repeat(39));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// Random UTF-8 titles: no panic, the title read back is a prefix of the
    /// one written (blanks at the ends aside) of at most 39 bytes, and a
    /// warning comes exactly when a character was split, with the number of
    /// bytes dropped.
    #[test]
    fn random_utf8_titles(title in "[^\\n\\r:]{0,30}") {
        let (r, t) = read(&file(&title));
        prop_assert_eq!(r.error.clone(), None);
        let got = title_of(&t);
        let written = title.trim_matches(' ');
        prop_assert!(got.len() <= 39);
        prop_assert!(written.starts_with(&got), "{:?} vs {:?}", got, written);
        // What AVL's window holds: the first 39 bytes of the title text.
        let window = &title.as_bytes()[..title.len().min(39)];
        let whole = std::str::from_utf8(window).map_or_else(|e| e.valid_up_to(), |s| s.len());
        let split = window.len() - whole;
        let cut: Vec<_> = r
            .warnings
            .iter()
            .filter(|w| matches!(w.kind, RunWarningKind::TitleCut { .. }))
            .collect();
        if split > 0 {
            prop_assert_eq!(cut.len(), 1);
            prop_assert_eq!(
                cut[0].kind.clone(),
                RunWarningKind::TitleCut { dropped: split, limit: 40 }
            );
        } else {
            prop_assert!(cut.is_empty());
        }
    }
}
