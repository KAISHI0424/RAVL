//! T1206: `ravl polars --design NAME=VAL` sweeps with the design
//! variables' changes (AVL's DELDES), through
//! `PolarSession::strip_polars_csv_for_with`.
//!
//! - A temp copy of testcdcl-section with a `DESIGN twist 1.0` line on its
//!   tip section (direct run case, tests/data/polars' section files): the
//!   CSV with `--design twist=2` and with `--design twist=-1.5` equals the
//!   library call with that DELDES byte for byte, and differs from the
//!   sweep without the option; `--design twist=0` equals the plain sweep.
//! - An unknown name is one error line listing the design variables, exit
//!   code 1, nothing on stdout; a case without design variables says it
//!   has none.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use ravl_aero::polar::PolarSession;
use ravl_aero::{AxisOptions, OperatingPoint, Prepared};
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

/// testcdcl-section and a copy `twist.avl` with a DESIGN line on the tip
/// section, each with the section run and side files.
fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ravl-polars-design-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let avl = std::fs::read_to_string(runs_dir().join("testcdcl-section.avl")).unwrap();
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
    let case = ravl_io::case::load(&dir.join("twist.avl")).unwrap();
    let mesh = Mesh::from_avl(&case.avl, dir, false).unwrap();
    assert_eq!(mesh.n_designs, 1);
    let session = PolarSession::for_case(&case, &mesh, 0).unwrap().unwrap();
    let base = ravl_aero::operating_point(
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
    ravl(dir, &args)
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
        "ravl polars: --design camber=1: twist.avl has no design variable named \"camber\" \
         (its design variables: twist)\n"
    );
    let out = sweep(&d, "testcdcl-section", &["--design", "twist=1"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(
        text(&out.stderr),
        "ravl polars: --design twist=1: testcdcl-section.avl has no design variable named \
         \"twist\" (it has none)\n"
    );
}
