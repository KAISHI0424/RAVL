//! T2552: `volar stl --flat-thickness FRACTION`.
//!
//! - b737 and bd: no surface is left out, the solids and their triangle
//!   counts are exactly the listed ones, every solid read back is closed,
//!   and the solids of the default file are there unchanged.
//! - `--chord-points` and `--sharp-te` apply to the added solids too.
//! - Bad fractions are usage errors (exit 2) with the exact text.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_geom::watertight::check;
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
        std::env::temp_dir().join(format!("volar-stlflat-{}-{tag}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The solids of `volar stl --ascii ARGS`, and its stderr.
fn ascii(name: &str, args: &[&str], out: &Path) -> (Vec<volar_io::stl::ReadSolid>, String) {
    let _ = std::fs::remove_file(out);
    let o = out.display().to_string();
    let mut all = vec!["stl", "-q", name, "--ascii", "-o", &o];
    all.extend_from_slice(args);
    let r = volar(&runs_dir(), &all);
    assert_eq!(r.status.code(), Some(0), "{}", text(&r.stderr));
    let solids = volar_io::stl::read_ascii(&std::fs::read_to_string(out).unwrap()).unwrap();
    (solids, text(&r.stderr))
}

fn one_sample(name: &str, want: &[(&str, usize)], skipped: usize) {
    let dir = scratch(name);
    let out = dir.join("s.stl");
    let (old, err) = ascii(name, &[], &out);
    assert_eq!(err.matches("has no thickness").count(), skipped, "{err}");
    let (new, err) = ascii(name, &["--flat-thickness", "0.12"], &out);
    let total: usize = want.iter().map(|w| w.1).sum();
    assert_eq!(
        err,
        format!(
            "volar stl: wrote {}: {} solids, {total} triangles\n",
            out.display(),
            want.len()
        )
    );
    let got: Vec<(&str, usize)> = new
        .iter()
        .map(|s| (s.name.as_str(), s.facets.len()))
        .collect();
    assert_eq!(got, want);
    for s in &new {
        let t: Vec<_> = s.facets.iter().map(|f| f.triangle).collect();
        assert!(check(&t).unwrap().volume > 0.0, "{name} {}", s.name);
    }
    for s in &old {
        assert!(new.contains(s), "{name} {}", s.name);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn b737() {
    let want = [
        ("Wing", 1382),
        ("Wing_YDUP", 1382),
        ("Stab", 1382),
        ("Fin", 590),
        ("Fuselage_H", 2174),
        ("Fuselage_V_Bottom", 1184),
        ("Fuselage_V_Top", 1184),
        ("Nacelle", 2570),
        ("Nacelle_YDUP", 2570),
    ];
    one_sample("b737.avl", &want, 6);
}

#[test]
fn bd() {
    let want = [
        ("WING", 2174),
        ("Horizontal_tail", 590),
        ("Vertical_tail", 590),
        ("Fuse_pod", 528),
    ];
    one_sample("bd.avl", &want, 2);
}

/// The other mesh options reach the surfaces that were left out.
#[test]
fn with_the_other_options() {
    let dir = scratch("other");
    let out = dir.join("s.stl");
    let args = ["--flat-thickness", "0.12", "--chord-points", "9"];
    let (s, _) = ascii("bd.avl", &args, &out);
    let count = |s: &[volar_io::stl::ReadSolid]| s[2].facets.len();
    // Three sections of 9 points: in each of the two bays, 8 panels on each
    // side and the blunt trailing edge's strip make 17 quads; each of the
    // two end caps, a polygon of 17 points, has 15 triangles.
    assert_eq!(
        (s[2].name.as_str(), count(&s)),
        ("Vertical_tail", 2 * 34 + 2 * 15)
    );
    let (s, _) = ascii(
        "bd.avl",
        &[&args[..], &["--sharp-te", "0.01"]].concat(),
        &out,
    );
    // The strips go, and a point of each cap.
    assert_eq!(
        (s[2].name.as_str(), count(&s)),
        ("Vertical_tail", 2 * 32 + 2 * 14)
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn bad_fractions() {
    for value in ["0", "-0.1", "1.01", "NaN", "inf", "x", ""] {
        let arg = format!("--flat-thickness={value}");
        let r = volar(&runs_dir(), &["stl", "bd.avl", &arg]);
        assert_eq!(r.status.code(), Some(2), "{value}");
        let want = format!(
            "error: invalid value '{value}' for '--flat-thickness <FRACTION>': must be a number \
             above 0 and at most 1 (a fraction of the chord)"
        );
        assert_eq!(text(&r.stderr).lines().next(), Some(want.as_str()));
        assert!(!runs_dir().join("bd.stl").exists());
    }
}
