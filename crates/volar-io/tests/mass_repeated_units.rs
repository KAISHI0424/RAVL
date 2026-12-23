//! T656: a `.mass` parameter line (`Lunit`, `Munit`, `Tunit`, `g`, `rho`)
//! given again replaces the value, as AVL's `MASGET` does (the scenario
//! `tests/data/mset/cases/m05_repeated_units.mass` is checked against the
//! reference AVL in `run_mset.rs`), and VOLAR warns on the later line,
//! naming the line that set it before.

use volar_io::mass::{MassFile, parse_mass, read_mass_file};
use volar_testdata::{runs_dir, workspace_root};

fn warnings(f: &MassFile) -> Vec<(usize, String)> {
    f.warnings
        .iter()
        .map(|w| (w.line, w.message.clone()))
        .collect()
}

fn again(line: usize, name: &str, before: usize) -> (usize, String) {
    (
        line,
        format!("{name} is set again (before on line {before}); AVL keeps this value"),
    )
}

#[test]
fn the_avl_checked_scenario() {
    let f = read_mass_file(&workspace_root().join("tests/data/mset/cases/m05_repeated_units.mass"))
        .unwrap();
    assert_eq!(
        warnings(&f),
        [
            again(9, "Lunit", 3),
            again(10, "Munit", 4),
            again(12, "Tunit", 5),
            again(13, "g", 6),
            again(14, "rho", 7),
        ]
    );
    // The last values, as AVL's run cases after MSET show them.
    assert_eq!(
        (f.length_unit.value, f.length_unit.unit.as_str()),
        (0.3048, "ft")
    );
    assert_eq!((f.mass_unit.value, f.mass_unit.unit.as_str()), (2.0, "g"));
    assert_eq!((f.time_unit.value, f.time_unit.unit.as_str()), (0.5, "min"));
    assert_eq!(f.gravity.value, 32.17);
    assert_eq!(f.density.value, 0.002377);
    assert_eq!(f.items.len(), 3);
}

#[test]
fn each_repeat_names_the_line_before_it() {
    let f = parse_mass("Lunit = 1 m\nLunit = 2 m\n\nLunit = 3 cm\n");
    assert_eq!(warnings(&f), [again(2, "Lunit", 1), again(4, "Lunit", 2)]);
    assert_eq!(
        (f.length_unit.value, f.length_unit.unit.as_str()),
        (3.0, "cm")
    );
}

/// AVL finds the parameter by `INDEX` in the text before `=`, so other
/// spellings set the same value: `gee` and `grav` are `g`, `Lunit_new` is
/// `Lunit`.
#[test]
fn other_spellings_of_the_same_parameter() {
    let f = parse_mass("g = 9.81\ngee = 32.2\nLunit_new = 1 m\n  Lunit = 2 m\ngrav = 1\n");
    assert_eq!(
        warnings(&f),
        [again(2, "g", 1), again(4, "Lunit", 3), again(5, "g", 2)]
    );
    assert_eq!(f.gravity.value, 1.0);
    assert_eq!(f.length_unit.value, 2.0);
}

/// A line AVL can't read sets nothing, so it is not a repeat, and the next
/// good line names the last good one.
#[test]
fn a_bad_line_is_not_a_repeat() {
    let f = parse_mass("rho = 1.2\nrho = x\nrho = 0.5\n");
    let w = warnings(&f);
    assert_eq!(w.len(), 2, "{w:?}");
    assert_eq!(w[0].0, 2);
    assert!(w[0].1.starts_with("bad data line ignored"), "{w:?}");
    assert_eq!(w[1], again(3, "rho", 1));
    assert_eq!(f.density.value, 0.5);
}

/// Each parameter once (in any order, with rows between) gives no warning;
/// no sample file repeats a parameter.
#[test]
fn single_lines_and_the_samples() {
    let f = parse_mass("rho = 1\n1 2 3 4\ng = 2\nTunit = 1 s\nMunit = 1 kg\nLunit = 1 m\n");
    assert!(f.warnings.is_empty(), "{:?}", f.warnings);
    let mut n = 0;
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "mass") {
            let f = read_mass_file(&p).unwrap();
            assert!(
                f.warnings
                    .iter()
                    .all(|w| !w.message.contains("is set again")),
                "{}: {:?}",
                p.display(),
                f.warnings
            );
            n += 1;
        }
    }
    assert_eq!(n, 10);
}
