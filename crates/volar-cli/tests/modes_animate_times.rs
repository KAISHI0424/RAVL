//! T943: `volar modes --animate DIR --dt-frame S --movie-time S` sets the
//! MODE menu's `T` values `DTMOVIE` and `TMOVIE` of the animation.
//!
//! - plane, frame step 0.1 s over 2 s: each file equals `frames_csv` of
//!   `mode_animation` with those settings byte for byte (21 frames); the
//!   defaults (0.05 s, 10 s) give the files of a plain `--animate`.
//! - Settings that give no frames are refused before any work with
//!   `FrameError`'s exact text (exit code 1), and nothing is written.
//! - Either option without `--animate` is clap's error (exit code 2).

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_aero::{Session, mode_animation};
use volar_dyn::animation::frames_csv;
use volar_dyn::modemenu::ModeSession;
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

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-animate-times-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// plane's frames CSV of every mode with frame step `dt` over `tmax`.
fn library(dt: f64, tmax: f64) -> Vec<String> {
    let runs = runs_dir();
    let path = runs.join("plane.avl");
    let case = volar_io::case::load(&path).unwrap();
    let mesh = Mesh::from_avl(&case.avl, &runs, false).unwrap();
    let unitl = volar_io::mass::read_mass_file(&runs.join("plane.mass"))
        .unwrap()
        .length_unit
        .value;
    let mut ms = ModeSession::default();
    ms.time.settings.dt_frame = dt;
    ms.time.settings.movie_time = tmax;
    mode_animation(
        &mut Session::new(),
        &case.avl,
        &mesh,
        &case.run,
        (0, &[]),
        unitl,
        &ms,
    )
    .unwrap()
    .frames
    .iter()
    .map(|f| frames_csv(f))
    .collect()
}

fn files(dir: &Path, n: usize) -> Vec<String> {
    (1..=n)
        .map(|k| std::fs::read_to_string(dir.join(format!("plane_mode{k}.csv"))).unwrap())
        .collect()
}

#[test]
fn the_settings_reach_the_frames() {
    let runs = runs_dir();
    let want = library(0.1, 2.0);
    assert!(want.len() >= 8);
    assert!(
        want.iter().all(|f| f.lines().count() == 22),
        "header + 21 frames"
    );
    let dir = scratch("short");
    let d = dir.to_str().unwrap();
    let out = volar(
        &runs,
        &[
            "modes",
            "plane.avl",
            "--animate",
            d,
            "--dt-frame",
            "0.1",
            "--movie-time",
            "2",
        ],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(files(&dir, want.len()), want);
    std::fs::remove_dir_all(&dir).unwrap();

    // The defaults are AVL's: 0.05 s over 10 s.
    let plain = scratch("plain");
    let explicit = scratch("explicit");
    let a = volar(
        &runs,
        &["modes", "plane.avl", "--animate", plain.to_str().unwrap()],
    );
    let b = volar(
        &runs,
        &[
            "modes",
            "plane.avl",
            "--animate",
            explicit.to_str().unwrap(),
            "--dt-frame",
            "0.05",
            "--movie-time",
            "10",
        ],
    );
    assert_eq!(a.status.code(), Some(0));
    assert_eq!(b.status.code(), Some(0));
    let defaults = library(0.05, 10.0);
    assert_eq!(files(&plain, defaults.len()), defaults);
    assert_eq!(files(&explicit, defaults.len()), defaults);
    std::fs::remove_dir_all(&plain).unwrap();
    std::fs::remove_dir_all(&explicit).unwrap();
}

#[test]
fn settings_without_frames_are_refused() {
    let runs = runs_dir();
    let dir = scratch("refused");
    let d = dir.to_str().unwrap();
    for (dt, tmax, why) in [
        (
            "0",
            "10",
            "--dt-frame 0, --movie-time 10: the frame step 0 is not a positive number",
        ),
        (
            "-0.1",
            "10",
            "--dt-frame -0.1, --movie-time 10: the frame step -0.1 is not a positive number",
        ),
        (
            "NaN",
            "10",
            "--dt-frame NaN, --movie-time 10: the frame step NaN is not a positive number",
        ),
        (
            "0.05",
            "-1",
            "--dt-frame 0.05, --movie-time -1: the movie length -1 is negative or not a number",
        ),
        (
            "0.05",
            "inf",
            "--dt-frame 0.05, --movie-time inf: the movie length inf is negative or not a number",
        ),
        (
            "1e-9",
            "10",
            "--dt-frame 0.000000001, --movie-time 10: 10000000001 frames are more than 1000000",
        ),
    ] {
        let out = volar(
            &runs,
            &[
                "modes",
                "plane.avl",
                "--animate",
                d,
                "--dt-frame",
                dt,
                "--movie-time",
                tmax,
            ],
        );
        assert_eq!(out.status.code(), Some(1), "{dt} {tmax}");
        assert_eq!(text(&out.stdout), "");
        assert_eq!(text(&out.stderr), format!("volar modes: {why}\n"));
        assert!(!dir.exists(), "{dt} {tmax}");
    }
}

#[test]
fn the_settings_need_animate() {
    for opt in ["--dt-frame", "--movie-time"] {
        let out = volar(&runs_dir(), &["modes", "plane.avl", opt, "1"]);
        assert_eq!(out.status.code(), Some(2), "{opt}");
        assert!(
            text(&out.stderr).starts_with(
                "error: the following required arguments were not provided:\n  --animate <DIR>\n"
            ),
            "{}",
            text(&out.stderr)
        );
    }
}
