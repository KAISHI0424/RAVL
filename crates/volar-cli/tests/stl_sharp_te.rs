//! T668: `volar stl --sharp-te FRACTION`.
//!
//! - On every sample, `--sharp-te 0.01` (alone and with `--chord-points 9`)
//!   writes the library's solids built with the same `MeshOptions`, byte
//!   for byte; `--sharp-te 0` writes the default file (no gap is at most 0).
//! - b737 (two wing solids) and bd (a wing and a body): only the wing
//!   solids differ from the default, each equal to the library's sharpened
//!   mesh (`CaseSolids::with_sharp_trailing_edges`) bit for bit, and with
//!   fewer triangles; bd's body is untouched.
//! - Bad fractions are usage errors (exit 2) with the exact text.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_geom::loft::MeshOptions;
use volar_geom::solids::{CaseSolids, SolidKind, case_solids};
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
    String::from_utf8(b.to_vec()).unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volar-stlte-{}-{tag}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn samples() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(runs_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    names
}

/// The library's solids for `name` with `options` (None: the default).
fn expected(name: &str, options: Option<MeshOptions>) -> CaseSolids {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(name)).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
    let mut c = case_solids(&file, &dir, latin1, 24).unwrap();
    if let Some(o) = options {
        c = c.with_wing_options(&file, &dir, &o).unwrap();
    }
    c.with_touching_pairs_merged(&file)
}

fn run_stl(name: &str, args: &[&str], out: &Path) -> (Option<Vec<u8>>, String, i32) {
    let _ = std::fs::remove_file(out);
    let o = out.display().to_string();
    let mut all = vec!["stl", name];
    all.extend_from_slice(args);
    all.extend_from_slice(&["-o", &o]);
    let r = volar(&runs_dir(), &all);
    assert!(r.stdout.is_empty());
    (
        std::fs::read(out).ok(),
        text(&r.stderr),
        r.status.code().unwrap(),
    )
}

#[test]
fn every_sample_is_the_librarys() {
    let dir = scratch("all");
    let out = dir.join("s.stl");
    let mut written = 0;
    let mut changed = 0;
    for name in samples() {
        let (default, default_err, default_code) = run_stl(&name, &[], &out);
        // A zero fraction closes nothing.
        let (zero, zero_err, zero_code) = run_stl(&name, &["--sharp-te", "0"], &out);
        assert_eq!(
            (&zero, &zero_err, zero_code),
            (&default, &default_err, default_code),
            "{name}"
        );
        let Some(default) = default else {
            continue;
        };
        let sharp = MeshOptions {
            sharp_te: Some(0.01),
            ..MeshOptions::default()
        };
        let (bytes, err, code) = run_stl(&name, &["--sharp-te", "0.01"], &out);
        assert_eq!(code, 0, "{name}: {err}");
        let c = expected(&name, Some(sharp));
        let bytes = bytes.unwrap();
        assert_eq!(bytes, c.binary_stl().unwrap(), "{name}");
        assert!(c.f32_collapsed().is_empty(), "{name}");
        changed += usize::from(bytes != default);

        let both = MeshOptions {
            chord_points: Some(9),
            sharp_te: Some(0.01),
            ..MeshOptions::default()
        };
        let (bytes, err, code) =
            run_stl(&name, &["--sharp-te", "0.01", "--chord-points", "9"], &out);
        assert_eq!(code, 0, "{name}: {err}");
        assert_eq!(
            bytes.unwrap(),
            expected(&name, Some(both)).binary_stl().unwrap(),
            "{name}"
        );
        written += 1;
    }
    assert_eq!(written, 24);
    // Samples with a blunt trailing edge within 1 % of the chord.
    assert_eq!(changed, 22);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn only_the_wings_change() {
    for (name, want_wings, want_bodies) in [("b737.avl", 2, 0), ("bd.avl", 1, 1)] {
        wings_and_bodies(name, want_wings, want_bodies);
    }
}

fn wings_and_bodies(name: &str, want_wings: usize, want_bodies: usize) {
    let dir = scratch(name);
    let out = dir.join("b.stl");
    let read = |bytes: Vec<u8>| volar_io::stl::read_ascii(&text(&bytes)).unwrap();
    let (default, _, _) = run_stl(name, &["--ascii"], &out);
    let (sharp, _, code) = run_stl(name, &["--ascii", "--sharp-te", "0.01"], &out);
    assert_eq!(code, 0);
    let (default, sharp) = (read(default.unwrap()), read(sharp.unwrap()));

    let dir_runs = runs_dir();
    let bytes = std::fs::read(dir_runs.join(name)).unwrap();
    let file = volar_geom::input::load_avl_bytes(&bytes, &dir_runs).unwrap();
    let lib = case_solids(&file, &dir_runs, volar_io::text::decode(&bytes).latin1, 24)
        .unwrap()
        .with_sharp_trailing_edges(&file, &dir_runs, 0.01)
        .unwrap()
        .with_touching_pairs_merged(&file);
    let base = expected(name, None);
    assert_eq!(lib.solids.len(), default.len());
    assert_eq!(sharp.len(), default.len());
    let (mut wings, mut bodies) = (0, 0);
    for (((d, s), l), b) in default
        .iter()
        .zip(&sharp)
        .zip(&lib.solids)
        .zip(&base.solids)
    {
        assert_eq!(d.name, s.name);
        let corners = |r: &volar_io::stl::ReadSolid| -> Vec<[[f64; 3]; 3]> {
            r.facets.iter().map(|f| f.triangle.vertices).collect()
        };
        let lib_corners: Vec<_> = l.triangles.iter().map(|t| t.vertices).collect();
        assert_eq!(corners(s), lib_corners, "{}", s.name);
        match l.kind {
            SolidKind::Surface { .. } | SolidKind::SurfaceImage { .. } => {
                assert!(s.facets.len() < d.facets.len(), "{}", s.name);
                wings += 1;
            }
            _ => {
                assert_eq!(corners(s), corners(d), "{}", s.name);
                let base_corners: Vec<_> = b.triangles.iter().map(|t| t.vertices).collect();
                assert_eq!(corners(d), base_corners, "{}", s.name);
                bodies += 1;
            }
        }
    }
    assert_eq!((wings, bodies), (want_wings, want_bodies), "{name}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn bad_fractions_are_usage_errors() {
    let dir = scratch("bad");
    let out = dir.join("x.stl");
    for value in ["-0.01", "-1", "nan", "inf", "1e999", "x", "1%", ""] {
        let arg = format!("--sharp-te={value}");
        let (bytes, err, code) = run_stl("vanilla.avl", &[&arg], &out);
        assert_eq!((bytes, code), (None, 2), "{value}");
        assert_eq!(
            err,
            format!(
                "error: invalid value '{value}' for '--sharp-te <FRACTION>': must be a finite \
                 number from 0 up (a fraction of the chord)\n\nFor more information, try '--help'.\n"
            ),
            "{value}"
        );
    }
    // -0 and large fractions are fractions.
    for value in ["-0", "0.5", "3"] {
        let arg = format!("--sharp-te={value}");
        let (_, err, code) = run_stl("vanilla.avl", &[&arg], &out);
        assert_eq!(code, 0, "{value}: {err}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
