//! T274: names cut where AVL cuts them. AVL stores the title in 80 bytes,
//! surface and body names in 40 and control and design names in 16, and
//! counts bytes: the UTF-8 bytes of a UTF-8 file, one byte per character of
//! a file VOLAR reads as Latin-1. A UTF-8 character the cut splits keeps its
//! first bytes in AVL (not text); VOLAR drops it whole, with a warning.
//!
//! The probe `names_input` prints, as hex, the names AVL's own INPUT stored
//! for each `utf8-names` scenario file (one process per file); every name
//! VOLAR keeps is compared with them byte for byte, and so are the numbers
//! of control and design variables, which AVL matches on bytes too.

use proptest::prelude::*;
use volar_io::avl::{AvlFile, Design, parse_avl_bytes_in_checking};
use volar_io::text::{decode, latin1_bytes};
use volar_testdata::workspace_root;

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// What VOLAR keeps of a name AVL stored as `avl`: the same bytes, less an
/// incomplete UTF-8 character at the end (and the blanks before it).
fn volar_view(avl: &[u8], latin1: bool) -> Vec<u8> {
    if latin1 {
        return avl.to_vec();
    }
    match std::str::from_utf8(avl) {
        Ok(_) => avl.to_vec(),
        Err(e) => {
            assert!(e.error_len().is_none(), "only the end may be cut: {avl:x?}");
            let mut v = avl[..e.valid_up_to()].to_vec();
            while v.last() == Some(&b' ') {
                v.pop();
            }
            v
        }
    }
}

/// One file's names as AVL stored them.
#[derive(Default, Debug)]
struct AvlNames {
    file: String,
    counts: [usize; 4],
    title: Vec<u8>,
    surfaces: Vec<Vec<u8>>,
    bodies: Vec<Vec<u8>>,
    controls: Vec<Vec<u8>>,
    designs: Vec<Vec<u8>>,
}

fn probe_files() -> Vec<AvlNames> {
    // INPUT's own messages print the names' raw bytes, so the file is not
    // all UTF-8; the probe's own lines are ASCII (hex).
    let raw = std::fs::read(workspace_root().join("tests/data/probes/names_input.txt")).unwrap();
    let text = String::from_utf8_lossy(&raw);
    let mut out: Vec<AvlNames> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.trim_end_matches('\r').split(' ').collect();
        let hex = |i: usize| unhex(f.get(i).copied().unwrap_or(""));
        match f[0] {
            "FILE" => {
                assert_eq!(f[2], "0", "AVL read {line}");
                out.push(AvlNames {
                    file: f[1].trim_start_matches("utf8-names/").to_string(),
                    counts: [3, 4, 5, 6].map(|i| f[i].parse().unwrap()),
                    ..Default::default()
                });
            }
            "TITLE" => out.last_mut().unwrap().title = hex(1),
            "SURF" => out.last_mut().unwrap().surfaces.push(hex(2)),
            "BODY" => out.last_mut().unwrap().bodies.push(hex(2)),
            "DNAME" => out.last_mut().unwrap().controls.push(hex(2)),
            "GNAME" => out.last_mut().unwrap().designs.push(hex(2)),
            _ => {}
        }
    }
    out
}

fn load(file: &str) -> (bool, AvlFile) {
    let dir = workspace_root().join("tests/data/avl-quirks/utf8-names");
    let bytes = std::fs::read(dir.join(file)).unwrap();
    let latin1 = decode(&bytes).latin1;
    (
        latin1,
        parse_avl_bytes_in_checking(&bytes, &dir, |_| Ok(())).unwrap(),
    )
}

fn bytes(name: &str, latin1: bool) -> Vec<u8> {
    if latin1 {
        latin1_bytes(name).unwrap()
    } else {
        name.as_bytes().to_vec()
    }
}

fn splits(f: &AvlFile) -> Vec<&str> {
    f.warnings
        .iter()
        .filter(|w| w.message.contains("cuts it inside"))
        .map(|w| w.message.as_str())
        .collect()
}

