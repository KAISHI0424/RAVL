//! T1015: `volar solve` (and the commands built on it) prints VOLAR's
//! solver warnings (`Solution::warnings`, T995: a nearly singular
//! influence matrix) on stderr, which AVL does not give.
//!
//! - Two copies of a wing, the copy 3e-7 above (T995's case): exactly one
//!   line `volar solve: warning: run case 1 of wings.avl: <the warning>`
//!   on stderr with the warning's exact text from the library, exit code
//!   0, and stdout byte for byte the library's FT listing of that solve.
//!   `volar derivs` names itself in the line; `--quiet` keeps it.
//! - A 1e-3 gap and the samples (direct and trimmed cases) print no
//!   warning line.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_aero::{AxisOptions, Listing, SolvedState, operating_point, solve};
use volar_geom::mesh::Mesh;
use volar_testdata::runs_dir;

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// T995's two wings, the copy `gap` above, in a scratch folder of its own
/// (no .run file: AVL's default case).
fn two_wings(gap: f64) -> PathBuf {
    let text = format!(
        "Two wings, gap {gap:e}\n0.0\n0 0 0.0\n4.0 1.0 4.0\n0.25 0.0 0.0\n\
         SURFACE\nWing\n4 1.0 8 1.0\nCOMPONENT\n1\n\
         SECTION\n0.0 0.0 0.0 1.0 0.0\nSECTION\n0.0 2.0 0.0 1.0 0.0\n\
         SURFACE\nWing copy\n4 1.0 8 1.0\nCOMPONENT\n1\n\
         SECTION\n0.0 0.0 {gap:e} 1.0 0.0\nSECTION\n0.0 2.0 {gap:e} 1.0 0.0\n"
    );
    let dir = std::env::temp_dir().join(format!(
        "volar-cli-warnings-{}-{}",
        gap.to_bits(),
        volar_testdata::test_id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("wings.avl");
    std::fs::write(&path, text).unwrap();
    path
}

/// The default case's FT listing and solver warnings, solved in this
/// process.
fn in_process(path: &Path) -> (String, Vec<String>) {
    let case = volar_io::case::load(path).unwrap();
    let dir = path.parent().unwrap();
    let mesh = Mesh::from_avl(&case.avl, dir, false).unwrap();
    let axes = AxisOptions::default();
    let point = operating_point(&case.run, &case.avl.header, mesh.n_controls, 0, axes).unwrap();
    let solution = solve(&case.avl, &mesh, &point, &[]).unwrap();
    let warnings = solution.warnings.iter().map(ToString::to_string).collect();
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &point,
        solution: &solution,
        run_case: 0,
        axes,
    };
    (state.text(Listing::Ft), warnings)
}

fn warning_lines(stderr: &str) -> Vec<&str> {
    stderr
        .lines()
        .filter(|l| l.contains("warning: run case"))
        .collect()
}

#[test]
fn a_nearly_singular_case_warns_once_on_stderr() {
    let path = two_wings(3e-7);
    let dir = path.parent().unwrap();
    let (ft, warnings) = in_process(&path);
    assert_eq!(warnings.len(), 1);
    assert!(
        warnings[0].starts_with("the influence matrix is nearly singular (condition number about "),
        "{}",
        warnings[0]
    );
    let out = volar(dir, &["solve", "wings.avl"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), ft);
    let stderr = text(&out.stderr);
    assert_eq!(
        warning_lines(&stderr),
        [format!(
            "volar solve: warning: run case 1 of wings.avl: {}",
            warnings[0]
        )]
    );
    assert_eq!(stderr.matches("nearly singular").count(), 1, "{stderr}");
    let quiet = volar(dir, &["solve", "wings.avl", "-q"]);
    assert_eq!(quiet.stdout, out.stdout);
    assert_eq!(warning_lines(&text(&quiet.stderr)), warning_lines(&stderr));
    let derivs = volar(dir, &["derivs", "wings.avl"]);
    assert_eq!(derivs.status.code(), Some(0));
    assert_eq!(
        warning_lines(&text(&derivs.stderr)),
        [format!(
            "volar derivs: warning: run case 1 of wings.avl: {}",
            warnings[0]
        )]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn well_conditioned_cases_print_no_warning() {
    let path = two_wings(1e-3);
    let dir = path.parent().unwrap();
    let (ft, warnings) = in_process(&path);
    assert!(warnings.is_empty());
    let out = volar(dir, &["solve", "wings.avl"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(text(&out.stdout), ft);
    assert!(warning_lines(&text(&out.stderr)).is_empty());
    std::fs::remove_dir_all(dir).unwrap();
    let runs = runs_dir();
    for args in [
        &["solve", "test.avl"][..],
        &["solve", "testdes.avl"],
        &["solve", "circle.avl"],
        &["solve", "vanilla.avl", "--case", "all"],
        &["solve", "plane.avl"],
        &["solve", "bd.avl"],
    ] {
        let out = volar(&runs, args);
        assert_eq!(out.status.code(), Some(0), "{args:?}");
        let stderr = text(&out.stderr);
        assert!(!stderr.contains("nearly singular"), "{args:?}: {stderr}");
    }
}
