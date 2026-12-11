//! T1075: the section-polar side file. A valid file gives the same
//! `SpanPolars` as built by hand (a CSV named twice is read once);
//! invalid files are refused with the exact message.

use ravl_aero::polar::{SpanPolars, read_side_file};
use ravl_io::avl::{AvlFile, parse_avl};
use ravl_io::polar::read_polar_csv;

const ROOT: &str = "re,mach,alpha,cl,cd,cm\n1e6,0,-4,-0.3,0.009,-0.01\n1e6,0,8,0.9,0.012,-0.03\n";
const TIP: &str = "re,mach,alpha,cl,cd,cm\n5e5,0,-4,-0.28,0.011,-0.01\n5e5,0,8,0.85,0.015,-0.03\n";

fn avl() -> AvlFile {
    parse_avl(
        "Side\n0.0\n0 0 0.0\n6.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
         SURFACE\nWing\n4 1.0 13 -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n0.2 1.5 0 0.8 0\nSECTION\n0.5 4 0 0.4 0\n\
         SURFACE\nFin\n3 1.0 5 1.0\nSECTION\n4 0 0 0.6 0\nSECTION\n4.3 0 1.2 0.4 0\n",
    )
    .unwrap()
}

/// A folder of its own per test (tests run in parallel and rewrite the
/// files).
fn dir(test: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("ravl-side-{}-{test}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("root.csv"), ROOT).unwrap();
    std::fs::write(d.join("tip.csv"), TIP).unwrap();
    std::fs::write(d.join("bad.csv"), "re,mach,alpha,cl,cd\n").unwrap();
    d
}

#[test]
fn a_valid_side_file_equals_the_hand_built_polars() {
    let d = dir("valid");
    let got = read_side_file(
        "# section polars\nWing, 1, root.csv\n\n Wing ,2, root.csv\nWing, 3, tip.csv\nFin, 2, tip.csv\n",
        &avl(),
        &d,
    )
    .unwrap();
    let want = SpanPolars {
        tables: vec![read_polar_csv(ROOT).unwrap(), read_polar_csv(TIP).unwrap()],
        sections: vec![vec![Some(0), Some(0), Some(1)], vec![None, Some(1)]],
    };
    assert_eq!(got, want);
    // An empty file: no polars anywhere.
    let none = read_side_file("", &avl(), &d).unwrap();
    assert!(none.tables.is_empty());
    assert_eq!(none.sections, [vec![None; 3], vec![None; 2]]);
}

#[test]
fn exact_errors() {
    let d = dir("errors");
    let e = |text: &str| read_side_file(text, &avl(), &d).unwrap_err().to_string();
    let syntax = "line 1: expected `surface, section, polar file`";
    assert_eq!(e("Wing, 1\n"), syntax);
    assert_eq!(e("Wing, 1, a.csv, b.csv\n"), syntax);
    assert_eq!(e(", 1, a.csv\n"), syntax);
    assert_eq!(e("Wing, 1, \n"), syntax);
    assert_eq!(
        e("# c\nTail, 1, root.csv\n"),
        "line 2: no surface is named Tail"
    );
    assert_eq!(e("wing, 1, root.csv\n"), "line 1: no surface is named wing");
    assert_eq!(
        e("Wing, 0, root.csv\n"),
        "line 1: section 0 is not a number from 1 to 3"
    );
    assert_eq!(
        e("Fin, 3, root.csv\n"),
        "line 1: section 3 is not a number from 1 to 2"
    );
    assert_eq!(
        e("Fin, x, root.csv\n"),
        "line 1: section x is not a number from 1 to 2"
    );
    assert_eq!(
        e("Wing, 2, root.csv\nFin, 1, tip.csv\nWing, 2, tip.csv\n"),
        "line 3: this section already has a polar (line 1)"
    );
    let missing = d.join("none.csv");
    let got = e("Wing, 1, none.csv\n");
    assert!(
        got.starts_with(&format!("line 1: {}: ", missing.display())),
        "{got}"
    );
    assert_eq!(
        e("Wing, 1, root.csv\nFin, 1, bad.csv\n"),
        format!(
            "line 2: {}: line 1: the header has no cm column",
            d.join("bad.csv").display()
        )
    );
}
