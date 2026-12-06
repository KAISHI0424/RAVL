//! T287: `.mass` files in UTF-8 are cut at AVL's byte limits: the 256-byte
//! `LINE`, the 128 bytes `GETFLT` reads of a row, bytes 2 to 80 of `*` and
//! `+` lines, and the 32-byte unit names.
//!
//! The files in `tests/data/avl-quirks/utf8-mass/` were run through the
//! reference AVL (see `utf8-mass.txt`): each `<m>.summary` holds the mass
//! summary AVL printed, byte for byte, and the log lists the lines AVL
//! called bad. Where a limit falls inside a character AVL prints its first
//! bytes; RAVL drops that character (with a warning), so those bytes are
//! the only difference allowed. The inertia unit, cut at 32 bytes as AVL's
//! UNITSET cuts it (T290), is equal too, except after a mass unit name cut
//! inside a character: AVL's inertia name then holds those partial bytes
//! too, and RAVL's, built without them, may go on past them (up to 32
//! bytes); it must start with AVL's.

use ravl_io::mass::{MassFile, read_mass_file};
use ravl_testdata::workspace_root;

fn dir() -> std::path::PathBuf {
    workspace_root().join("tests/data/avl-quirks/utf8-mass")
}

/// (file, AVL's bad lines), from the log.
fn runs() -> Vec<(String, Vec<usize>)> {
    let log = std::fs::read_to_string(workspace_root().join("tests/data/avl-quirks/utf8-mass.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    log.lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let (name, bad) = l.split_once(": bad lines ").unwrap();
            let bad = if bad == "-" {
                Vec::new()
            } else {
                bad.split(' ').map(|n| n.parse().unwrap()).collect()
            };
            (name.to_string(), bad)
        })
        .collect()
}

fn mass(name: &str) -> MassFile {
    read_mass_file(&dir().join(format!("{name}.mass"))).unwrap()
}

/// AVL's summary lines as bytes, CRLF read as LF.
fn avl_summary(name: &str) -> Vec<Vec<u8>> {
    let b = std::fs::read(dir().join(format!("{name}.summary"))).unwrap();
    let mut out = Vec::with_capacity(b.len());
    for (i, &c) in b.iter().enumerate() {
        if !(c == b'\r' && b.get(i + 1) == Some(&b'\n')) {
            out.push(c);
        }
    }
    out.split(|&c| c == b'\n').map(<[u8]>::to_vec).collect()
}

/// `bytes` with every partial UTF-8 character left out (the bytes AVL keeps
/// of a character its limit falls inside), and how many bytes that was.
fn without_partial(bytes: &[u8]) -> (String, usize) {
    let lossy = String::from_utf8_lossy(bytes);
    let text: String = lossy.chars().filter(|&c| c != '\u{fffd}').collect();
    let dropped = bytes.len() - text.len();
    (text, dropped)
}

/// The line of a file's `Munit` parameter line.
fn munit_line(name: &str) -> usize {
    let text = std::fs::read(dir().join(format!("{name}.mass"))).unwrap();
    let text = String::from_utf8(text).unwrap();
    text.lines()
        .position(|l| l.starts_with("Munit"))
        .map_or(0, |i| i + 1)
}

fn splits(f: &MassFile) -> usize {
    f.warnings
        .iter()
        .filter(|w| w.message.contains("AVL cuts it inside"))
        .count()
}

#[test]
fn every_file_ran_through_avl() {
    let names: Vec<String> = runs().into_iter().map(|r| r.0).collect();
    let mut files: Vec<String> = std::fs::read_dir(dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|n| n.strip_suffix(".mass").map(str::to_string))
        .collect();
    files.sort();
    assert_eq!(names, files);
    assert_eq!(names.len(), 11);
    for n in &names {
        let bytes = std::fs::read(dir().join(format!("{n}.mass"))).unwrap();
        assert!(
            std::str::from_utf8(&bytes).is_ok() && !bytes.is_ascii(),
            "{n}"
        );
    }
}

#[test]
fn bad_lines_equal_avls() {
    for (name, bad) in runs() {
        let f = mass(&name);
        let got: Vec<usize> = f
            .warnings
            .iter()
            .filter(|w| w.message.starts_with("bad data line ignored"))
            .map(|w| w.line)
            .collect();
        assert_eq!(got, bad, "{name}");
        // The T168 non-ASCII warning is retired for `.mass` files.
        assert!(
            f.warnings
                .iter()
                .all(|w| !w.message.starts_with("non-ASCII text")),
            "{name}: {:?}",
            f.warnings
        );
    }
}

