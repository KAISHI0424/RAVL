//! T651: warnings, with line numbers, where AVL's `MASGET` silently cuts or
//! fills in data. The values read are the ones AVL reads (the same as with
//! the dropped text taken out), and every sample `.mass` file gets none of
//! these warnings (their values are compared with AVL's in mass_samples.rs).

use volar_io::Warning;
use volar_io::mass::{MassFile, parse_mass, read_mass_file};
use volar_testdata::workspace_root;

fn w(line: usize, message: &str) -> Warning {
    Warning {
        line,
        message: message.to_string(),
    }
}

const PAST_80: &str = "text after column 80 is ignored, as in AVL";
const PAST_128: &str = "text after column 128 is ignored, as in AVL";
const PAST_256: &str = "text after column 256 is ignored, as in AVL";
const MORE: &str = "only the first 10 numbers are read, as in AVL: the rest is ignored";

fn short(n: usize) -> String {
    format!("only {n} of mass, x, y, z given: the rest are 0, as in AVL")
}

/// Same items and parameters (warnings aside).
fn same_values(a: &MassFile, b: &MassFile) {
    assert_eq!(a.items.len(), b.items.len());
    for (x, y) in a.items.iter().zip(&b.items) {
        assert_eq!((x.mass, x.xyz, x.inertia), (y.mass, y.xyz, y.inertia));
    }
    assert_eq!(a.length_unit, b.length_unit);
    assert_eq!(a.mass_unit, b.mass_unit);
    assert_eq!(a.time_unit, b.time_unit);
    assert_eq!(a.gravity, b.gravity);
    assert_eq!(a.density, b.density);
}

#[test]
fn each_kind_exactly() {
    let pad = |n: usize| " ".repeat(n);
    let cases: Vec<(String, String, Vec<Warning>)> = vec![
        // More than ten numbers on a row, on a `*` and on a `+` line.
        (
            "1 2 3 4 5 6 7 8 9 10 11\n".into(),
            "1 2 3 4 5 6 7 8 9 10\n".into(),
            vec![w(1, MORE)],
        ),
        (
            "1 2 3 4 5 6 7 8 9 10 junk\n".into(),
            "1 2 3 4 5 6 7 8 9 10\n".into(),
            vec![w(1, MORE)],
        ),
        (
            "* 1 1 1 1 1 1 1 1 1 2 3\n1 1 1 1 1 1 1 1 1 1\n".into(),
            "* 1 1 1 1 1 1 1 1 1 2\n1 1 1 1 1 1 1 1 1 1\n".into(),
            vec![w(1, MORE)],
        ),
        (
            "+ 0 0 0 0 0 0 0 0 0 1 9\n1 1 1 1\n".into(),
            "+ 0 0 0 0 0 0 0 0 0 1\n1 1 1 1\n".into(),
            vec![w(1, MORE)],
        ),
        // Ten numbers and a comment: nothing dropped.
        (
            "1 2 3 4 5 6 7 8 9 10 ! tail\n".into(),
            "1 2 3 4 5 6 7 8 9 10 ! tail\n".into(),
            vec![],
        ),
        // Rows with 1, 2, 3 numbers; 4 is a point mass and fine.
        ("5\n".into(), "5 0 0 0\n".into(), vec![w(1, &short(1))]),
        ("5 1\n".into(), "5 1 0 0\n".into(), vec![w(1, &short(2))]),
        (
            "5 1 2 ! x\n".into(),
            "5 1 2 0 ! x\n".into(),
            vec![w(1, &short(3))],
        ),
        ("5 1 2 3\n".into(), "5 1 2 3\n".into(), vec![]),
        // A row of tab-separated numbers is one field to GETFLT.
        (
            "Lunit = 1 m\n1.5\t0.2\t0.0\t0.1\n".into(),
            "Lunit = 1 m\n1.5 0 0 0\n".into(),
            vec![w(2, &short(1))],
        ),
        // `*` and `+` lines are read to column 80.
        (
            format!("* 2{}3\n1 1 1 1\n", pad(80)),
            "* 2\n1 1 1 1\n".into(),
            vec![w(1, PAST_80)],
        ),
        (
            format!("+ 2{}! a note past 80\n1 1 1 1\n", pad(80)),
            "+ 2\n1 1 1 1\n".into(),
            vec![],
        ),
        // Rows to column 128 (T026's warning, now with this module's text).
        (
            format!("1 2 3 4{}5\n", pad(130)),
            "1 2 3 4\n".into(),
            vec![w(1, PAST_128)],
        ),
        // `name = value` lines to column 256.
        (
            format!("Lunit = 0.0254 m{}x\n", pad(250)),
            "Lunit = 0.0254 m\n".into(),
            vec![w(1, PAST_256)],
        ),
        (
            format!("g = 9.81{}! ok\n", pad(250)),
            format!("g = 9.81{}! ok\n", pad(250)),
            vec![],
        ),
        // Several on one file, in line order.
        (
            format!("# c\n5\n* 1{}7\n1 2 3 4 5 6 7 8 9 10 11 12\n", pad(80)),
            "# c\n5 0 0 0\n* 1\n1 2 3 4 5 6 7 8 9 10\n".into(),
            vec![w(2, &short(1)), w(3, PAST_80), w(4, MORE)],
        ),
    ];
    for (text, clean, want) in cases {
        let f = parse_mass(&text);
        assert_eq!(f.warnings, want, "{text:?}");
        let c = parse_mass(&clean);
        assert_eq!(c.warnings, [], "{clean:?}");
        same_values(&f, &c);
    }
}

#[test]
fn no_sample_gets_one() {
    let dir = workspace_root().join("reference/avl-3.52/runs");
    let mut n = 0;
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "mass") {
            let f = read_mass_file(&p).unwrap();
            assert_eq!(f.warnings, [], "{}", p.display());
            n += 1;
        }
    }
    assert_eq!(n, 10);
}
