//! T227: the same text written as Latin-1 bytes and as UTF-8 parses to the
//! same file (T196), but for the names: AVL counts bytes, and since T274
//! VOLAR does too, so each copy's names are cut at its own bytes (40 for a
//! surface or body, 80 for the title, 16 for a control). The Latin-1 names
//! round-trip through `latin1_bytes` to the bytes written; the UTF-8 names
//! are the UTF-8 bytes cut the same way, less a character the cut splits.
//! Warnings differ only in the UTF-8 copy's non-ASCII warning and in the
//! cut warnings.

use proptest::prelude::*;
use volar_io::avl::{AvlFile, parse_avl_bytes_in_checking};
use volar_io::text::{decode, latin1_bytes};

/// Printable Latin-1: ASCII 0x21..=0x7E except `!` (an inline `!` ends
/// AVL's line, which the parser copies and other tests check) and 0xA0..=0xFF
/// (NBSP included: AVL and VOLAR only treat the ASCII blank as one), plus
/// blanks where `blank`. No control bytes.
fn text(blank: bool, len: std::ops::Range<usize>) -> impl Strategy<Value = String> {
    let ch = prop_oneof![
        3 => (0x21u8..=0x7e).prop_filter("not !", |b| *b != b'!').prop_map(char::from),
        2 => (0xa0u8..=0xff).prop_map(char::from),
        1 => Just(if blank { ' ' } else { 'x' }),
    ];
    proptest::collection::vec(ch, len).prop_map(|v| v.into_iter().collect())
}

/// A name or title: starts with a letter (a line starting with `#` or `!`
/// is a comment, and a blank one is not a name).
fn name(len: std::ops::Range<usize>) -> impl Strategy<Value = String> {
    (prop::char::range('A', 'Z'), text(true, len)).prop_map(|(c, t)| format!("{c}{t}"))
}

fn file(title: &str, comment: &str, surface: &str, control: &str, body: &str) -> String {
    format!(
        "{title}\n0.0\n0 0 0\n1 1 1\n0 0 0\n# {comment}\nSURFACE\n{surface}\n4 1 4 1\n\
         SECTION\n0 0 0 1 0\nCONTROL\n{control} 1 0.5 0 0 0 1\nSECTION\n0 1 0 1 0\n\
         BODY\n{body}\n10 1\n"
    )
}

/// What VOLAR keeps of the UTF-8 `name` in a `CHARACTER*n` variable: the
/// longest start of at most `n` bytes ending on a character, trailing blanks
/// removed.
fn utf8_cut(name: &str, n: usize) -> &str {
    let mut k = name.len().min(n);
    while !name.is_char_boundary(k) {
        k -= 1;
    }
    name[..k].trim_end_matches(' ')
}

fn bytes_of(s: &str) -> Vec<u8> {
    latin1_bytes(s).unwrap()
}

/// The file with every name and name's bytes blanked.
fn unnamed(f: &AvlFile) -> AvlFile {
    let mut f = f.clone();
    f.header.title.clear();
    f.warnings.clear();
    for s in &mut f.surfaces {
        s.name.clear();
        for c in s.sections.iter_mut().flat_map(|s| &mut s.controls) {
            c.name.clear();
            c.name_bytes.clear();
        }
    }
    for b in &mut f.bodies {
        b.name.clear();
    }
    for b in &mut f.dropped_bodies {
        b.name.clear();
    }
    f
}

fn parse(bytes: &[u8]) -> AvlFile {
    parse_avl_bytes_in_checking(bytes, std::path::Path::new("."), |_| Ok(())).unwrap()
}

fn is_non_ascii_warning(w: &volar_io::Warning) -> bool {
    w.message.starts_with("non-ASCII text")
}

