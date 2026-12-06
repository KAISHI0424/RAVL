//! T227: the same text written as Latin-1 bytes and as UTF-8 parses to the
//! same file (T196). Only the warnings differ: the UTF-8 copy of a file with
//! non-ASCII text gets the non-ASCII warning, the Latin-1 copy never does.
//! Every name round-trips through `latin1_bytes` to the Latin-1 bytes
//! written, cut where AVL cuts them (40 bytes for a surface or body, 80 for
//! the title, 16 for a control).

use proptest::prelude::*;
use ravl_io::avl::{AvlFile, parse_avl_bytes_in_checking};
use ravl_io::text::{decode, latin1_bytes};

/// Printable Latin-1: ASCII 0x21..=0x7E except `!` (an inline `!` ends
/// AVL's line, which the parser copies and other tests check) and 0xA0..=0xFF
/// (NBSP included: AVL and RAVL only treat the ASCII blank as one), plus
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

fn parse(bytes: &[u8]) -> AvlFile {
    parse_avl_bytes_in_checking(bytes, std::path::Path::new("."), |_| Ok(())).unwrap()
}

fn is_non_ascii_warning(w: &ravl_io::Warning) -> bool {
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
        // Same model, warnings aside.
        prop_assert_eq!(&a.header, &b.header);
        prop_assert_eq!(&a.surfaces, &b.surfaces);
        prop_assert_eq!(&a.bodies, &b.bodies);
        // Same warnings, except the UTF-8 copy's non-ASCII warning.
        prop_assert!(!a.warnings.iter().any(is_non_ascii_warning));
        let b_rest: Vec<_> = b.warnings.iter().filter(|w| !is_non_ascii_warning(w)).cloned().collect();
        prop_assert_eq!(&a.warnings, &b_rest);
        prop_assert_eq!(
            b.warnings.iter().filter(|w| is_non_ascii_warning(w)).count(),
            usize::from(!ascii)
        );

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
