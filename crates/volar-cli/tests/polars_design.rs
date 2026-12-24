//! T1206: `volar polars --design NAME=VAL` sweeps with the design
//! variables' changes (AVL's DELDES), through
//! `PolarSession::strip_polars_csv_for_with`.
//!
//! - A temp copy of testcdcl-section with a `DESIGN twist 1.0` line on its
//!   tip section (direct run case, tests/data/polars' section files): the
//!   CSV with `--design twist=2` and with `--design twist=-1.5` equals the
//!   library call with that DELDES byte for byte, and differs from the
//!   sweep without the option; `--design twist=0` equals the plain sweep.
//! - T1216: a temp copy of test.avl (tests/data/polars' test.run, elevator
//!   trimmed for Cm 0) with a `DESIGN twist 1.0` line on its wing tip: the
//!   sweep with `--design twist=3` equals the library call about
//!   `Session::exec`'s trim with that DELDES byte for byte, and differs
//!   from the sweep about the trim without it.
//! - T1262: with `--case all -o DIR` (a second run case trimmed at alpha
//!   2) every case file equals `--design ... --case K` byte for byte and
//!   differs from the plain sweep's file.
//! - An unknown name is one error line listing the design variables, exit
//!   code 1, nothing on stdout; a case without design variables says it
//!   has none.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_aero::polar::PolarSession;
use volar_aero::{AxisOptions, OperatingPoint, Prepared, Session, TRIM_ITERATIONS};
use volar_geom::mesh::Mesh;
use volar_testdata::{runs_dir, workspace_root};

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

/// testcdcl-section and a copy `twist.avl` with a DESIGN line on the tip
/// section, each with the section run and side files.
fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-polars-design-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    // Windows checks text files out with CRLF line ends.
    let avl = std::fs::read_to_string(runs_dir().join("testcdcl-section.avl"))
        .unwrap()
        .replace("\r\n", "\n");
    std::fs::write(d.join("testcdcl-section.avl"), &avl).unwrap();
    let tip = "1.000   2.75   0.000   0.708    0.     0         0.0\n";
    assert_eq!(avl.matches(tip).count(), 1);
    let twist = avl.replace(tip, &format!("{tip}DESIGN\ntwist 1.0\n"));
    std::fs::write(d.join("twist.avl"), twist).unwrap();
    let data = workspace_root().join("tests/data/polars");
    for name in ["testcdcl-section", "twist"] {
        std::fs::copy(data.join("section.run"), d.join(format!("{name}.run"))).unwrap();
        std::fs::copy(
            data.join("section.polars"),
            d.join(format!("{name}.polars")),
        )
        .unwrap();
    }
    for f in ["root.csv", "tip.csv"] {
        std::fs::copy(data.join(f), d.join(f)).unwrap();
    }
    d
}

/// The library's CSV for `twist.avl` about run case 1's (direct) state at
/// each alpha, with the design changes `deldes`.
fn library(dir: &Path, alphas: &[f64], deldes: &[f64]) -> String {
    let case = volar_io::case::load(&dir.join("twist.avl")).unwrap();
    let mesh = Mesh::from_avl(&case.avl, dir, false).unwrap();
    assert_eq!(mesh.n_designs, 1);
    let session = PolarSession::for_case(&case, &mesh, 0).unwrap().unwrap();
    let base = volar_aero::operating_point(
        &case.run,
        &case.avl.header,
        mesh.n_controls,
        0,
        AxisOptions::default(),
    )
    .unwrap();
    let points: Vec<OperatingPoint> = alphas
        .iter()
        .map(|a| OperatingPoint {
            alpha: a.to_radians(),
            ..base.clone()
        })
        .collect();
    let prep = Prepared::new(&case.avl, &mesh, base.mach, base.xyz_ref, base.xyz_ref).unwrap();
    session
        .strip_polars_csv_for_with(&prep, &case.avl, &mesh, &points, deldes)
        .unwrap()
}

fn sweep(dir: &Path, name: &str, extra: &[&str]) -> Output {
    let file = format!("{name}.avl");
    let mut args = vec!["polars", file.as_str(), "--alpha=-2,0,4", "-q"];
    args.extend_from_slice(extra);
    volar(dir, &args)
}

fn ok(out: &Output) -> String {
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    text(&out.stdout)
}

#[test]
fn design_changes_equal_the_library() {
    let d = scratch("library");
    let alphas = [-2.0, 0.0, 4.0];
    let plain = ok(&sweep(&d, "twist", &[]));
    assert_eq!(plain, library(&d, &alphas, &[0.0]));
    for (arg, value) in [("twist=2", 2.0), ("twist=-1.5", -1.5)] {
        let got = ok(&sweep(&d, "twist", &["--design", arg]));
        assert_eq!(got, library(&d, &alphas, &[value]), "{arg}");
        assert_ne!(got, plain, "{arg}");
    }
    assert_eq!(ok(&sweep(&d, "twist", &["--design", "twist=0"])), plain);
}

