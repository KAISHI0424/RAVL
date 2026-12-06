//! T196: `.avl` text that is not UTF-8. AVL reads bytes, so its 40-column
//! name cut counts bytes; RAVL reads such a file as Latin-1 (one character
//! per byte) and cuts where AVL does. UTF-8 files are read as before, with
//! the non-ASCII warning (their cuts can differ from AVL's).
//!
//! Each file in `tests/data/avl-quirks/latin1/` was loaded in that folder
//! with `printf 'LOAD <name>.avl\nQUIT\n' | reference/build/avl-3.52/bin/avl`;
//! `latin1.txt` records the surface and body names AVL printed, as hex
//! bytes.

use ravl_io::avl::{AvlFile, parse_avl_bytes_in_checking};
use ravl_io::text::{decode, latin1_bytes};
use ravl_testdata::workspace_root;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn load(name: &str) -> (Vec<u8>, AvlFile) {
    let dir = workspace_root().join("tests/data/avl-quirks/latin1");
    let bytes = std::fs::read(dir.join(format!("{name}.avl"))).unwrap();
    let file = parse_avl_bytes_in_checking(&bytes, &dir, |_| Ok(())).unwrap();
    (bytes, file)
}

fn non_ascii_warnings(f: &AvlFile) -> usize {
    f.warnings
        .iter()
        .filter(|w| w.message.starts_with("non-ASCII text"))
        .count()
}

#[test]
fn names_cut_where_avl_cuts_them() {
    let log =
        std::fs::read_to_string(workspace_root().join("tests/data/avl-quirks/latin1.txt")).unwrap();
    let mut checked = 0;
    for line in log.lines().filter(|l| !l.starts_with('#')) {
        let parts: Vec<&str> = line.trim_end_matches('\r').split(' ').collect();
        let [name, kind, avl_hex] = parts[..] else {
            panic!("bad log line {line:?}")
        };
        let (bytes, f) = load(name);
        let latin1 = name.starts_with('l');
        // The l files are not UTF-8, the u files are.
        assert_eq!(decode(&bytes).latin1, latin1, "{name}");
        // Besides that warning, only the cuts of long names and titles.
        for w in &f.warnings {
            assert!(
                w.message.starts_with("non-ASCII text") || w.message.contains("is longer than"),
                "{name}: {w:?}"
            );
        }
        assert_eq!(non_ascii_warnings(&f), usize::from(!latin1), "{name}");
        assert_eq!((f.surfaces.len(), f.bodies.len()), (1, 1), "{name}");
        let got = match kind {
            "surface" => &f.surfaces[0].name,
            "body" => &f.bodies[0].name,
            _ => panic!("bad kind {kind}"),
        };
        let got = if latin1 {
            latin1_bytes(got).unwrap()
        } else {
            got.as_bytes().to_vec()
        };
        let avl = unhex(avl_hex);
        if name == "u02_utf8_name39" && kind == "body" {
            // AVL cuts the UTF-8 'é' after its first byte (40 bytes); RAVL,
            // reading UTF-8 as characters, keeps it whole (40 characters).
            // This is what the non-ASCII warning is for.
            assert_eq!(&got[..40], &avl[..], "{name} {kind}");
            assert_eq!(hex(&got[39..]), "c3a9", "{name} {kind}");
        } else {
            assert_eq!(hex(&got), avl_hex, "{name} {kind}");
        }
        assert!(avl.len() <= 40, "{name} {kind}");
        checked += 1;
    }
    assert_eq!(checked, 14);
}

/// A Latin-1 name is cut at 40 bytes, as AVL cuts it, wherever the high
/// bytes fall; the same name in UTF-8 keeps 40 characters.
#[test]
fn latin1_cut_is_40_bytes_for_any_high_byte_position() {
    let dir = workspace_root().join("tests/data/avl-quirks/latin1");
    for n_high in 0..=45usize {
        for high in [0xa0u8, 0xe9, 0xff] {
            let mut name = vec![b'a'; 45 - n_high];
            name.extend(std::iter::repeat_n(high, n_high));
            let mut src = b"T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\n".to_vec();
            src.extend(&name);
            src.extend(b"\n4 1 4 1\nSECTION\n0 0 0 1 0\nSECTION\n0 1 0 1 0\n");
            let f = parse_avl_bytes_in_checking(&src, &dir, |_| Ok(())).unwrap();
            let got = latin1_bytes(&f.surfaces[0].name).unwrap();
            assert_eq!(got, name[..40], "{n_high} {high:#x}");
            assert_eq!(non_ascii_warnings(&f), 0, "{n_high} {high:#x}");
            // The 45-byte name is cut, and the warning shows AVL's 40 bytes.
            assert_eq!(f.warnings.len(), 1, "{n_high} {high:#x}: {:?}", f.warnings);
            assert!(f.warnings[0].message.contains("is longer than 40"));
            let utf8: String = name.iter().map(|&b| char::from(b)).collect();
            let f = parse_avl_bytes_in_checking(
                &[&src[..30], utf8.as_bytes(), &src[30 + 45..]].concat(),
                &dir,
                |_| Ok(()),
            )
            .unwrap();
            assert_eq!(f.surfaces[0].name.chars().count(), 40, "{n_high} {high:#x}");
            assert_eq!(non_ascii_warnings(&f), usize::from(n_high > 0), "{n_high}");
        }
    }
}

/// UTF-8 bytes give the same file as the text parser.
#[test]
fn utf8_reads_as_before() {
    let dir = workspace_root().join("tests/data/avl-quirks/latin1");
    for name in ["u01_utf8_short", "u02_utf8_name39"] {
        let bytes = std::fs::read(dir.join(format!("{name}.avl"))).unwrap();
        let text = std::str::from_utf8(&bytes).unwrap();
        let by_bytes = parse_avl_bytes_in_checking(&bytes, &dir, |_| Ok(())).unwrap();
        let by_text = ravl_io::avl::parse_avl_in(text, &dir).unwrap();
        assert_eq!(by_bytes, by_text, "{name}");
    }
}
