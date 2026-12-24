//! T2568: `volar stl --skip NAME`.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_io::stl::{ReadSolid, read_ascii};
use volar_testdata::runs_dir;

fn volar(args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(runs_dir())
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("volar-stlskip-{}-{tag}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The solids of `volar stl -q --ascii NAME ARGS`, and its stderr.
fn ascii(name: &str, args: &[&str], out: &Path) -> (Vec<ReadSolid>, String) {
    let o = out.display().to_string();
    let r = volar(&[&["stl", "-q", "--ascii", name, "-o", &o], args].concat());
    assert_eq!(r.status.code(), Some(0), "{}", text(&r.stderr));
    let solids = read_ascii(&std::fs::read_to_string(out).unwrap()).unwrap();
    (solids, text(&r.stderr))
}

/// The others stay as they were, corner for corner and in order.
fn leaves_out(name: &str, args: &[&str], skip: &[&str], gone: &[&str]) {
    let dir = scratch(&name.replace('.', "-"));
    let out = dir.join("s.stl");
    let (all, _) = ascii(name, args, &out);
    let skips: Vec<&str> = skip.iter().flat_map(|s| ["--skip", s]).collect();
    let (some, _) = ascii(name, &[args, &skips].concat(), &out);
    for g in gone {
        assert!(all.iter().any(|s| s.name == *g), "{g}");
    }
    let want: Vec<ReadSolid> = all
        .into_iter()
        .filter(|s| !gone.contains(&s.name.as_str()))
        .collect();
    assert_eq!(some, want);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn surfaces_images_and_bodies() {
    let flat = ["--flat-thickness", "0.12"];
    leaves_out(
        "b737.avl",
        &flat,
        &["fuselage h", " Fuselage V Bottom ", "FUSELAGE V TOP"],
        &["Fuselage_H", "Fuselage_V_Bottom", "Fuselage_V_Top"],
    );
    leaves_out("bd.avl", &[], &["Fuse pod"], &["Fuse_pod"]);
    let options = ["--flat-thickness", "0.12", "--chord-points", "9"];
    leaves_out(
        "supra.avl",
        &options,
        &["Outer Wing"],
        &["Outer_Wing", "Outer_Wing_YDUP"],
    );
}

/// A surface left out by name gets no note either.
#[test]
fn no_note_for_a_named_surface() {
    let dir = scratch("note");
    let out = dir.join("s.stl");
    let (_, err) = ascii("bd.avl", &[], &out);
    assert!(err.contains("skipped surface Vertical tail"), "{err}");
    let (_, err) = ascii("bd.avl", &["--skip", "vertical tail"], &out);
    assert!(!err.contains("Vertical tail"), "{err}");
    assert!(err.contains("skipped surface Horizontal tail"), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn unknown_and_every_name() {
    let dir = scratch("bad");
    let out = dir.join("s.stl").display().to_string();
    let r = volar(&[
        "stl", "-q", "bd.avl", "-o", &out, "--skip", "Wing", "--skip", "Tail",
    ]);
    assert_eq!(r.status.code(), Some(1));
    assert_eq!(
        text(&r.stderr),
        "volar stl: bd.avl: no surface or body is named \"Tail\"; the file has: WING, \
         Horizontal tail, Vertical tail, Fuse pod\n"
    );
    let r = volar(&["stl", "-q", "vanilla.avl", "-o", &out, "--skip", "Wing"]);
    assert_eq!(r.status.code(), Some(1));
    assert!(
        text(&r.stderr)
            .ends_with("volar stl: nothing in vanilla.avl can be meshed; no STL written\n"),
        "{}",
        text(&r.stderr)
    );
    assert!(!Path::new(&out).exists());
    std::fs::remove_dir_all(&dir).unwrap();
}
