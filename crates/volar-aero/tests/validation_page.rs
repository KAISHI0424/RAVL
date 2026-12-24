//! T1048: the validation runner (`volar_aero::validation`) on every case of
//! `reference/theory/validation/`, and the committed page
//! docs/theory/validation.md equal to a fresh run
//! (`VOLAR_UPDATE_SNAPSHOTS=1` rewrites it).

use volar_aero::validation::{page, run_all};
use volar_testdata::workspace_root;

#[test]
fn the_page_equals_a_fresh_run() {
    let results = run_all(&workspace_root().join("reference/theory/validation")).unwrap();
    assert!(!results.is_empty());
    let text = page(&results);
    let path = workspace_root().join("docs/theory/validation.md");
    if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(text, want);
}

/// The elliptic wing: e within 0.5 % of 1 and CLa within 3 % of
/// Helmbold's value; a vortex lattice gives CLa a little below lifting
/// line (recorded 2026-12-20: e 0.9982, CLa 4.779, -2.6 %).
#[test]
fn the_elliptic_wing_is_inside_its_bands() {
    let results = run_all(&workspace_root().join("reference/theory/validation")).unwrap();
    let r = results
        .iter()
        .find(|r| r.file == "elliptic-ar8.toml")
        .unwrap();
    for o in &r.outcomes {
        assert!(o.within(), "{o:?}");
    }
    let cla = &r.outcomes[1];
    assert_eq!(cla.quantity, "CLa");
    assert!(cla.avl_mode < cla.expected);
    let e = &r.outcomes[0];
    assert!(e.avl_mode < 1.0 && e.avl_mode > 0.995);
}

#[test]
fn refusals_name_the_file() {
    let dir = std::env::temp_dir().join(format!("volar-validation-{}", volar_testdata::test_id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.toml"), "x = 1\n").unwrap();
    assert_eq!(
        run_all(&dir).unwrap_err(),
        "a.toml: line 1: unknown key `x` in the file"
    );
    std::fs::write(
        dir.join("a.toml"),
        "[case]\nname = \"n\"\nmodel = \"none.avl\"\nkind = \"analytic\"\nsource = \"s\"\n\
         alpha = [0, 1]\n[[expect]]\nquantity = \"e\"\nvalue = 1\nband = 0.1\n",
    )
    .unwrap();
    assert!(run_all(&dir).unwrap_err().starts_with("a.toml: "));
    let _ = std::fs::remove_dir_all(&dir);
}
