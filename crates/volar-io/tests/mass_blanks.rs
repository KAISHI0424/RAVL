//! T229: blanks in `.mass` files as AVL treats them. AVL's `STRIP` removes
//! only the ASCII blank; its numbers are separated by blanks and tabs; any
//! other byte (a Latin-1 NBSP 0xA0, 0x85) is text, so a number touching one
//! makes the line bad. An empty unit name prints as one blank.
//!
//! The files in `tests/data/avl-quirks/mass-blanks/` were loaded with AVL's
//! `MASS` (see `mass-blanks.txt`, which lists AVL's bad lines); each
//! `<name>.summary` holds AVL's printed mass summary, byte for byte.

use volar_io::mass::{parse_mass, parse_mass_bytes, read_mass_file};
use volar_io::text::latin1_bytes;
use volar_testdata::workspace_root;

fn dir() -> std::path::PathBuf {
    workspace_root().join("tests/data/avl-quirks/mass-blanks")
}

fn strip_cr(b: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len());
    for (i, &c) in b.iter().enumerate() {
        if !(c == b'\r' && b.get(i + 1) == Some(&b'\n')) {
            out.push(c);
        }
    }
    out
}

#[test]
fn every_file_reads_and_prints_like_avl() {
    let log = std::fs::read_to_string(dir().with_file_name("mass-blanks.txt")).unwrap();
    let mut n = 0;
    for line in log.lines().filter(|l| !l.starts_with('#')) {
        let mut it = line.trim_end_matches('\r').split(' ');
        let name = it.next().unwrap();
        let avl_bad: Vec<usize> = it.map(|t| t.parse().unwrap()).collect();
        let f = read_mass_file(&dir().join(format!("{name}.mass"))).unwrap();
        let bad: Vec<usize> = f
            .warnings
            .iter()
            .filter(|w| w.message.starts_with("bad data line ignored"))
            .map(|w| w.line)
            .collect();
        assert_eq!(bad, avl_bad, "{name}: {:?}", f.warnings);
        // Every other warning is T651's: a row with only 1 to 3 numbers.
        let others: Vec<String> = f
            .warnings
            .iter()
            .filter(|w| !w.message.starts_with("bad data line ignored"))
            .map(|w| format!("{}: {}", w.line, w.message))
            .collect();
        // b01's tab-separated row is one GETFLT field, so AVL reads its
        // mass only and puts it at the origin, silently.
        let want: &[&str] = if name == "b01_tabs" {
            &["4: only 1 of mass, x, y, z given: the rest are 0, as in AVL"]
        } else {
            &[]
        };
        assert_eq!(others, want, "{name}");
        let ours = latin1_bytes(&f.report([0.0; 3])).unwrap();
        let avl = strip_cr(std::fs::read(dir().join(format!("{name}.summary"))).unwrap());
        assert_eq!(
            String::from_utf8_lossy(&ours),
            String::from_utf8_lossy(&avl),
            "{name}"
        );
        assert_eq!(ours, avl, "{name}");
        n += 1;
    }
    assert_eq!(n, 12);
}

/// Each blank-like character next to a number, as AVL reads it: the ASCII
/// blank and the tab separate numbers; NBSP (0xA0), 0x85, form feed and
/// vertical tab do not, so the row is bad (AVL: b01 to b05, b11, b12).
#[test]
fn which_characters_separate_numbers() {
    for (sep, ok) in [
        (b' ', true),
        (b'\t', true),
        (0xa0, false),
        (0x85, false),
        (0x0c, false),
        (0x0b, false),
    ] {
        for at in ["lead", "between", "trail"] {
            let row: Vec<u8> = match at {
                "lead" => [&[b' ', sep][..], b"1 2 3 4"].concat(),
                "between" => [&b" 1"[..], &[sep], b"2 3 4"].concat(),
                _ => [&b" 1 2 3 4"[..], &[sep]].concat(),
            };
            let f = parse_mass_bytes(&[&row[..], b"\n 5 0 0 0\n"].concat());
            let bad = f
                .warnings
                .iter()
                .any(|w| w.line == 1 && w.message.starts_with("bad data line"));
            assert_eq!(bad, !ok, "{sep:#x} {at}: {:?}", f.warnings);
            assert_eq!(f.items.len(), 1 + usize::from(ok), "{sep:#x} {at}");
        }
    }
}

/// Labels and units lose only ASCII blanks at their ends, as AVL's `STRIP`.
#[test]
fn labels_and_units_strip_only_blanks() {
    for c in ['\u{a0}', '\u{85}', '\t'] {
        let f = parse_mass(&format!("Lunit = 2 m{c}\n 1 0 0 0 ! {c}wing{c} \n"));
        assert_eq!(f.length_unit.unit, format!("m{c}"), "{c:?}");
        assert_eq!(
            f.items[0].label.as_deref(),
            Some(format!("{c}wing{c}").as_str())
        );
    }
    let f = parse_mass(" 1 0 0 0 !    wing   \n 1 0 0 0 !   \n");
    assert_eq!(f.items[0].label.as_deref(), Some("wing"));
    assert_eq!(f.items[1].label, None);
}

/// A unit line with no unit name: AVL prints the name as one blank (NUL =
/// MAX(NUL,1)) and the derived units fall back to AVL's defaults.
#[test]
fn an_empty_unit_prints_as_one_blank() {
    let f = parse_mass("Lunit = 2.0\nMunit = 3.0\n 1 0 0 0\n");
    assert_eq!(
        (f.length_unit.unit.as_str(), f.mass_unit.unit.as_str()),
        ("", "")
    );
    let r = f.report([0.0; 3]);
    let lines: Vec<&str> = r.lines().collect();
    assert!(lines[2].ends_with("  "), "{:?}", lines[2]); // Mass = ... + one blank
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with(" C.G.") && l.ends_with("   "))
    );
    assert!(r.contains("|  Munit-Lunit^2"), "{r}");
}
