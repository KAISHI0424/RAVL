//! T1112: `volar loads --polars FILE` writes the loads of the state solved
//! (and trimmed) with the section polars, the viscous loads from the
//! polars' drag.
//!
//! - testcdcl-section (direct, `tests/data/polars/section.run`): the
//!   element loads equal the plain CSV's byte for byte, every viscous
//!   line differs (its strip's polar drag instead of the CDCL); the force
//!   resultant over Sref is -1/2 of `volar solve --polars --json`'s CX
//!   and CZ (the image half is not written) to 1e-12.
//! - test.avl (`tests/data/polars/test.run`, elevator trimmed for Cm 0
//!   with the polars): the resultant over Sref is minus the polar trim's
//!   CX, CY and CZ to 1e-12 (no symmetry plane), while the plain CSV's
//!   resultant is not; the clamp warning is `solve`'s.
//! - `--q` scales every force by q bit for bit (`q * f`).

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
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

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-loads-polars-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in ["test.avl", "sd7037.dat", "testcdcl-section.avl"] {
        std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
    }
    let data = workspace_root().join("tests/data/polars");
    std::fs::copy(data.join("section.run"), d.join("testcdcl-section.run")).unwrap();
    for f in [
        "test.run",
        "test.polars",
        "section.polars",
        "root.csv",
        "tip.csv",
    ] {
        std::fs::copy(data.join(f), d.join(f)).unwrap();
    }
    d
}

fn ok(dir: &Path, args: &[&str]) -> (String, String) {
    let out = volar(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        text(&out.stderr)
    );
    (text(&out.stdout), text(&out.stderr))
}

/// The CSV's lines after the header, split at the commas.
fn rows(csv: &str) -> Vec<Vec<String>> {
    let mut lines = csv.lines();
    assert_eq!(
        lines.next().unwrap(),
        "kind,surface_or_body,strip_or_segment,vortex,x,y,z,fx,fy,fz"
    );
    lines
        .map(|l| l.split(',').map(String::from).collect())
        .collect()
}

/// The sum of the forces.
fn resultant(rows: &[Vec<String>]) -> [f64; 3] {
    let mut f = [0.0; 3];
    for r in rows {
        for k in 0..3 {
            f[k] += r[7 + k].parse::<f64>().unwrap();
        }
    }
    f
}

/// `volar solve --json` with `args`: totals CX, CY, CZ and Sref.
fn totals(dir: &Path, args: &[&str]) -> ([f64; 3], f64) {
    let (out, _) = ok(dir, &[&["solve", "--json"][..], args].concat());
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let t = &v["cases"][0]["totals"];
    let c = |k: &str| t[k].as_f64().unwrap();
    (
        [c("CX"), c("CY"), c("CZ")],
        v["cases"][0]["reference"]["Sref"].as_f64().unwrap(),
    )
}

fn close(a: f64, b: f64, scale: f64) -> bool {
    (a - b).abs() <= 1e-12 * scale
}

#[test]
fn direct_case_changes_only_the_viscous_loads() {
    let d = scratch("direct");
    let polar = ["testcdcl-section.avl", "--polars", "section.polars"];
    let (with, err) = ok(&d, &[&["loads"][..], &polar].concat());
    assert_eq!(err, "");
    let (plain, _) = ok(&d, &["loads", "testcdcl-section.avl"]);
    let (with, plain) = (rows(&with), rows(&plain));
    assert_eq!(with.len(), plain.len());
    let mut viscous = 0;
    for (w, p) in with.iter().zip(&plain) {
        assert_eq!(w[..7], p[..7]);
        if w[0] == "viscous" {
            viscous += 1;
            assert_ne!(w[7..], p[7..], "{w:?}");
        } else {
            assert_eq!(w, p);
        }
    }
    assert_eq!(viscous, 10);
    let (cf, sref) = totals(&d, &polar);
    let f = resultant(&with);
    let peak = cf.iter().fold(0.0f64, |m, c| m.max(c.abs()));
    // The written half's side force is the image's, opposite.
    for k in [0, 2] {
        assert!(close(f[k] / sref, -0.5 * cf[k], peak), "{k}: {f:?} {cf:?}");
    }
}

#[test]
fn trimmed_case_loads_balance_the_polar_trim() {
    let d = scratch("trim");
    let polar = ["test.avl", "--polars", "test.polars"];
    let (with, err) = ok(&d, &[&["loads"][..], &polar].concat());
    let (_, solve_err) = ok(&d, &[&["solve"][..], &polar].concat());
    assert_eq!(err.replace("volar loads", "volar solve"), solve_err);
    assert!(err.contains("section polars read past"), "{err}");
    let (cf, sref) = totals(&d, &polar);
    let peak = cf.iter().fold(0.0f64, |m, c| m.max(c.abs()));
    let f = resultant(&rows(&with));
    for k in 0..3 {
        assert!(close(f[k] / sref, -cf[k], peak), "{k}: {f:?} {cf:?}");
    }
    // The plain loads (another trimmed state) do not balance it.
    let (plain, _) = ok(&d, &["loads", "test.avl"]);
    let g = resultant(&rows(&plain));
    assert!(!close(g[0] / sref, -cf[0], peak), "{g:?} {cf:?}");

    // --q multiplies each force.
    let (scaled, _) = ok(&d, &[&["loads", "--q", "250"][..], &polar].concat());
    for (s, w) in rows(&scaled).iter().zip(rows(&with)) {
        assert_eq!(s[..7], w[..7]);
        for k in 7..10 {
            let want = 250.0 * w[k].parse::<f64>().unwrap();
            assert_eq!(s[k].parse::<f64>().unwrap(), want, "{s:?}");
        }
    }
}