#[test]
fn unknown_design_names_are_refused() {
    let d = scratch("unknown");
    let out = sweep(&d, "twist", &["--design", "camber=1"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(
        text(&out.stderr),
        "volar polars: --design camber=1: twist.avl has no design variable named \"camber\" \
         (its design variables: twist)\n"
    );
    let out = sweep(&d, "testcdcl-section", &["--design", "twist=1"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(
        text(&out.stderr),
        "volar polars: --design twist=1: testcdcl-section.avl has no design variable named \
         \"twist\" (it has none)\n"
    );
}

/// T1216: a temp copy `twist-test.avl` of test.avl with a DESIGN line on
/// the wing tip, with test.run and test.polars.
fn trimmed_scratch(tag: &str) -> PathBuf {
    let d = scratch(tag);
    // Windows checks text files out with CRLF line ends.
    let avl = std::fs::read_to_string(runs_dir().join("test.avl"))
        .unwrap()
        .replace("\r\n", "\n");
    let tip = "0.2     5.0    1.0     0.6     0.0   0          0\n";
    assert_eq!(avl.matches(tip).count(), 1);
    let twist = avl.replace(tip, &format!("{tip}DESIGN\ntwist 1.0\n"));
    std::fs::write(d.join("twist-test.avl"), twist).unwrap();
    std::fs::copy(runs_dir().join("sd7037.dat"), d.join("sd7037.dat")).unwrap();
    let data = workspace_root().join("tests/data/polars");
    for ext in ["run", "polars"] {
        std::fs::copy(
            data.join(format!("test.{ext}")),
            d.join(format!("twist-test.{ext}")),
        )
        .unwrap();
    }
    d
}

/// The library's CSV for `twist-test.avl` with `deldes` about run case
/// 1's trim with `trim_deldes` (a fresh session, as `volar polars` trims).
fn trimmed_library(dir: &Path, alphas: &[f64], trim_deldes: &[f64], deldes: &[f64]) -> String {
    let case = volar_io::case::load(&dir.join("twist-test.avl")).unwrap();
    let mesh = Mesh::from_avl(&case.avl, dir, false).unwrap();
    assert_eq!(mesh.n_designs, 1);
    let session = PolarSession::for_case(&case, &mesh, 0).unwrap().unwrap();
    let axes = AxisOptions::default();
    assert!(
        volar_aero::operating_point(&case.run, &case.avl.header, mesh.n_controls, 0, axes).is_err(),
        "run case 1 needs a trim"
    );
    let c = volar_aero::case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let base = Session::new()
        .exec(&case.avl, &mesh, &c, trim_deldes, TRIM_ITERATIONS, axes)
        .unwrap()
        .point;
    let points: Vec<OperatingPoint> = alphas
        .iter()
        .map(|a| OperatingPoint {
            alpha: a.to_radians(),
            ..base.clone()
        })
        .collect();
    let prep = Prepared::new(&case.avl, &mesh, base.mach, base.xyz_ref, base.xyz_ref).unwrap();
    session
        .strip_polars_csv_for_with(&prep, &case.avl, &mesh, &points, deldes)
        .unwrap()
}

#[test]
fn trimmed_case_trims_with_the_design_changes() {
    let d = trimmed_scratch("trimmed");
    let alphas = [0.0, 2.0];
    let args = ["polars", "twist-test.avl", "--alpha", "0,2", "-q"];
    let got = ok(&volar(&d, &[&args[..], &["--design", "twist=3"]].concat()));
    assert_eq!(got, trimmed_library(&d, &alphas, &[3.0], &[3.0]));
    // The sweep's states hold the trim's other variables (the elevator):
    // the same changes about the trim without them differ.
    assert_ne!(got, trimmed_library(&d, &alphas, &[0.0], &[3.0]));
    let plain = ok(&volar(&d, &args));
    assert_eq!(plain, trimmed_library(&d, &alphas, &[0.0], &[0.0]));
    assert_ne!(got, plain);
}

#[test]
fn every_case_file_has_the_design_changes() {
    let d = trimmed_scratch("cases");
    let one = std::fs::read_to_string(d.join("twist-test.run")).unwrap();
    let two = one.replace("Run case  1:", "Run case  2:").replace(
        " alpha        ->  alpha       =   4.00000",
        " alpha        ->  alpha       =   2.00000",
    );
    assert_ne!(one, two);
    std::fs::write(d.join("twist-test.run"), format!("{one}{two}")).unwrap();
    let base = ["polars", "twist-test.avl", "--alpha", "0,2", "-q"];
    let design = [&base[..], &["--design", "twist=3"]].concat();
    ok(&volar(
        &d,
        &[&design[..], &["--case", "all", "-o", "twisted"]].concat(),
    ));
    ok(&volar(
        &d,
        &[&base[..], &["--case", "all", "-o", "plain"]].concat(),
    ));
    for k in ["1", "2"] {
        let file = |dir: &str| {
            std::fs::read_to_string(d.join(dir).join(format!("twist-test_case{k}.csv"))).unwrap()
        };
        let single = ok(&volar(&d, &[&design[..], &["--case", k]].concat()));
        assert_eq!(file("twisted"), single, "case {k}");
        assert_ne!(file("twisted"), file("plain"), "case {k}");
    }
}
