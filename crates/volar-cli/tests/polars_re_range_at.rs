//! T1574: `volar polars --json`'s `re_range_at` names the strip, surface
//! and sections at each end of `re_range`, so the tables to extend are
//! known.
//!
//! - test.avl (tests/data/polars) and b737 (tests/data/polars-b737): the
//!   named strips' Reynolds numbers equal the range's ends bit for bit,
//!   each is the first strip with that number, and its surface and
//!   sections are the ones whose span the strip lies in (read back from
//!   the .avl file and `volar solve --json`'s strips).
//! - A side file with a table on one of a strip's two sections names that
//!   one only.
//! - `--strips` names strips among those printed; without a table on any
//!   printed strip both keys are null.
//! - T2656: `volar check --polars FILE --solve`'s note names the same
//!   strips, surfaces and sections as the JSON, on test.avl, b737 and the
//!   side file with one table per strip.
//! - T2659: each case of `solve`, `derivs`, `hinge`, `shear`, `trim` and
//!   `run --json` holds the same `re_range_at`; null without a table on any
//!   strip, absent without `--polars`. T2662: and so does `loads --json`.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::{Value, json};
use volar_testdata::{runs_dir, workspace_root};

fn volar(dir: &Path, args: &[&str]) -> Value {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{args:?}: {err}");
    serde_json::from_slice(&out.stdout).unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-polars-range-at-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in [
        "test.avl",
        "sd7037.dat",
        "b737.avl",
        "b737.run",
        "b737.mass",
    ] {
        std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
    }
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "dat") {
            std::fs::copy(&p, d.join(p.file_name().unwrap())).unwrap();
        }
    }
    let data = workspace_root().join("tests/data");
    for f in ["test.run", "test.polars", "root.csv", "tip.csv"] {
        std::fs::copy(data.join("polars").join(f), d.join(f)).unwrap();
    }
    std::fs::copy(data.join("polars-b737/b737.polars"), d.join("b737.polars")).unwrap();
    d
}

/// Checks `v`'s two ends against its own strips.
fn check(v: &Value) {
    for (k, end) in ["low", "high"].into_iter().enumerate() {
        let at = &v["re_range_at"][end];
        for a in v["alphas"].as_array().unwrap() {
            let strips = a["strips"].as_array().unwrap();
            let first = strips
                .iter()
                .find(|s| !s["table_cd"].is_null() && s["re"] == v["re_range"][k])
                .unwrap();
            assert_eq!(first["strip"], at["strip"], "{end}");
        }
    }
}

#[test]
fn the_ends_name_their_strip_surface_and_sections() {
    let d = scratch("ends");
    for (name, want) in [
        (
            "test",
            json!({
                "low": {"strip": 30, "surface": "H-stab", "sections": [1, 2]},
                "high": {"strip": 1, "surface": "Wing", "sections": [1, 2]},
            }),
        ),
        (
            "b737",
            json!({
                "low": {"strip": 26, "surface": "Wing", "sections": [6, 7]},
                "high": {"strip": 1, "surface": "Wing", "sections": [1, 2]},
            }),
        ),
    ] {
        let file = format!("{name}.avl");
        let v = volar(&d, &["polars", &file, "--alpha=0,6", "--json", "-q"]);
        assert_eq!(v["re_range_at"], want, "{name}");
        check(&v);
        // The strip lies between the two sections of that surface.
        let avl =
            volar_io::avl::parse_avl(&std::fs::read_to_string(d.join(&file)).unwrap()).unwrap();
        let solved = volar(&d, &["solve", &file, "--json", "-q"]);
        let surfaces = solved["cases"][0]["surfaces"].as_array().unwrap();
        for end in ["low", "high"] {
            let at = &v["re_range_at"][end];
            let of = |s: &&Value| {
                let strips = s["strips"].as_array().unwrap();
                strips.iter().any(|t| t["number"] == at["strip"])
            };
            let surface = surfaces.iter().find(of).unwrap();
            assert_eq!(surface["name"], at["surface"], "{name} {end}");
            let strips = surface["strips"].as_array().unwrap();
            let strip = strips.iter().find(|t| t["number"] == at["strip"]).unwrap();
            let y = strip["Yle"].as_f64().unwrap();
            let own = avl
                .surfaces
                .iter()
                .find(|s| s.name == at["surface"].as_str().unwrap())
                .unwrap();
            assert_eq!(own.translate[1], 0.0);
            let i = at["sections"][0].as_u64().unwrap() as usize - 1;
            let scale = own.scale[1];
            let edge = |i: usize| scale * own.sections[i].xle[1];
            assert!(edge(i) < y && y < edge(i + 1), "{name} {end}: {y}");
        }
    }
}