#[test]
fn summaries_equal_avls_bytes_but_partial_characters() {
    // (file, characters AVL cut inside, as warned).
    let expect_splits = [
        ("v02_unit_split", 1),
        ("v03_unit_exact", 1),
        ("v06_unit_split_256", 1),
        ("v09_unit_split_wide", 2),
        ("v10_unit_split_blanks", 1),
    ];
    let mut whole_inertia = 0;
    for (name, _) in runs() {
        let f = mass(&name);
        let want_splits = expect_splits
            .iter()
            .find(|e| e.0 == name)
            .map_or(0, |e| e.1);
        assert_eq!(splits(&f), want_splits, "{name}: {:?}", f.warnings);
        // c02_ascii.avl's reference point is the origin.
        let report = f.report([0.0; 3]);
        let got: Vec<&str> = report.split('\n').collect();
        let avl = avl_summary(&name);
        assert_eq!(got.len(), avl.len(), "{name}");
        let mut partial_lines = 0;
        for (g, a) in got.iter().zip(&avl) {
            let (want, dropped) = without_partial(a);
            partial_lines += usize::from(dropped > 0);
            if let Some((head, unit)) = want.rsplit_once("|  ")
                && want.contains("Iyy -Iyz")
            {
                // The inertia unit: AVL's UNCHI, cut at 32 bytes.
                let (g_head, g_unit) = g.rsplit_once("|  ").unwrap();
                assert_eq!(g_head, head, "{name}");
                assert!(g_unit.len() <= 32, "{name}: {g_unit:?}");
                let mass_unit_split = f.warnings.iter().any(|w| {
                    w.line == munit_line(&name) && w.message.contains("AVL cuts it inside")
                });
                if mass_unit_split {
                    assert!(g_unit.starts_with(unit), "{name}: {g_unit:?} vs {unit:?}");
                    assert_ne!(g_unit, unit, "{name}");
                } else {
                    assert_eq!(g_unit, unit, "{name}");
                    whole_inertia += 1;
                }
            } else {
                assert_eq!(*g, want, "{name}");
            }
        }
        // Each split character shows up as partial bytes in AVL's summary
        // (unless only in the inertia name).
        assert_eq!(partial_lines > 0, want_splits > 0, "{name}");
    }
    assert_eq!(whole_inertia, 9);
}

#[test]
fn byte_limits_change_the_numbers_as_in_avl() {
    // v04: the '=' lies past byte 256, so the line is a row, not g = 7.
    let f = mass("v04_equals_past_256");
    assert_eq!(f.gravity.value, 1.0);
    assert_eq!(f.items.len(), 3);
    assert_eq!((f.items[2].mass, f.items[2].xyz), (1.0, [2.0, 3.0, 0.0]));
    // v05: AVL reads "123" of "12345"; nothing is left for the unit name.
    let f = mass("v05_number_cut");
    assert_eq!((f.mass_unit.value, f.mass_unit.unit.as_str()), (123.0, ""));
    // v06: Lunit = 2.0, the unit "m" before the split character.
    let f = mass("v06_unit_split_256");
    assert_eq!(
        (f.length_unit.value, f.length_unit.unit.as_str()),
        (2.0, "m")
    );
    // v08: the first factor line is bad, the second reads 3 (its character
    // lies past column 80).
    let f = mass("v08_factor_split");
    let masses: Vec<f64> = f.items.iter().map(|i| i.mass).collect();
    assert_eq!(
        masses,
        [1.5, 0.8, 4.5, 2.4000000000000004, 4.5, 2.4000000000000004]
    );
    // v10: the blanks before the dropped character stay in the name.
    let f = mass("v10_unit_split_blanks");
    assert_eq!(f.length_unit.unit, format!("m{}", " ".repeat(30)));
    // v03: exactly 32 bytes is kept whole.
    let f = mass("v03_unit_exact");
    assert_eq!(f.length_unit.unit, "\u{b5}".repeat(16));
    assert_eq!(f.mass_unit.unit, "k".repeat(31));
}

proptest::proptest! {
    /// Any unit name (no blanks) is cut at AVL's 32 bytes: RAVL keeps the
    /// characters that fit whole, and warns exactly when the cut falls
    /// inside a character, which it drops.
    #[test]
    fn unit_names_keep_what_fits_in_32_bytes(unit in "[^ \\r\\n=]{1,40}") {
        let f = ravl_io::mass::parse_mass(&format!("Munit = 3 {unit}\n"));
        let mut used = 0;
        let kept: String = unit
            .chars()
            .take_while(|c| {
                used += c.len_utf8();
                used <= 32
            })
            .collect();
        let split = unit.len() > kept.len() && kept.len() < 32;
        proptest::prop_assert_eq!(f.mass_unit.value, 3.0);
        proptest::prop_assert_eq!(&f.mass_unit.unit, kept.trim_end_matches(' '));
        proptest::prop_assert!(f.mass_unit.unit.len() <= 32);
        proptest::prop_assert_eq!(splits(&f), usize::from(split), "{:?}", f.warnings);
        proptest::prop_assert!(f.warnings.len() == usize::from(split));
    }
}
