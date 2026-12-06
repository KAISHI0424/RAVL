//! T226: `.mass` and coordinate files that are not UTF-8 are read as
//! Latin-1, as AVL reads bytes (like `.avl` files since T196).
//!
//! The files in `tests/data/avl-quirks/latin1-mass/` were run through the
//! reference AVL (see `latin1-mass.txt`): each `<m>.summary` holds the mass
//! summary AVL printed, byte for byte (it prints the unit names as read).

use ravl_io::avl::{parse_avl_in, read_body_shapes};
use ravl_io::coords::{read_body_shape, read_coordinate_file, read_coordinates_bytes};
use ravl_io::mass::{MassFile, parse_mass, read_mass_file};
use ravl_io::text::latin1_bytes;
use ravl_testdata::workspace_root;

fn dir() -> std::path::PathBuf {
    workspace_root().join("tests/data/avl-quirks/latin1-mass")
}

fn mass(name: &str) -> MassFile {
    read_mass_file(&dir().join(format!("{name}.mass"))).unwrap()
}

/// AVL's summary bytes, CRLF read as LF (Git may add CR on Windows).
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

fn non_ascii(f: &MassFile) -> usize {
    f.warnings
        .iter()
        .filter(|w| w.message.starts_with("non-ASCII text"))
        .count()
}

#[test]
fn mass_summaries_equal_avls_bytes() {
    // Reference point of c02_ascii.avl, where AVL read them: the origin.
    for (name, latin1) in [
        ("m01_labels", true),
        ("m02_long_label", true),
        ("a01_labels_ascii", true),
        ("a02_long_label_ascii", true),
        ("u01_labels_utf8", false),
    ] {
        let f = mass(name);
        let report = f.report([0.0; 3]);
        let bytes = if latin1 {
            latin1_bytes(&report).unwrap()
        } else {
            report.into_bytes()
        };
        assert_eq!(
            String::from_utf8_lossy(&bytes),
            String::from_utf8_lossy(&avl_summary(name)),
            "{name}"
        );
        assert_eq!(bytes, avl_summary(name), "{name}");
        // Only the UTF-8 file gets the non-ASCII warning.
        assert_eq!(non_ascii(&f), usize::from(name.starts_with('u')), "{name}");
    }
}

#[test]
fn latin1_mass_reads_like_its_ascii_twin() {
    for (l, a) in [
        ("m01_labels", "a01_labels_ascii"),
        ("m02_long_label", "a02_long_label_ascii"),
    ] {
        let (fl, fa) = (mass(l), mass(a));
        assert_eq!(fl.items.len(), fa.items.len(), "{l}");
        for (x, y) in fl.items.iter().zip(&fa.items) {
            assert_eq!(
                (x.line, x.mass, x.xyz, x.inertia),
                (y.line, y.mass, y.xyz, y.inertia),
                "{l}"
            );
        }
        assert_eq!(fl.gravity, fa.gravity, "{l}");
        assert_eq!(fl.density, fa.density, "{l}");
        assert_eq!(fl.warnings, fa.warnings, "{l}");
        // The labels are the file's own bytes.
        let raw = std::fs::read(dir().join(format!("{l}.mass"))).unwrap();
        for item in &fl.items {
            let line = raw.split(|&b| b == b'\n').nth(item.line - 1).unwrap();
            let bang = line.iter().position(|&b| b == b'!').unwrap();
            let want = line[bang + 1..].trim_ascii();
            assert_eq!(
                latin1_bytes(item.label.as_deref().unwrap()).unwrap(),
                want,
                "{l}:{}",
                item.line
            );
        }
        assert_eq!(
            latin1_bytes(&fl.length_unit.unit).unwrap(),
            b"m\xe8tre",
            "{l}"
        );
    }
    // A comment past column 128 is not data: no warning, as in AVL.
    assert!(mass("m02_long_label").warnings.is_empty());
}

