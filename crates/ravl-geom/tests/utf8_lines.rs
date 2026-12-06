//! T278: AVL's line (256) and number-column (120, 128) limits count bytes,
//! in UTF-8 files too. Every `utf8-lines` scenario file was loaded by the
//! reference AVL (log `utf8-lines.txt`): numbers pushed past byte 120 of a
//! `CONTROL` or `DESIGN` line by 2-byte characters in its name (still inside
//! 120 characters) are not read, a character split at byte 120 inside a
//! number makes AVL stop, a closing quote past byte 256 is a bad quote, and
//! a Latin-1 copy (one byte per character) reads what the characters say.
//!
//! RAVL's counts, refusals and bad-quote lines equal AVL's here; the control
//! data (probe `control_input`, w01, w02, w07) and design sensitivities
//! (probe `encalc_input`, w03) are compared in `control_port` and
//! `normals_port`. No file gets the old non-ASCII warning.

use proptest::prelude::*;
use ravl_geom::input::load_avl_bytes;
use ravl_io::lexer::{LINE_LENGTH, avl_cut, significant_lines, significant_lines_in};
use ravl_testdata::workspace_root;

fn dir() -> std::path::PathBuf {
    workspace_root().join("tests/data/avl-quirks/utf8-lines")
}

#[test]
fn counts_refusals_and_quotes_like_avl() {
    let root = workspace_root().join("tests/data/avl-quirks");
    let log = std::fs::read_to_string(root.join("utf8-lines.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut names: Vec<String> = std::fs::read_dir(dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "avl"))
        .map(|p| p.file_stem().unwrap().to_str().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(names.len(), 7);
    let (mut stops, mut loaded, mut quotes) = (0, 0, 0);
    for name in &names {
        let field = |key: &str| {
            log.lines()
                .find_map(|l| l.strip_prefix(&format!("{name} {key} ")))
        };
        let bytes = std::fs::read(dir().join(format!("{name}.avl"))).unwrap();
        let got = load_avl_bytes(&bytes, &dir());
        if let Some(msg) = log
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{name} say ")))
        {
            assert!(msg.starts_with("*** Bad control data line:"), "{msg}");
            let e = got.expect_err(name);
            // The number field holding the split character, at its byte
            // column (AVL's; character column 112: see task T286).
            assert_eq!((e.line, e.column), (14, 119), "{name}");
            assert_eq!(e.message, "expected a number, found '2\u{e9}'");
            stops += 1;
            continue;
        }
        let file = got.unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let count = |k: &str| field(k).unwrap().parse::<usize>().unwrap();
        assert_eq!(file.control_names().len(), count("controls"), "{name}");
        assert_eq!(file.design_names().len(), count("designs"), "{name}");
        let bad_quotes: Vec<usize> = file
            .warnings
            .iter()
            .filter(|w| w.message.starts_with("bad quotes in file name"))
            .map(|w| w.line)
            .collect();
        let want: Vec<usize> = field("quotes")
            .map(|q| q.parse().unwrap())
            .into_iter()
            .collect();
        assert_eq!(bad_quotes, want, "{name}");
        quotes += want.len();
        assert!(
            !file
                .warnings
                .iter()
                .any(|w| w.message.contains("non-ASCII")),
            "{name}: {:?}",
            file.warnings
        );
        loaded += 1;
    }
    assert_eq!((stops, loaded, quotes), (1, 6, 1));
}

#[test]
fn values_read_up_to_byte_120() {
    let read = |n: &str| {
        let bytes = std::fs::read(dir().join(n)).unwrap();
        load_avl_bytes(&bytes, &dir()).unwrap()
    };
    // w01: the gain (bytes 102-104) is read, the hinge (bytes 122-124) is not.
    let f = read("w01_xhinge_past_byte_120.avl");
    let c = &f.surfaces[0].sections[0].controls[0];
    assert_eq!((c.gain, c.x_hinge, c.sgn_dup), (1.5, 0.0, 1.0));
    assert!(f.warnings.is_empty(), "{:?}", f.warnings);
    // w02: everything but SgnDup (bytes 122-123), which keeps its default.
    let c = &read("w02_sgndup_past_byte_120.avl").surfaces[0].sections[0].controls[0];
    assert_eq!((c.gain, c.x_hinge, c.sgn_dup), (2.0, 0.7, 1.0));
    // w03: the first section's weight is past byte 120 (default 1).
    let f = read("w03_weight_past_byte_120.avl");
    let w: Vec<f64> = f.surfaces[0]
        .sections
        .iter()
        .map(|s| s.designs[0].weight)
        .collect();
    assert_eq!(w, [1.0, -2.0]);
    // w07, Latin-1: one byte per character, so the hinge is inside 120.
    let f = read("w07_latin1_xhinge_inside.avl");
    let c = &f.surfaces[0].sections[0].controls[0];
    assert_eq!((c.gain, c.x_hinge), (1.5, 0.6));
    assert!(f.warnings.is_empty(), "{:?}", f.warnings);
}

#[test]
fn split_line_warning_text() {
    let read = |n: &str| {
        let bytes = std::fs::read(dir().join(n)).unwrap();
        load_avl_bytes(&bytes, &dir()).unwrap()
    };
    let f = read("w06_split_at_byte_256_comment.avl");
    let w: Vec<(usize, &str)> = f
        .warnings
        .iter()
        .map(|w| (w.line, w.message.as_str()))
        .collect();
    assert_eq!(
        w,
        [(
            12,
            "the line is longer than 256 bytes; AVL cuts it inside '\u{e9}' (keeping 1 of its \
             2 UTF-8 bytes, which are not text); RAVL drops that character"
        )]
    );
    // w05: the bad quote and the split, both on line 14.
    let f = read("w05_quote_past_byte_256.avl");
    let lines: Vec<usize> = f.warnings.iter().map(|w| w.line).collect();
    assert_eq!(lines, [14, 14]);
    assert!(
        f.warnings
            .iter()
            .any(|w| w.message.starts_with("the line is longer than 256 bytes"))
    );
}

#[test]
fn avl_cut_examples() {
    assert_eq!(avl_cut("abc", 2, false), (2, None));
    assert_eq!(avl_cut("abc", 3, false), (3, None));
    assert_eq!(avl_cut("a\u{e9}b", 2, false), (1, Some(('\u{e9}', 1, 2))));
    assert_eq!(avl_cut("a\u{e9}b", 3, false), (3, None));
    assert_eq!(avl_cut("a\u{e9}b", 2, true), (3, None));
    assert_eq!(
        avl_cut("\u{20ac}x", 1, false),
        (0, Some(('\u{20ac}', 1, 3)))
    );
    assert_eq!(
        avl_cut("\u{20ac}x", 2, false),
        (0, Some(('\u{20ac}', 2, 3)))
    );
    assert_eq!(avl_cut("", 5, false), (0, None));
}

proptest! {
    /// The UTF-8 cut keeps whole characters, at most 256 bytes, and drops
    /// fewer bytes than the character it splits; ASCII lines are cut as
    /// before; Latin-1 cuts at 256 characters.
    #[test]
    fn lines_cut_at_avl_bytes(
        head in "[a-z]{1,4}",
        chars in prop::collection::vec(prop::sample::select(vec!['a', ' ', '\u{e9}', '\u{20ac}', '\u{1f600}']), 200..320),
    ) {
        let line: String = head.chars().chain(chars).collect();
        let src = format!("{line}\n");
        let got: Vec<_> = significant_lines_in(&src, false).collect();
        let (cut, split) = avl_cut(&line, LINE_LENGTH, false);
        prop_assert!(cut <= LINE_LENGTH);
        prop_assert!(line.is_char_boundary(cut));
        match split {
            Some((c, k, w)) => {
                prop_assert_eq!(cut + k, LINE_LENGTH);
                prop_assert!(k < w && w == c.len_utf8());
                prop_assert!(line[cut..].starts_with(c));
            }
            None => prop_assert!(cut == line.len() || cut == LINE_LENGTH),
        }
        // The line's text is within the kept part.
        prop_assert_eq!(got.len(), 1);
        let kept = &line[..cut];
        prop_assert!(kept.trim_start_matches(' ').starts_with(got[0].full));
        let latin: Vec<_> = significant_lines_in(&src, true).collect();
        let by_chars: Vec<_> = significant_lines(&src).collect();
        prop_assert_eq!(&latin, &by_chars);
        prop_assert!(latin[0].full.chars().count() <= LINE_LENGTH);
        if line.is_ascii() {
            prop_assert_eq!(&got, &by_chars);
        }
    }
}
