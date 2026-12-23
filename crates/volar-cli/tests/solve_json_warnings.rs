//! T940: `volar solve --json` (and `volar trim --json`) give each solved
//! case a `warnings` list: the text of `Solution::warnings` (T995).
//!
//! - T995's two wings, the copy 3e-7 above: exactly one entry, the
//!   library's text, the same line `volar solve` prints on stderr.
//! - A 1e-3 gap and the sample cases (direct and trimmed): an empty list.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::Value;
use volar_aero::{AxisOptions, operating_point, solve};
use volar_geom::mesh::Mesh;
use volar_testdata::runs_dir;

fn json(dir: &Path, args: &[&str]) -> Value {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn two_wings(gap: f64) -> PathBuf {
    let text = format!(
        "Two wings, gap {gap:e}\n0.0\n0 0 0.0\n4.0 1.0 4.0\n0.25 0.0 0.0\n\
         SURFACE\nWing\n4 1.0 8 1.0\nCOMPONENT\n1\n\
         SECTION\n0.0 0.0 0.0 1.0 0.0\nSECTION\n0.0 2.0 0.0 1.0 0.0\n\
         SURFACE\nWing copy\n4 1.0 8 1.0\nCOMPONENT\n1\n\
         SECTION\n0.0 0.0 {gap:e} 1.0 0.0\nSECTION\n0.0 2.0 {gap:e} 1.0 0.0\n"
    );
    let dir = std::env::temp_dir().join(format!(
        "volar-cli-json-warnings-{}-{}",
        gap.to_bits(),
        volar_testdata::test_id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("wings.avl");
    std::fs::write(&path, text).unwrap();
    path
}

fn library_warnings(path: &Path) -> Vec<String> {
    let case = volar_io::case::load(path).unwrap();
    let mesh = Mesh::from_avl(&case.avl, path.parent().unwrap(), false).unwrap();
    let axes = AxisOptions::default();
    let point = operating_point(&case.run, &case.avl.header, mesh.n_controls, 0, axes).unwrap();
    solve(&case.avl, &mesh, &point, &[])
        .unwrap()
        .warnings
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn warnings(v: &Value) -> Vec<Vec<String>> {
    v["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            c["warnings"]
                .as_array()
                .unwrap_or_else(|| panic!("no warnings list: {c}"))
                .iter()
                .map(|w| w.as_str().unwrap().to_string())
                .collect()
        })
        .collect()
}

#[test]
fn a_nearly_singular_case_lists_its_warning() {
    let path = two_wings(3e-7);
    let dir = path.parent().unwrap();
    let lib = library_warnings(&path);
    assert_eq!(lib.len(), 1);
    assert!(lib[0].contains("nearly singular"), "{}", lib[0]);
    assert_eq!(
        warnings(&json(dir, &["solve", "wings.avl", "--json"])),
        std::slice::from_ref(&lib)
    );
    assert_eq!(
        warnings(&json(dir, &["trim", "wings.avl", "--json"])),
        [lib]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn well_conditioned_cases_list_none() {
    let path = two_wings(1e-3);
    let dir = path.parent().unwrap();
    assert!(library_warnings(&path).is_empty());
    let empty: Vec<Vec<String>> = vec![vec![]];
    assert_eq!(
        warnings(&json(dir, &["solve", "wings.avl", "--json"])),
        empty
    );
    std::fs::remove_dir_all(dir).unwrap();
    let runs = runs_dir();
    for (args, n) in [
        (&["solve", "test.avl", "--json"][..], 1),
        (&["solve", "testdes.avl", "--json"], 1),
        (&["solve", "plane.avl", "--json"], 1),
        (&["solve", "vanilla.avl", "--case", "all", "--json"], 5),
        (&["trim", "bd.avl", "--json"], 1),
    ] {
        let w = warnings(&json(&runs, args));
        assert_eq!(w.len(), n, "{args:?}");
        assert!(w.iter().all(Vec::is_empty), "{args:?}: {w:?}");
    }
}
