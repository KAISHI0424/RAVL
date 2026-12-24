//! T669: `volar stl --format stl|obj|vtk`.
//!
//! - On every sample, `--format obj` and `--format vtk` write the library's
//!   `CaseSolids::obj` / `CaseSolids::vtk` text byte for byte, with the same
//!   notes and summary as STL (no f32 note, which only STL needs);
//!   `--format stl` is the default file.
//! - With the other options (`--chord-points`, `--sharp-te`,
//!   `--body-points`, `--scale`) OBJ and VTK equal the library's output of
//!   the same solids.
//! - Without `-o` the file is FILE with `.obj` or `.vtk`.
//! - `--ascii` with OBJ or VTK and an unknown format are usage errors
//!   (exit 2, exact text, no file).

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_geom::loft::MeshOptions;
use volar_geom::solids::{CaseSolids, case_solids};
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
    let dir =
        std::env::temp_dir().join(format!("volar-stlfmt-{}-{tag}", volar_testdata::test_id()));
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

fn expected(name: &str, options: Option<MeshOptions>, body_points: usize) -> CaseSolids {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(name)).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
    let mut c = case_solids(&file, &dir, latin1, body_points).unwrap();
    if let Some(o) = options {
        c = c.with_wing_options(&file, &dir, &o).unwrap();
    }
    c.with_touching_pairs_merged(&file)
}

fn run_stl(dir: &Path, name: &str, args: &[&str], out: &Path) -> (Option<Vec<u8>>, String, i32) {
    let _ = std::fs::remove_file(out);
    let o = out.display().to_string();
    let mut all = vec!["stl", name];
    all.extend_from_slice(args);
    all.extend_from_slice(&["-o", &o]);
    let r = volar(dir, &all);
    assert!(r.stdout.is_empty());
    (
        std::fs::read(out).ok(),
        text(&r.stderr),
        r.status.code().unwrap(),
    )
}

#[test]
fn every_sample() {
    let dir = scratch("all");
    let out = dir.join("f.out");
    let mut written = 0;
    for name in samples() {
        let c = expected(&name, None, 24);
        let (stl, stl_err, stl_code) = run_stl(&runs_dir(), &name, &[], &out);
        let (explicit, explicit_err, _) = run_stl(&runs_dir(), &name, &["--format", "stl"], &out);
        assert_eq!((&explicit, &explicit_err), (&stl, &stl_err), "{name}");
        for (fmt, label) in [("obj", "OBJ"), ("vtk", "VTK")] {
            let (bytes, err, code) = run_stl(&runs_dir(), &name, &["--format", fmt], &out);
            assert_eq!(code, stl_code, "{name} {fmt}");
            // No sample has an f32 note, so the text is STL's but for the
            // format's name where nothing is written.
            assert_eq!(
                err,
                stl_err.replace("no STL written", &format!("no {label} written")),
                "{name} {fmt}"
            );
            match bytes {
                None => assert!(c.solids.is_empty(), "{name} {fmt}"),
                Some(b) => {
                    let want = if fmt == "obj" {
                        c.obj().unwrap()
                    } else {
                        c.vtk().unwrap()
                    };
                    assert_eq!(text(&b), want, "{name} {fmt}");
                }
            }
        }
        if !c.solids.is_empty() {
            written += 1;
        }
    }
    assert_eq!(written, 24);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn with_the_other_options() {
    let dir = scratch("opts");
    let out = dir.join("f.out");
    let options = MeshOptions {
        chord_points: Some(13),
        sharp_te: Some(0.01),
        ..MeshOptions::default()
    };
    for name in ["bd.avl", "b737.avl", "sub.avl", "vanilla.avl"] {
        let c = expected(name, Some(options), 9).scaled(0.0254).unwrap();
        for fmt in ["obj", "vtk"] {
            let (bytes, err, code) = run_stl(
                &runs_dir(),
                name,
                &[
                    "--format",
                    fmt,
                    "--chord-points",
                    "13",
                    "--sharp-te",
                    "0.01",
                    "--body-points",
                    "9",
                    "--scale",
                    "0.0254",
                    "--info",
                ],
                &out,
            );
            assert_eq!(code, 0, "{name} {fmt}: {err}");
            let want = if fmt == "obj" {
                c.obj().unwrap()
            } else {
                c.vtk().unwrap()
            };
            assert_eq!(text(&bytes.unwrap()), want, "{name} {fmt}");
            // --info works the same for every format.
            let (_, stl_err, _) = run_stl(
                &runs_dir(),
                name,
                &[
                    "--chord-points",
                    "13",
                    "--sharp-te",
                    "0.01",
                    "--body-points",
                    "9",
                    "--scale",
                    "0.0254",
                    "--info",
                ],
                &out,
            );
            assert_eq!(err, stl_err, "{name} {fmt}");
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn default_output_names() {
    let dir = scratch("default");
    for f in ["vanilla.avl", "sd7037.dat"] {
        std::fs::copy(runs_dir().join(f), dir.join(f)).unwrap();
    }
    let c = expected("vanilla.avl", None, 24);
    for (fmt, want) in [("obj", c.obj().unwrap()), ("vtk", c.vtk().unwrap())] {
        let r = volar(&dir, &["stl", "vanilla.avl", "--format", fmt]);
        assert_eq!(r.status.code(), Some(0), "{fmt}");
        assert_eq!(
            text(&r.stderr),
            format!(
                "volar stl: skipped surface H-stab: section at line 72: section has no thickness\n\
                 volar stl: skipped surface V-stab: section at line 96: section has no thickness\n\
                 volar stl: wrote vanilla.{fmt}: 1 solid, 590 triangles\n"
            )
        );
        assert_eq!(
            std::fs::read_to_string(dir.join(format!("vanilla.{fmt}"))).unwrap(),
            want
        );
    }
    assert!(!dir.join("vanilla.stl").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn usage_errors() {
    let dir = scratch("usage");
    let out = dir.join("x.out");
    for fmt in ["obj", "vtk"] {
        let (bytes, err, code) = run_stl(
            &runs_dir(),
            "vanilla.avl",
            &["--ascii", "--format", fmt],
            &out,
        );
        assert_eq!((bytes, code), (None, 2), "{fmt}");
        assert_eq!(
            err,
            format!(
                "error: --ascii is for STL output only, not --format {fmt}\n\n\
                 For more information, try '--help'.\n"
            )
        );
    }
    // Even before the file is read.
    let (_, err, code) = run_stl(
        &runs_dir(),
        "missing.avl",
        &["--ascii", "--format", "obj"],
        &out,
    );
    assert_eq!(code, 2);
    assert!(err.starts_with("error: --ascii is for STL output only"));
    for bad in ["STL", "ply", "dxf"] {
        let arg = format!("--format={bad}");
        let (bytes, err, code) = run_stl(&runs_dir(), "vanilla.avl", &[&arg], &out);
        assert_eq!((bytes, code), (None, 2), "{bad}");
        assert_eq!(
            err,
            format!(
                "error: invalid value '{bad}' for '--format <FORMAT>'\n  \
                 [possible values: stl, obj, vtk]\n\nFor more information, try '--help'.\n"
            ),
            "{bad}"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
