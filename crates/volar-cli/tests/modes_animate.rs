//! T1014: `volar modes --animate DIR` writes each mode's animation frames
//! of one run case (`volar_aero::mode_animation`) as
//! `volar_dyn::animation::frames_csv` files and lists them.
//!
//! - plane (and b737) case 1: `DIR/<name>_mode<k>.csv` equal
//!   `frames_csv` of `mode_animation`'s frames (fresh session, MODE's
//!   default `T` settings) byte for byte, one file per mode and nothing
//!   else in DIR; stdout lists `<file>  <mode name>` as `mode_infos`
//!   names them, in order. A missing DIR is made.
//! - A DIR that can't be made (a path under a regular file) exits 1 with
//!   the OS message and the path; more than one run case asked for exits
//!   1 with the exact message; `--animate` with `--json`, `--table` or
//!   `--eig` is clap's error (exit code 2).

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
    let d = std::env::temp_dir().join(format!("volar-animate-{tag}-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn the_files_are_the_librarys_frames() {
    let runs = runs_dir();
    for name in ["plane", "b737"] {
        let path = runs.join(format!("{name}.avl"));
        let case = volar_io::case::load(&path).unwrap();
        let latin1 = volar_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
        let mesh = Mesh::from_avl(&case.avl, &runs, latin1).unwrap();
        let unitl = volar_io::mass::read_mass_file(&runs.join(format!("{name}.mass")))
            .unwrap()
            .length_unit
            .value;
        let anim = mode_animation(
            &mut Session::new(),
            &case.avl,
            &mesh,
            &case.run,
            (0, &[]),
            unitl,
            &ModeSession::default(),
        )
        .unwrap();
        assert!(anim.frames.len() >= 8, "{name}");
        // DIR does not exist yet: it is made, nested.
        let dir = scratch(name).join("frames");
        let d = dir.to_str().unwrap();
        let out = volar(
            &runs,
            &[
                "modes",
                &format!("{name}.avl"),
                "--case",
                "1",
                "--animate",
                d,
            ],
        );
        assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
        assert_eq!(text(&out.stderr), "");
        let mut expected = String::new();
        for (k, (frames, info)) in anim.frames.iter().zip(&anim.infos).enumerate() {
            let file = dir.join(format!("{name}_mode{}.csv", k + 1));
            assert_eq!(
                std::fs::read_to_string(&file).unwrap(),
                frames_csv(frames),
                "{name} mode {}",
                k + 1
            );
            expected.push_str(&format!("{}  {}\n", file.display(), info.name.label()));
        }
        assert_eq!(text(&out.stdout), expected, "{name}");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), anim.frames.len());
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }
}

#[test]
fn plane_names_its_modes() {
    let runs = runs_dir();
    let dir = scratch("names");
    let out = volar(
        &runs,
        &["modes", "plane.avl", "--animate", dir.to_str().unwrap()],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let names: Vec<String> = text(&out.stdout)
        .lines()
        .map(|l| l.split_once("  ").unwrap().1.to_string())
        .collect();
    for want in ["short period", "phugoid", "Dutch roll", "roll", "spiral"] {
        assert!(names.iter().any(|n| n == want), "{want}: {names:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn refusals() {
    let runs = runs_dir();
    // A DIR under a regular file can't be made.
    let base = scratch("blocked");
    std::fs::create_dir_all(&base).unwrap();
    let file = base.join("file");
    std::fs::write(&file, "x").unwrap();
    let bad = file.join("frames");
    let os = std::fs::create_dir_all(&bad).unwrap_err();
    let out = volar(
        &runs,
        &["modes", "plane.avl", "--animate", bad.to_str().unwrap()],
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(
        text(&out.stderr),
        format!("volar modes: can't make {}: {os}\n", bad.display())
    );
    std::fs::remove_dir_all(&base).unwrap();

    // More than one run case.
    let dir = scratch("many");
    let n = match volar_io::case::load(&runs.join("bd.avl")).unwrap().run {
        volar_io::case::RunFile::Read { tables, .. } => tables.nrun,
        _ => panic!("bd has a run file"),
    };
    assert!(n > 1);
    for case in ["all", "1,2"] {
        let out = volar(
            &runs,
            &[
                "modes",
                "bd.avl",
                "--case",
                case,
                "--animate",
                dir.to_str().unwrap(),
            ],
        );
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(text(&out.stdout), "");
        assert_eq!(
            text(&out.stderr),
            format!(
                "volar modes: --animate writes the modes of one run case: give --case N \
                 (bd.run has {n} run cases)\n"
            )
        );
    }
    assert!(!dir.exists());

    for other in [&["--json"][..], &["--table"], &["--eig", "x.eig"]] {
        let mut args = vec!["modes", "plane.avl", "--animate", "frames"];
        args.extend_from_slice(other);
        let out = volar(&runs, &args);
        assert_eq!(out.status.code(), Some(2), "{other:?}");
        assert!(
            text(&out.stderr)
                .starts_with("error: the argument '--animate <DIR>' cannot be used with"),
            "{}",
            text(&out.stderr)
        );
    }
}
