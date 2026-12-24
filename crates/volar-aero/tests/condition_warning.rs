//! T995: VOLAR's warning for a nearly singular AIC matrix reaches the user
//! (AVL solves such systems silently). Two copies of a wing in one
//! component (`tests/data/degenerate-solve/dup.avl`'s layout), the copy
//! moved up by 3e-7, give a condition estimate between 1e13 and 1e15:
//! `Prepared::warning`, every `Solution::warnings` (also from `solve`)
//! and OPER's `X` (a `VOLAR note` line after the listing) carry it with the
//! exact text. A 1e-3 gap and the samples give none, and their `X`
//! output has no note.

mod common;

use common::load_case;
use std::path::PathBuf;
use volar_aero::operx::{OperSolver, execute};
use volar_aero::{CONDITION_WARNING, OperatingPoint, Prepared, solve};
use volar_geom::Vec3;
use volar_io::case::load;

/// The two wings with the copy `gap` above, written to a scratch folder.
fn two_wings(gap: f64) -> PathBuf {
    let text = format!(
        "Two wings, gap {gap:e}\n0.0\n0 0 0.0\n4.0 1.0 4.0\n0.25 0.0 0.0\n\
         SURFACE\nWing\n4 1.0 8 1.0\nCOMPONENT\n1\n\
         SECTION\n0.0 0.0 0.0 1.0 0.0\nSECTION\n0.0 2.0 0.0 1.0 0.0\n\
         SURFACE\nWing copy\n4 1.0 8 1.0\nCOMPONENT\n1\n\
         SECTION\n0.0 0.0 {gap:e} 1.0 0.0\nSECTION\n0.0 2.0 {gap:e} 1.0 0.0\n"
    );
    let dir = std::env::temp_dir().join(format!(
        "volar-condition-{}-{}",
        gap.to_bits(),
        volar_testdata::test_id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("wings.avl");
    std::fs::write(&path, text).unwrap();
    path
}

fn point(file: &volar_io::avl::AvlFile, n_controls: usize) -> OperatingPoint {
    OperatingPoint {
        alpha: 5f64.to_radians(),
        beta: 0.0,
        wrot: Vec3::new(0.0, 0.0, 0.0),
        delcon: vec![0.0; n_controls],
        mach: file.header.mach,
        xyz_ref: file.header.xyz_ref,
        cdref: 0.0,
    }
}

/// Prepared's warning, `solve`'s warnings and OPER `X`'s screen text.
fn run(path: &std::path::Path) -> (Option<volar_aero::ConditionWarning>, String) {
    let case = load(path).unwrap();
    let dir = path.parent().unwrap();
    let mesh = volar_geom::mesh::Mesh::from_avl(&case.avl, dir, false).unwrap();
    let h = &case.avl.header;
    let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let w = prep.warning();
    let p = point(&case.avl, mesh.n_controls);
    let deldes = vec![0.0; mesh.n_designs];
    let from_prep = prep.solve(&case.avl, &mesh, &p, &deldes).unwrap();
    let fresh = solve(&case.avl, &mesh, &p, &deldes).unwrap();
    assert_eq!(from_prep.warnings, w.into_iter().collect::<Vec<_>>());
    assert_eq!(fresh.warnings, from_prep.warnings);
    let mut tables = common::runini_tables(&case.avl, mesh.n_controls);
    let mut s = OperSolver::new(case.clone(), mesh);
    let mut out = Vec::new();
    let t = execute(&mut s, &mut tables, 1, None, None, &mut out).unwrap();
    assert_eq!(t.solution.warnings, from_prep.warnings);
    (w, String::from_utf8(out).unwrap())
}

#[test]
fn nearly_coincident_wings_warn() {
    let path = two_wings(3e-7);
    let (w, screen) = run(&path);
    let w = w.expect("a 3e-7 gap is nearly singular");
    assert!(w.condition > CONDITION_WARNING);
    assert!((1e13..1e15).contains(&w.condition), "{}", w.condition);
    let text = format!(
        "the influence matrix is nearly singular (condition number about {:.1e}); \
         the solution may be inaccurate",
        w.condition
    );
    assert_eq!(w.to_string(), text);
    if volar_testdata::GLIBC_MATH {
        assert!(text.contains("about 4.2e13"), "{text}");
    }
    // The note is the screen's last line, after the totals.
    let last = screen.trim_end_matches('\n').lines().last().unwrap();
    assert_eq!(last, format!(" VOLAR note: {text}"));
    assert_eq!(screen.matches(" VOLAR note: ").count(), 1);
    assert!(screen.find("Vortex Lattice Output").unwrap() < screen.find(" VOLAR note").unwrap());
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn well_conditioned_cases_are_silent() {
    let path = two_wings(1e-3);
    let (w, screen) = run(&path);
    assert_eq!(w, None);
    assert!(!screen.contains("VOLAR note"));
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    for name in ["plane", "vanilla", "bd", "b737", "supra", "testdes"] {
        let (case, mesh) = load_case(name);
        let h = &case.avl.header;
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        assert_eq!(prep.warning(), None, "{name}");
        let p = point(&case.avl, mesh.n_controls);
        let sol = prep
            .solve(&case.avl, &mesh, &p, &vec![0.0; mesh.n_designs])
            .unwrap();
        assert!(sol.warnings.is_empty(), "{name}");
    }
}