#[test]
fn every_name_avl_stored_is_what_volar_keeps() {
    let files = probe_files();
    assert_eq!(files.len(), 17);
    let mut cut_inside = 0;
    for a in &files {
        let (latin1, f) = load(&a.file);
        assert_eq!(latin1, a.file.starts_with('l'), "{}", a.file);
        let what = &a.file;
        assert_eq!(
            [
                f.surfaces.len(),
                f.bodies.len(),
                f.control_names().len(),
                f.design_names().len()
            ],
            a.counts,
            "{what}"
        );
        let check = |avl: &[u8], name: &str, kind: &str| {
            assert_eq!(
                bytes(name, latin1),
                volar_view(avl, latin1),
                "{what} {kind}"
            );
            usize::from(volar_view(avl, latin1).len() < avl.len())
        };
        let mut cut = check(&a.title, &f.header.title, "title");
        for (avl, s) in a.surfaces.iter().zip(&f.surfaces) {
            cut += check(avl, &s.name, "surface");
        }
        for (avl, b) in a.bodies.iter().zip(&f.bodies) {
            cut += check(avl, &b.name, "body");
        }
        let names = f.control_names();
        for (avl, n) in a.controls.iter().zip(&names) {
            check(avl, n, "control");
        }
        let names = f.design_names();
        for (avl, n) in a.designs.iter().zip(&names) {
            check(avl, n, "design");
        }
        // One warning per cut-inside title, surface or body name.
        let lines_cut_inside: usize = f
            .surfaces
            .iter()
            .flat_map(|s| &s.sections)
            .flat_map(|s| {
                s.controls
                    .iter()
                    .map(|c| &c.name_bytes)
                    .chain(s.designs.iter().map(|d| &d.name_bytes))
            })
            .filter(|b| !latin1 && b.len() > 16 && std::str::from_utf8(&b[..16]).is_err())
            .count();
        assert_eq!(splits(&f).len(), cut + lines_cut_inside, "{what}");
        cut_inside += splits(&f).len();
        // Only cut warnings and the non-ASCII note.
        for w in &f.warnings {
            assert!(
                w.message.contains("is longer than") || w.message.starts_with("non-ASCII"),
                "{what}: {w}"
            );
        }
    }
    assert_eq!(cut_inside, 12);
}

/// The warning names the character, how many of its bytes AVL keeps, and
/// what VOLAR keeps.
#[test]
fn cut_inside_warnings_say_what_avl_keeps() {
    let (_, f) = load("u07_body_3byte_keep2.avl");
    assert_eq!(
        splits(&f),
        [format!(
            "the body name is longer than 40 bytes; AVL cuts it inside '\u{7ffc}' (keeping \
             2 of its 3 UTF-8 bytes, which are not text); VOLAR drops that character and keeps \
             'aa{}'",
            "\u{7ffc}".repeat(12)
        )]
    );
    assert_eq!(
        f.warnings
            .iter()
            .find(|w| w.message.contains("cuts"))
            .unwrap()
            .line,
        18
    );
    let (_, f) = load("u03_title_4byte.avl");
    assert_eq!(
        splits(&f),
        [format!(
            "the title is longer than 80 bytes; AVL cuts it inside '\u{1f600}' (keeping 3 of \
             its 4 UTF-8 bytes, which are not text); VOLAR drops that character and keeps '{}'",
            "a".repeat(77)
        )]
    );
    // A cut after the last byte of a character is an ordinary cut.
    let (_, f) = load("u02_title_fits.avl");
    assert!(f.warnings.iter().all(|w| !w.message.contains("longer")));
    let (_, f) = load("u10_control_16_bytes.avl");
    assert!(splits(&f).is_empty());
    // The blank before a dropped character goes too.
    let (_, f) = load("u15_blank_before_cut.avl");
    assert_eq!(f.surfaces[0].name, "a".repeat(38));
}