#[test]
fn one_table_and_chosen_strips() {
    let d = scratch("one");
    // The tables on the wing's root and the tail's tip only.
    std::fs::write(
        d.join("some.polars"),
        "Wing, 1, root.csv\nH-stab, 2, tip.csv\n",
    )
    .unwrap();
    let base = [
        "polars",
        "test.avl",
        "--alpha=0,6",
        "--json",
        "-q",
        "--polars",
        "some.polars",
    ];
    let v = volar(&d, &base);
    check(&v);
    assert_eq!(v["re_range_at"]["high"]["sections"], json!([1]));
    assert_eq!(v["re_range_at"]["low"]["sections"], json!([2]));
    assert_eq!(v["re_range_at"]["low"]["surface"], "H-stab");
    // Among the strips printed: 3 and 9 lie on the wing.
    let v = volar(&d, &[&base[..], &["--strips", "9,3"]].concat());
    check(&v);
    assert_eq!(v["re_range_at"]["high"]["strip"], 3);
    assert_eq!(v["re_range_at"]["low"]["strip"], 9);
    // The fin has no table: strip 37 on.
    let v = volar(&d, &[&base[..], &["--strips", "37"]].concat());
    assert_eq!(v["re_range"], Value::Null);
    assert_eq!(v["re_range_at"], Value::Null);
}

/// `volar check FILE.avl --polars SIDE --solve`'s one `re_range` line.
fn check_note(dir: &Path, name: &str, side: &str) -> String {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(["check", &format!("{name}.avl"), "--polars", side, "--solve"])
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = text.lines().filter(|l| l.contains("re_range")).collect();
    assert!(!lines.is_empty(), "{text}");
    lines[0].to_string()
}

#[test]
fn checks_note_names_the_same_ends() {
    let d = scratch("check");
    std::fs::write(
        d.join("some.polars"),
        "Wing, 1, root.csv\nH-stab, 2, tip.csv\n",
    )
    .unwrap();
    let mut single = 0;
    for (name, side) in [
        ("test", "test.polars"),
        ("test", "some.polars"),
        ("b737", "b737.polars"),
    ] {
        let file = format!("{name}.avl");
        let v = volar(
            &d,
            &[
                "polars",
                &file,
                "--alpha=0",
                "--json",
                "-q",
                "--polars",
                side,
            ],
        );
        let end = |end: &str| {
            let at = &v["re_range_at"][end];
            let secs: Vec<u64> = at["sections"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s.as_u64().unwrap())
                .collect();
            let secs = match secs[..] {
                [a] => format!("section {a}"),
                [a, b] => format!("sections {a} and {b}"),
                _ => panic!("{secs:?}"),
            };
            format!(
                "strip {}, {} {secs}",
                at["strip"],
                at["surface"].as_str().unwrap()
            )
        };
        let (low, high) = (end("low"), end("high"));
        single += usize::from(low.contains("section ")) + usize::from(high.contains("section "));
        assert_eq!(
            check_note(&d, name, side),
            format!(
                "{file}: run case 1: note: re_range: Re {} to Re {} over the strips with a \
                 polar (lowest: {low}; highest: {high})",
                v["re_range"][0].as_f64().unwrap(),
                v["re_range"][1].as_f64().unwrap()
            ),
            "{side}"
        );
    }
    assert_eq!(single, 2, "one table per strip names one section");
}

#[test]
fn every_listings_json_names_the_same_ends() {
    let d = scratch("listings");
    std::fs::write(d.join("none.polars"), "# no table\n").unwrap();
    for (name, side) in [("test", "test.polars"), ("b737", "b737.polars")] {
        let file = format!("{name}.avl");
        let cases = format!("{name}.run");
        let want = volar(&d, &["polars", &file, "--alpha=0", "--json", "-q"]);
        let want = &want["re_range_at"];
        assert!(want["low"]["strip"].is_u64());
        for cmd in ["solve", "derivs", "hinge", "shear", "trim", "run", "loads"] {
            let run = |side: Option<&str>| {
                // `volar run` takes the run-case file.
                let model = if cmd == "run" { &cases } else { &file };
                let mut args = vec![cmd, model, "--json"];
                if let Some(s) = side {
                    args.extend(["--polars", s]);
                }
                let v = volar(&d, &args);
                // `volar loads --json` is one case's object.
                if cmd == "loads" {
                    v
                } else {
                    v["cases"][0].clone()
                }
            };
            let got = run(Some(side));
            assert_eq!(&got["re_range_at"], want, "{cmd} {name}");
            assert!(got["re_range"].is_array(), "{cmd} {name}");
            // The other two on the small model alone.
            if name != "test" {
                continue;
            }
            let none = run(Some("none.polars"));
            assert_eq!(none.get("re_range_at"), Some(&Value::Null), "{cmd} {name}");
            assert!(run(None).get("re_range_at").is_none(), "{cmd} {name}");
        }
    }
}
