//! T1033 (plan P8): tools/polars/xfoil_to_csv.py's sample output
//! (tests/data/polars-xfoil/naca2412.csv, written from the two XFOIL-format
//! files beside it) reads with `read_polar_csv` into the same sets, bit for
//! bit, as reading each XFOIL file; the tool's README names both licences.

use ravl_io::polar::{read_polar_csv, read_xfoil_polar};
use std::path::PathBuf;

fn repo(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

fn read(path: &str) -> String {
    std::fs::read_to_string(repo(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn script_output_reads_as_the_xfoil_files() {
    let dir = "tests/data/polars-xfoil";
    let sets = read_polar_csv(&read(&format!("{dir}/naca2412.csv"))).unwrap();
    let files = ["naca2412_re5e5.pol", "naca2412_re1e6.pol"];
    assert_eq!(sets.len(), files.len());
    for (set, file) in sets.iter().zip(files) {
        let polar = read_xfoil_polar(&read(&format!("{dir}/{file}"))).unwrap();
        let want = polar.to_set().unwrap();
        assert_eq!(set, &want, "{file}");
        assert_eq!(set.alpha.len(), 7, "{file}");
    }
    assert_eq!(sets[0].reynolds, 5e5);
    assert_eq!(sets[1].reynolds, 1e6);
}

#[test]
fn readme_names_the_licences() {
    let readme = read("tools/polars/README.md");
    for name in [
        "XFOIL (Mark Drela, MIT): GPL-2",
        "NeuralFoil (Peter Sharpe): MIT licence",
        "xfoil_to_csv.py",
        "polar_xfoil_csv.rs",
    ] {
        assert!(readme.contains(name), "README lacks {name:?}");
    }
    assert!(repo("tools/polars/xfoil_to_csv.py").is_file());
}