/// The first `n` bytes of `b`, trailing blanks removed, as AVL keeps a
/// CHARACTER*n name.
fn cut(b: &[u8], n: usize) -> Vec<u8> {
    let mut v = b[..b.len().min(n)].to_vec();
    while v.last() == Some(&b' ') {
        v.pop();
    }
    v
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn latin1_and_utf8_copies_parse_alike(
        title in name(0..100),
        comment in text(true, 0..60),
        surface in name(0..55),
        control in (prop::char::range('a', 'z'), text(false, 0..20))
            .prop_map(|(c, t)| format!("{c}{t}")),
        body in name(0..55),
    ) {
        let src = file(&title, &comment, &surface, &control, &body);
        let latin1 = latin1_bytes(&src).unwrap();
        let utf8 = src.as_bytes();
        let ascii = src.is_ascii();
        // Latin-1 bytes of non-ASCII text are read as Latin-1, unless they
        // happen to be valid UTF-8 (then they are UTF-8, as for any file).
        let d = decode(&latin1);
        prop_assume!(ascii || d.latin1);
        prop_assert_eq!(d.text.as_ref(), src.as_str());

        let a = parse(&latin1);
        let b = parse(utf8);
        // The UTF-8 names are the UTF-8 bytes cut at AVL's byte counts, a
        // split character dropped (with the blanks before it).
        prop_assert_eq!(b.header.title.as_str(), utf8_cut(&title, 80));
        prop_assert_eq!(b.surfaces[0].name.as_str(), utf8_cut(&surface, 40));
        prop_assert_eq!(b.bodies[0].name.as_str(), utf8_cut(&body, 40));
        prop_assert_eq!(
            b.surfaces[0].sections[0].controls[0].name.as_str(),
            utf8_cut(&control, 16)
        );
        prop_assert_eq!(&b.surfaces[0].sections[0].controls[0].name_bytes, &control.as_bytes().to_vec());
        prop_assert_eq!(&a.surfaces[0].sections[0].controls[0].name_bytes, &bytes_of(&control));
        // Same model, names aside.
        prop_assert_eq!(&unnamed(&a), &unnamed(&b));
        // Same warnings, except the cut warnings (which name what is kept).
        // Neither copy has a non-ASCII warning (T278).
        prop_assert!(!a.warnings.iter().any(is_non_ascii_warning));
        let rest = |f: &AvlFile| -> Vec<usize> {
            f.warnings
                .iter()
                .filter(|w| !is_non_ascii_warning(w) && !w.message.contains("is longer than"))
                .map(|w| w.line)
                .collect()
        };
        prop_assert_eq!(rest(&a), rest(&b));
        prop_assert!(!b.warnings.iter().any(is_non_ascii_warning));
        // A cut warning on each line where a name loses text.
        let cuts = |f: &AvlFile| -> Vec<usize> {
            f.warnings.iter().filter(|w| w.message.contains("is longer than")).map(|w| w.line).collect()
        };
        let lost = |kept: &str, written: &str| !written[kept.len()..].trim_matches(' ').is_empty();
        let want = |f: &AvlFile, title_kept: &str| -> Vec<usize> {
            let mut v = Vec::new();
            if lost(title_kept, &title) { v.push(1); }
            if lost(&f.surfaces[0].name, &surface) { v.push(8); }
            if lost(&f.surfaces[0].sections[0].controls[0].name, &control) { v.push(13); }
            if lost(&f.bodies[0].name, &body) { v.push(17); }
            v
        };
        prop_assert_eq!(cuts(&b), want(&b, &b.header.title));
        prop_assert_eq!(cuts(&a), want(&a, &a.header.title));

        // The Latin-1 names are AVL's bytes, cut where AVL cuts them.
        let bytes = |s: &str| latin1_bytes(s).unwrap();
        prop_assert_eq!(bytes(&a.header.title), cut(&bytes(&title), 80));
        prop_assert_eq!(bytes(&a.surfaces[0].name), cut(&bytes(&surface), 40));
        prop_assert_eq!(bytes(&a.bodies[0].name), cut(&bytes(&body), 40));
        prop_assert_eq!(
            bytes(&a.surfaces[0].sections[0].controls[0].name),
            cut(&bytes(&control), 16)
        );
    }
}
