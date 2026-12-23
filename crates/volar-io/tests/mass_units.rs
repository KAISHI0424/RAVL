//! T290: the mass summary prints derived unit names as AVL's `UNITSET`
//! stores them, in 32 bytes. The files in `tests/data/avl-quirks/mass-units/`
//! ran through the reference AVL (see `mass-units.txt`); VOLAR's summary
//! equals AVL's byte for byte (Latin-1 files written back as Latin-1).

use proptest::prelude::*;
use volar_io::mass::{MassFile, parse_mass, read_mass_file};
use volar_io::text::latin1_bytes;
use volar_testdata::workspace_root;

fn dir() -> std::path::PathBuf {
    workspace_root().join("tests/data/avl-quirks/mass-units")
}

/// AVL's summary bytes, CRLF read as LF.
fn avl_summary(name: &str) -> Vec<u8> {
    let b = std::fs::read(dir().join(format!("{name}.summary"))).unwrap();
    let mut out = Vec::with_capacity(b.len());
    for (i, &c) in b.iter().enumerate() {
        if !(c == b'\r' && b.get(i + 1) == Some(&b'\n')) {
            out.push(c);
        }
    }
    out
}

fn names() -> Vec<String> {
    let mut n: Vec<String> = std::fs::read_dir(dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|n| n.strip_suffix(".mass").map(str::to_string))
        .collect();
    n.sort();
    n
}

/// The inertia unit name the summary prints.
fn printed_inertia(report: &str) -> &str {
    let line = report.lines().find(|l| l.contains("Iyy -Iyz")).unwrap();
    line.rsplit_once("|  ").unwrap().1
}

#[test]
fn summaries_equal_avls_bytes() {
    let names = names();
    assert_eq!(names.len(), 9);
    let mut cut = 0;
    for name in &names {
        let f: MassFile = read_mass_file(&dir().join(format!("{name}.mass"))).unwrap();
        assert_eq!(f.latin1, name.starts_with('l'), "{name}");
        assert!(f.warnings.is_empty(), "{name}: {:?}", f.warnings);
        let report = f.report([0.0; 3]);
        let bytes = if f.latin1 {
            latin1_bytes(&report).unwrap()
        } else {
            report.clone().into_bytes()
        };
        assert_eq!(
            String::from_utf8_lossy(&bytes),
            String::from_utf8_lossy(&avl_summary(name)),
            "{name}"
        );
        assert_eq!(bytes, avl_summary(name), "{name}");
        let whole = f.derived_units().inertia.unit;
        cut += usize::from(printed_inertia(&report) != whole);
    }
    // n33 to n36 and l01 are cut; the others fit.
    assert_eq!(cut, 5);
}

#[test]
fn latin1_names_count_one_byte_per_character() {
    // l02: 31 Latin-1 bytes, 57 UTF-8 bytes: AVL keeps it whole.
    let f = read_mass_file(&dir().join("l02_latin1_31.mass")).unwrap();
    let report = f.report([0.0; 3]);
    assert_eq!(printed_inertia(&report).chars().count(), 31);
    // The same text read as UTF-8 counts its UTF-8 bytes: "kg-" and 14
    // two-byte characters fit, the 15th crosses byte 32 and is dropped.
    let utf8 = parse_mass(&format!(
        "Lunit = 1.0 {}\nMunit = 1.0 kg\n1 0 0 0\n",
        f.length_unit.unit
    ));
    assert!(!utf8.latin1);
    let report = utf8.report([0.0; 3]);
    assert_eq!(
        printed_inertia(&report),
        format!("kg-{}", "\u{e9}".repeat(14))
    );
}

proptest! {
    /// Whatever the unit names, the printed inertia unit is at most 32
    /// bytes, starts the whole derived name, and is whole when that fits.
    #[test]
    fn printed_inertia_name_is_at_most_32_bytes(
        l in "[A-Za-z\u{e9}\u{20ac}/^.]{1,30}",
        m in "[A-Za-z\u{e9}\u{20ac}/^.]{1,30}",
    ) {
        let f = parse_mass(&format!("Lunit = 1 {l}\nMunit = 1 {m}\n1 0 0 0\n"));
        let report = f.report([0.0; 3]);
        let printed = printed_inertia(&report);
        let whole = f.derived_units().inertia.unit;
        prop_assert!(printed.len() <= 32);
        prop_assert!(whole.starts_with(printed));
        if whole.len() <= 32 {
            prop_assert_eq!(printed, whole.as_str());
        } else {
            // Only a character the cut falls inside is left out.
            prop_assert!(whole.len() > 32 && printed.len() > 28);
        }
    }
}
