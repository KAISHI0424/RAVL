//! T2572: a warning for `NACA` numbers that are no 4-digit section, which
//! AVL takes apart as if they were one.

use std::path::Path;

use volar_geom::input::{load_avl_bytes, naca_warnings};
use volar_geom::naca::naca4;
use volar_geom::section::section_shape;
use volar_testdata::runs_dir;

/// The warnings of a wing with these `NACA` numbers, one section each from
/// line 9 on, every 4 lines.
fn warnings(numbers: &[&str]) -> Vec<(usize, String)> {
    let mut t = "t\n0.0\n0 0 0.0\n1. 1. 1.\n0. 0. 0.\nSURFACE\nWing\n4 1.0 40 1.0\n".to_string();
    for (y, n) in numbers.iter().enumerate() {
        t += &format!("SECTION\n0 {y} 0 1 0\nNACA\n{n}\n");
    }
    let f = load_avl_bytes(t.as_bytes(), Path::new(".")).unwrap();
    for (sec, n) in f.surfaces[0].sections.iter().zip(numbers) {
        // The shape is still AVL's reading of the number.
        let want = naca4(n.trim().parse().unwrap(), [0.0, 1.0]).into();
        assert_eq!(section_shape(sec, Path::new(".")).unwrap(), want);
    }
    assert_eq!(f.warnings, naca_warnings(&f), "no other warnings");
    f.warnings
        .iter()
        .map(|w| (w.line, w.message.clone()))
        .collect()
}

fn message(section: usize, number: &str, read: [i32; 3]) -> String {
    let [c, p, t] = read;
    // T2575: of these only 23012 is a real section.
    let instead = if number == "23012" {
        "`volar airfoil 23012` writes the real section for an AFILE line"
    } else {
        "give other airfoils as coordinates, with AFILE"
    };
    format!(
        "surface 'Wing' section {section}: NACA {number} is not a 4-digit section; AVL 3.52 reads \
         it as {c} % camber at {p} % of the chord and {t} % thickness, and VOLAR does the same \
         ({instead})"
    )
}

#[test]
fn numbers_that_are_no_section() {
    let got = warnings(&["23012", "2412", "4012", "0012", "63412", "-2412", "10000"]);
    let want = [
        (10, message(1, "23012", [23, 0, 12])),
        (18, message(3, "4012", [4, 0, 12])),
        (26, message(5, "63412", [63, 40, 12])),
        (30, message(6, "-2412", [-2, -40, -12])),
        (34, message(7, "10000", [10, 0, 0])),
    ];
    assert_eq!(got, want);
}

/// Every 4-digit section with a camber position, or without camber, is good:
/// `0000` and `0512` too.
#[test]
fn four_digit_sections_get_none() {
    let mut good = 0;
    for thousand in 0..10 {
        let numbers: Vec<String> = (0..10)
            .map(|p| format!("{:04}", 1000 * thousand + 100 * p + 12))
            .collect();
        let list: Vec<&str> = numbers.iter().map(String::as_str).collect();
        let got = warnings(&list);
        // Only the camber without a position.
        assert_eq!(got.len(), usize::from(thousand > 0), "{got:?}");
        good += 10 - got.len();
    }
    assert_eq!(good, 91);
    assert_eq!(warnings(&["0", "0000", "12", "9999"]), []);
}

#[test]
fn no_sample_has_one() {
    let mut files = 0;
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "avl")
            && let Ok(f) = load_avl_bytes(&std::fs::read(&p).unwrap(), &runs_dir())
        {
            assert_eq!(naca_warnings(&f), [], "{}", p.display());
            files += 1;
        }
    }
    assert!(files > 30, "{files}");
}