/// Before T226 a `.mass` file that was not UTF-8 could not be read at all.
/// Now every label and unit of Latin-1 characters reads as its UTF-8 copy
/// does, with no non-ASCII warning, and gives the same numbers.
#[test]
fn latin1_mass_text_reads_like_its_utf8_copy() {
    for n in 0..=200usize {
        // Labels and units of every Latin-1 character from 0xA1 up, of
        // growing length, past the 128-column row limit. (NBSP, 0xA0, is
        // trimmed from a label's ends today; T229 makes it AVL's rule.)
        let label: String = (0..n).map(|k| char::from(0xa1 + (k % 95) as u8)).collect();
        let unit: String = (0..(n % 20)).map(|k| char::from(0xc0 + k as u8)).collect();
        let text = format!(
            "# {label}\nLunit = 0.5 m{unit}\nMunit = 2 kg\n 1 2 3 4 5 6 7 ! {label}\n 2 0 0 0 ! x\n"
        );
        let l = ravl_io::mass::parse_mass_bytes(&latin1_bytes(&text).unwrap());
        let u = parse_mass(&text);
        assert_eq!(non_ascii(&l), 0, "{n}");
        assert_eq!(non_ascii(&u), usize::from(n > 0), "{n}");
        assert_eq!(l.items, u.items, "{n}");
        assert_eq!(l.length_unit, u.length_unit, "{n}");
        assert_eq!(l.length_unit.unit, format!("m{unit}"), "{n}");
        assert_eq!(l.items.len(), 2, "{n}");
        assert_eq!(
            l.items[0].label.as_deref(),
            (n > 0).then_some(label.as_str()),
            "{n}"
        );
    }
}

#[test]
fn latin1_coordinate_files_read_like_their_ascii_twins() {
    let d01 = read_coordinate_file(&dir(), "d01_airfoil.dat")
        .unwrap()
        .unwrap();
    let a03 = read_coordinate_file(&dir(), "a03_airfoil_ascii.dat")
        .unwrap()
        .unwrap();
    assert_eq!(d01.points, a03.points);
    assert_eq!((d01.format, d01.reversed), (a03.format, a03.reversed));
    assert!(d01.warnings.is_empty(), "{:?}", d01.warnings);
    let raw = std::fs::read(dir().join("d01_airfoil.dat")).unwrap();
    // The first record, without its CR when Git checked the file out with
    // CR LF line ends (Windows), as the reader splits records.
    let first = raw.split(|&b| b == b'\n').next().unwrap();
    let first = first.strip_suffix(b"\r").unwrap_or(first);
    assert_eq!(latin1_bytes(d01.name.as_deref().unwrap()).unwrap(), first);
    // UTF-8 bytes of the same text: same points, with the warning.
    let text: String = raw.iter().map(|&b| char::from(b)).collect();
    let u = read_coordinates_bytes(text.as_bytes()).unwrap();
    assert_eq!(u.points, d01.points);
    assert_eq!(u.name, d01.name);
    assert_eq!(u.warnings.len(), 1);

    let body = |name: &str| {
        let t = ravl_io::text::read_text(&dir().join(name)).unwrap();
        read_body_shape(&t).unwrap()
    };
    assert_eq!(
        body("d02_body.dat").points,
        body("a04_body_ascii.dat").points
    );
}

/// The two configurations AVL gave identical results for load the same
/// shapes in RAVL.
#[test]
fn latin1_shapes_load_like_ascii_ones() {
    let load = |name: &str| {
        let src = std::fs::read_to_string(dir().join(name)).unwrap();
        let f = parse_avl_in(&src, &dir()).unwrap();
        let shapes = read_body_shapes(&f, &dir());
        (f, shapes)
    };
    let (f1, s1) = load("c01_latin1.avl");
    let (f2, s2) = load("c02_ascii.avl");
    assert!(f1.warnings.is_empty() && f2.warnings.is_empty());
    assert_eq!(s1.len(), 1);
    match (&s1[0], &s2[0]) {
        (ravl_io::avl::BodyShape::Shape(a), ravl_io::avl::BodyShape::Shape(b)) => {
            assert_eq!(a.points, b.points)
        }
        other => panic!("{other:?}"),
    }
    let pts = |f: &ravl_io::avl::AvlFile| {
        f.surfaces[0]
            .sections
            .iter()
            .map(|s| match &s.airfoil.as_ref().unwrap().shape {
                ravl_io::avl::Airfoil::File(n) => {
                    read_coordinate_file(&dir(), n).unwrap().unwrap().points
                }
                other => panic!("{other:?}"),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(pts(&f1), pts(&f2));
}
