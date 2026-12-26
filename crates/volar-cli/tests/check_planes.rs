//! T3129: `volar check` notes a file with both symmetry planes on, whose
//! listed slopes of `CDff` and `e` AVL gets wrong (T2779).
//!
//! - testdes above a ground plane and below a free surface: the exact line
//!   and the JSON key; none with one plane.
//! - What each kind of variable adds; none without any.
//! - The slopes it names are those `volar derivs` lists; the sample greff
//!   has the note, and its listed slopes are off as it says, right with one
//!   plane.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::{Value, json};
use volar_testdata::runs_dir;

fn volar(dir: &Path, args: &[&str]) -> String {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{args:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-check-planes-{}-{tag}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The note of `m.avl` in `dir`, and `--json`'s `slopes_off`.
fn note(dir: &Path) -> (Option<String>, Option<Value>) {
    let out = volar(dir, &["check", "m.avl"]);
    let lines: Vec<&str> = out.lines().filter(|l| l.contains("iZsym are")).collect();
    assert!(lines.len() <= 1, "{out}");
    let v: Value = serde_json::from_str(&volar(dir, &["check", "--json", "m.avl"])).unwrap();
    let line = lines.first().map(ToString::to_string);
    (line, v.get("slopes_off").cloned())
}

fn text(whose: &str, names: &str) -> String {
    format!(
        "m.avl: note: iYsym and iZsym are both on: the slopes of CDff and e with {whose} \
         ({names}) are off, as in AVL; every other number holds (docs/ground-effect.md)"
    )
}

#[test]
fn testdes_with_one_and_both_planes() {
    let sample = std::fs::read_to_string(runs_dir().join("testdes.avl")).unwrap();
    let flags = " 1       0       0.0";
    assert_eq!(sample.matches(flags).count(), 1);
    let dir = folder("testdes");
    let of = |new: &str| {
        std::fs::write(dir.join("m.avl"), sample.replace(flags, new)).unwrap();
        note(&dir)
    };
    let want = (
        Some(text("design variables", "CDffg*, eg*")),
        Some(json!(["CDffg", "eg"])),
    );
    // Any number but 0 is a plane, whatever its sign.
    for both in ["1 1 -0.5", "1 -1 -0.5", "-1 1 -0.5", "2 3 -0.5"] {
        assert_eq!(of(both), want, "{both}");
    }
    for one in [flags, "0 1 -0.5", "0 -1 -0.5", "0 0 0"] {
        assert_eq!(of(one), (None, None), "{one}");
    }
    // After the line that says the file loads.
    of("1 1 -0.5");
    let out = volar(&dir, &["check", "m.avl"]);
    let lines: Vec<&str> = out.lines().collect();
    let at = lines.iter().position(|l| l.contains("iZsym are")).unwrap();
    assert!(lines[at - 1].contains(": loaded, "), "{out}");
    // The document it names has the section.
    let doc = volar_testdata::doc_text("docs/ground-effect.md");
    assert!(doc.contains("## Both symmetry planes at once"));
    assert!(doc.contains("`CDffd*`, `CDffg*`") && doc.contains("`ed*`, `eg*`"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn each_kind_of_variable() {
    let dir = folder("kinds");
    let control = "CONTROL\nflap 1. 0.7 0. 0. 0. 1.\n";
    let design = "DESIGN\ntwist 1.\n";
    for (extra, want) in [
        (String::new(), (None, None)),
        (
            control.to_string(),
            (
                Some(text("controls", "CDffd*, ed*")),
                Some(json!(["CDffd", "ed"])),
            ),
        ),
        (
            format!("{control}{design}"),
            (
                Some(text(
                    "controls and design variables",
                    "CDffd*, ed*, CDffg*, eg*",
                )),
                Some(json!(["CDffd", "ed", "CDffg", "eg"])),
            ),
        ),
    ] {
        let mut m = String::from("Half\n0.0\n1 1 -1.0\n10. 1. 10.\n0. 0. 0.\n0.\n");
        m += "SURFACE\nWing\n4 1. 6 1.\n";
        for y in [0, 5] {
            m += &format!("SECTION\n0. {y}. 0. 1. 0.\n{extra}");
        }
        std::fs::write(dir.join("m.avl"), m).unwrap();
        assert_eq!(note(&dir), want, "{extra}");
    }
    // The names are the listing's own.
    let listing = volar(&dir, &["derivs", "m.avl", "-q"]);
    for name in ["CDffd", "ed", "CDffg", "eg"] {
        let named = |l: &str| l.split_whitespace().any(|w| w == format!("{name}01"));
        assert!(listing.lines().any(named), "{name}: {listing}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// greff, a half wing above the ground: what the note says holds.
#[test]
fn greffs_listed_slopes_are_off() {
    let runs = runs_dir();
    let dir = folder("greff");
    let sample = std::fs::read_to_string(runs.join("greff.avl")).unwrap();
    let flags = " 1       1       -0.05";
    assert_eq!(sample.matches(flags).count(), 1);
    let json = |args: &[&str]| -> Value {
        let mut a = args.to_vec();
        a.extend(["m.avl", "--json", "-q", "--alpha", "2"]);
        serde_json::from_str(&volar(&dir, &a)).unwrap()
    };
    // The listed slopes of CDff and e with flap1 against central differences.
    let ratios = || {
        let c = json(&["derivs"])["cases"][0]["controls"][0].clone();
        assert_eq!(c["name"], "flap1");
        let at = |deg: &str| {
            let set = format!("flap1={deg}");
            let v = json(&["solve", "--control", &set]);
            ["CDff", "e"].map(|k| v["cases"][0]["totals"][k].as_f64().unwrap())
        };
        let (up, down) = (at("0.0002"), at("-0.0002"));
        ["CDff", "e"].map(|k| {
            let i = usize::from(k == "e");
            c[k].as_f64().unwrap() / ((up[i] - down[i]) / 0.0004) - 1.0
        })
    };
    std::fs::write(dir.join("m.avl"), &sample).unwrap();
    let want = (
        Some(text("controls", "CDffd*, ed*")),
        Some(json!(["CDffd", "ed"])),
    );
    assert_eq!(note(&dir), want);
    let off = ratios();
    eprintln!("both planes: {off:?}");
    assert!(off.iter().all(|r| r.abs() > 0.01), "{off:?}");
    for one in [" 1       0       -0.05", " 0       1       -0.05"] {
        std::fs::write(dir.join("m.avl"), sample.replace(flags, one)).unwrap();
        assert_eq!(note(&dir), (None, None));
        let right = ratios();
        eprintln!("{one}: {right:?}");
        assert!(right.iter().all(|r| r.abs() < 2e-6), "{one}: {right:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
