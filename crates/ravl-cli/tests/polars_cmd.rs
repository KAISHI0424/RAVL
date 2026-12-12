//! T1138: `ravl polars FILE.avl --alpha A,B,...` writes
//! `PolarSession::strip_polars_csv_for` of the side file beside the .avl
//! file over the alpha sweep about a run case's state.
//!
//! - testcdcl-section (direct run case, tests/data/polars): the CSV
//!   equals the library call at the run case's operating point with each
//!   alpha, byte for byte; `--output` writes the same bytes and refuses an
//!   existing file without `--force`.
//! - test.avl (tests/data/polars/test.run, elevator trimmed for Cm 0):
//!   the sweep is about the fresh-session trim's state.
//! - A case without NAME.polars: one error line naming it, exit 1,
//!   nothing on stdout; no `--alpha`: exit 2.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use ravl_aero::polar::PolarSession;
use ravl_aero::{AxisOptions, OperatingPoint, Prepared, Session, TRIM_ITERATIONS};
use ravl_geom::mesh::Mesh;
use ravl_testdata::{runs_dir, workspace_root};

fn ravl(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("ravl")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ravl-polars-cmd-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in [
        "testcdcl-section.avl",
        "test.avl",
        "sd7037.dat",
        "vanilla.avl",
    ] {
        std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
    }
    let data = workspace_root().join("tests/data/polars");
    for (from, to) in [
        ("section.run", "testcdcl-section.run"),
        ("section.polars", "testcdcl-section.polars"),
        ("test.run", "test.run"),
        ("test.polars", "test.polars"),
        ("root.csv", "root.csv"),
        ("tip.csv", "tip.csv"),
    ] {
        std::fs::copy(data.join(from), d.join(to)).unwrap();
    }
    d
}

/// The library's CSV for `name` in `dir` about `base` (the run case's
/// state when `None`: as given, else trimmed from a fresh session).
fn library(dir: &Path, name: &str, alphas: &[f64]) -> String {
    let case = ravl_io::case::load(&dir.join(format!("{name}.avl"))).unwrap();
    let mesh = Mesh::from_avl(&case.avl, dir, false).unwrap();
    let session = PolarSession::for_case(&case, &mesh, 0).unwrap().unwrap();
    let axes = AxisOptions::default();
    let base: OperatingPoint =
        match ravl_aero::operating_point(&case.run, &case.avl.header, mesh.n_controls, 0, axes) {
            Ok(p) => p,
            Err(_) => {
                let c =
                    ravl_aero::case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0)
                        .unwrap();
                let deldes = vec![0.0; mesh.n_designs];
                Session::new()
                    .exec(&case.avl, &mesh, &c, &deldes, TRIM_ITERATIONS, axes)
                    .unwrap()
                    .point
            }
        };
    let points: Vec<OperatingPoint> = alphas
        .iter()
        .map(|a| OperatingPoint {
            alpha: a.to_radians(),
            ..base.clone()
        })
        .collect();
    let prep = Prepared::new(&case.avl, &mesh, base.mach, base.xyz_ref, base.xyz_ref).unwrap();
    session
        .strip_polars_csv_for(&prep, &case.avl, &mesh, &points)
        .unwrap()
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = ravl(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        text(&out.stderr)
    );
    assert_eq!(text(&out.stderr), "", "{args:?}");
    text(&out.stdout)
}

#[test]
fn direct_case_equals_the_library() {
    let d = scratch("direct");
    let want = library(&d, "testcdcl-section", &[-2.0, 0.0, 4.0]);
    let got = ok(&d, &["polars", "testcdcl-section.avl", "--alpha=-2,0,4"]);
    assert_eq!(got, want);
    // 10 strips, 3 states each, after the header.
    assert_eq!(got.lines().count(), 1 + 10 * 3);
    assert!(got.starts_with("strip,re,mach,alpha,cl,cd,cm,table_cd,table_cm\n"));
    assert_eq!(
        ok(
            &d,
            &[
                "polars",
                "testcdcl-section.avl",
                "--alpha=-2,0,4",
                "-o",
                "p.csv"
            ]
        ),
        ""
    );
    assert_eq!(std::fs::read_to_string(d.join("p.csv")).unwrap(), want);
    let again = ravl(
        &d,
        &[
            "polars",
            "testcdcl-section.avl",
            "--alpha",
            "1",
            "-o",
            "p.csv",
        ],
    );
    assert_eq!(again.status.code(), Some(1));
    assert_eq!(
        text(&again.stderr),
        "ravl polars: p.csv exists; add --force to replace it\n"
    );
    ok(
        &d,
        &[
            "polars",
            "testcdcl-section.avl",
            "--alpha",
            "1",
            "-o",
            "p.csv",
            "--force",
        ],
    );
    assert_eq!(
        std::fs::read_to_string(d.join("p.csv")).unwrap(),
        library(&d, "testcdcl-section", &[1.0])
    );
}

#[test]
fn trimmed_case_sweeps_about_the_trim() {
    let d = scratch("trim");
    let out = ravl(&d, &["polars", "test.avl", "--alpha", "0,2,4"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), library(&d, "test", &[0.0, 2.0, 4.0]));
}

#[test]
fn refusals() {
    let d = scratch("refusals");
    let out = ravl(&d, &["polars", "vanilla.avl", "--alpha", "1"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(
        text(&out.stderr),
        "ravl polars: vanilla.avl has no side file vanilla.polars beside it\n"
    );
    let out = ravl(&d, &["polars", "testcdcl-section.avl"]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(text(&out.stdout), "");
    let out = ravl(
        &d,
        &[
            "polars",
            "testcdcl-section.avl",
            "--alpha",
            "1",
            "--case",
            "2",
        ],
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        "ravl polars: testcdcl-section.run has 1 run case, not 2\n"
    );
}