/// Control and design numbers follow AVL's byte matching: a 16-byte UTF-8
/// name fills `DNAME` (15 characters, still never matched); a name cut
/// inside a character never matches the shorter name VOLAR keeps; two equal
/// 17-byte design names are two variables.
#[test]
fn variable_matching_counts_bytes() {
    let (_, f) = load("u10_control_16_bytes.avl");
    assert_eq!(f.control_names().len(), 2);
    let (_, f) = load("u12_control_split_then_short.avl");
    let a15 = "a".repeat(15);
    assert_eq!(f.control_names(), [&a15, &a15, &a15]);
    let (_, f) = load("u11_control_short.avl");
    assert_eq!(f.control_names(), ["flap\u{e9}"]);
    let (_, f) = load("a01_design_long_ascii.avl");
    assert_eq!(f.design_names().len(), 2);
    let (_, f) = load("u14_design_prefix.avl");
    assert_eq!(f.design_names(), ["tw\u{e9}ist"]);
}

fn design(name: &[u8]) -> Design {
    Design {
        name: String::from_utf8_lossy(&name[..name.len().min(16)]).into_owned(),
        name_bytes: name.to_vec(),
        weight: 1.0,
    }
}

/// AVL reads past `GNAME(K)` for a name over 16 bytes: a third equal
/// 17-byte name matches the first, whose next slot holds the 17th byte.
#[test]
fn long_design_names_read_the_next_slot() {
    let a17 = design(&[b'a'; 17]);
    let one = [&a17];
    assert_eq!(a17.find_in(&one), None);
    let b = design(b"ab");
    assert_eq!(a17.find_in(&[&a17, &b]), Some(0));
    // GNAME(1) holds only 16 of the 17 bytes: the 17th compared is GNAME(2)'s first.
    assert_eq!(a17.find_in(&[&a17, &design(b"b")]), None);
    assert_eq!(design(b"a").find_in(&[&b]), Some(0));
    assert_eq!(design(b"ab").find_in(&[&design(b"a")]), None);
    assert_eq!(design(b"").find_in(&[]), None);
}

fn name_strategy() -> impl Strategy<Value = String> {
    prop::collection::vec(
        prop_oneof![
            Just('a'),
            Just(' '),
            Just('\u{e9}'),
            Just('\u{7ffc}'),
            Just('\u{1f600}')
        ],
        1..60,
    )
    .prop_map(|v| v.into_iter().collect::<String>())
    .prop_filter("a name has text", |s| !s.trim().is_empty())
}

proptest! {
    /// In a UTF-8 file, the kept surface name is the longest start of the
    /// written name of at most 40 bytes that ends on a character, without
    /// trailing blanks; a warning comes exactly when text is lost.
    #[test]
    fn utf8_surface_name_is_the_longest_whole_start(name in name_strategy()) {
        let written = name.trim_matches(' ');
        let src = format!(
            "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\n{written}\n4 1\nSECTION\n0 0 0 1 0\nSECTION\n0 1 0 1 0\n"
        );
        let dir = workspace_root();
        let f = parse_avl_bytes_in_checking(src.as_bytes(), &dir, |_| Ok(())).unwrap();
        let kept = &f.surfaces[0].name;
        let mut cut = written.len().min(40);
        while !written.is_char_boundary(cut) {
            cut -= 1;
        }
        prop_assert_eq!(kept.as_str(), written[..cut].trim_end_matches(' '));
        let lost = !written[cut..].trim().is_empty();
        let cuts = f.warnings.iter().filter(|w| w.message.contains("is longer than 40 bytes")).count();
        prop_assert_eq!(cuts, usize::from(lost));
        let inside = splits(&f).len();
        prop_assert_eq!(inside, usize::from(cut < written.len().min(40)));
    }

    /// For names of at most 16 bytes, AVL's design lookup is "the first
    /// known name that starts with the new one".
    #[test]
    fn short_design_names_match_by_prefix(
        known in prop::collection::vec("[ab]{1,16}", 0..6),
        new in "[ab]{1,16}",
    ) {
        let known: Vec<Design> = known.iter().map(|k| design(k.as_bytes())).collect();
        let refs: Vec<&Design> = known.iter().collect();
        let want = known.iter().position(|k| k.name.starts_with(&new));
        prop_assert_eq!(design(new.as_bytes()).find_in(&refs), want);
    }
}
