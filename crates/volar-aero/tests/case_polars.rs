//! T1076: a case's section polars from `<name>.polars` beside its `.avl`
//! file. A temp case with the side file reads it (the CSVs relative to
//! its folder); without it, `None`; an error names the side file and the
//! line exactly; every sample loads with no polars.

use volar_aero::polar::{SpanPolars, case_polars};
use volar_io::case::load;
use volar_io::polar::read_polar_csv;
use volar_testdata::{sample_cases, sample_path};

const AVL: &str = "Side\n0.0\n0 0 0.0\n6.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
                   SURFACE\nWing\n4 1.0 8 1.0\nYDUPLICATE\n0.0\n\
                   SECTION\n0 0 0 1 0\nSECTION\n0.5 4 0 0.4 0\n";
const CSV: &str = "re,mach,alpha,cl,cd,cm\n1e6,0,-4,-0.3,0.009,-0.01\n1e6,0,8,0.9,0.012,-0.03\n";

fn folder(test: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-case-polars-{}-{test}",
        volar_testdata::test_id()
    ));
    std::fs::create_dir_all(d.join("polars")).unwrap();
    std::fs::write(d.join("wing.avl"), AVL).unwrap();
    std::fs::write(d.join("polars").join("root.csv"), CSV).unwrap();
    d
}

#[test]
fn side_file_beside_the_avl_file() {
    let d = folder("with");
    std::fs::write(
        d.join("wing.polars"),
        "Wing, 1, polars/root.csv\nWing, 2, polars/root.csv\n",
    )
    .unwrap();
    let case = load(&d.join("wing.avl")).unwrap();
    let got = case_polars(&case).unwrap();
    let want = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![read_polar_csv(CSV).unwrap()],
        sections: vec![vec![Some(0), Some(0)]],
    };
    assert_eq!(got, Some(want));
}

#[test]
fn no_side_file_is_none() {
    let d = folder("without");
    let case = load(&d.join("wing.avl")).unwrap();
    assert_eq!(case_polars(&case).unwrap(), None);
}

#[test]
fn errors_name_the_side_file() {
    let d = folder("errors");
    std::fs::write(
        d.join("wing.polars"),
        "# polars\nTail, 1, polars/root.csv\n",
    )
    .unwrap();
    let case = load(&d.join("wing.avl")).unwrap();
    assert_eq!(
        case_polars(&case).unwrap_err().to_string(),
        format!(
            "{}: line 2: no surface is named Tail",
            d.join("wing.polars").display()
        )
    );
}

#[test]
fn samples_have_no_polars() {
    let names = sample_cases();
    assert!(names.len() > 10);
    let mut loaded = 0;
    for name in names {
        let Ok(case) = load(&sample_path(&format!("{name}.avl"))) else {
            continue;
        };
        loaded += 1;
        assert_eq!(case_polars(&case).unwrap(), None, "{name}");
    }
    assert!(loaded > 10, "{loaded} samples loaded");
}

/// T1126: `save_case_polars` writes the side file and the tables beside
/// the `.avl` file; `case_polars` reads them back bit for bit, an existing
/// side file is replaced, and a bad table name is refused with the exact
/// message before anything is written.
#[test]
fn saved_polars_read_back() {
    use volar_aero::polar::save_case_polars;
    let d = folder("save");
    std::fs::write(d.join("wing.polars"), "Wing, 1, polars/root.csv\n").unwrap();
    let case = load(&d.join("wing.avl")).unwrap();
    let tip = "re,mach,alpha,cl,cd,cm\n5e5,0,-4,-0.28,0.011,-0.01\n5e5,0,8,0.85,0.015,-0.03\n";
    let polars = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![read_polar_csv(tip).unwrap(), read_polar_csv(CSV).unwrap()],
        sections: vec![vec![Some(0), Some(1)]],
    };
    save_case_polars(&case, &polars, &["tip.csv", "root.csv"]).unwrap();
    assert_eq!(
        std::fs::read_to_string(d.join("wing.polars")).unwrap(),
        "Wing, 1, tip.csv\nWing, 2, root.csv\n"
    );
    let back = case_polars(&case).unwrap().unwrap();
    assert_eq!(back, polars);
    let bits = |p: &SpanPolars| {
        p.tables
            .iter()
            .flatten()
            .flat_map(|s| {
                [s.reynolds, s.mach]
                    .into_iter()
                    .chain(
                        s.alpha
                            .iter()
                            .chain(&s.cl)
                            .chain(&s.cd)
                            .chain(&s.cm)
                            .copied(),
                    )
                    .map(f64::to_bits)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(bits(&back), bits(&polars));

    // Refusals write nothing.
    let before = std::fs::read_to_string(d.join("wing.polars")).unwrap();
    let e = |names: &[&str]| {
        save_case_polars(&case, &polars, names)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        e(&["new.csv", "polars/x.csv"]),
        "polar table 2: polars/x.csv has a folder part: give a plain file name"
    );
    assert_eq!(
        e(&["new.csv", "..\\x.csv"]),
        "polar table 2: ..\\x.csv has a folder part: give a plain file name"
    );
    assert_eq!(
        e(&["..", "new.csv"]),
        "polar table 1: .. has a folder part: give a plain file name"
    );
    assert_eq!(
        e(&["new.csv", "wing.avl"]),
        "polar table 2: wing.avl would replace one of the case's own files"
    );
    assert_eq!(
        e(&["wing.polars", "new.csv"]),
        "polar table 1: wing.polars would replace one of the case's own files"
    );
    assert_eq!(e(&["new.csv"]), "1 file names for 2 polar tables");
    assert!(!d.join("new.csv").exists());
    assert_eq!(
        std::fs::read_to_string(d.join("wing.polars")).unwrap(),
        before
    );
    assert_eq!(std::fs::read_to_string(d.join("wing.avl")).unwrap(), AVL);
}
