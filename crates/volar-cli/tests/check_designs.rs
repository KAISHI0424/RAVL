//! T1269: `volar check --designs` lists each DESIGN line of the file: its
//! design variable, surface (number and name), section and weight.
//!
//! - Every sample `.avl` file with DESIGN lines (testdes, supra and its
//!   family, d81, d81t): the text lines and the JSON's `designs_used`
//!   equal an independent reading of the file's own text (SURFACE,
//!   SECTION and DESIGN keyword lines; a DESIGN line without a weight has
//!   weight 1) exactly.
//! - vanilla (no design variables): no lines, an empty list; without
//!   `--designs` the output is unchanged byte for byte and has no
//!   `designs_used` key.
//! - The check schema test in json_schema.rs covers the key's type.

use std::path::Path;

use assert_cmd::Command;
use volar_testdata::runs_dir;

fn volar(args: &[&str]) -> std::process::Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(runs_dir())
        .args(args)
        .output()
        .unwrap()
}

/// A design use: (name, surface number, surface name, section, weight).
type Use = (String, usize, String, usize, f64);

/// The DESIGN lines of `path` read from its text: data lines skip blanks
/// and `!`/`#` comments; a keyword is matched by its first four letters.
fn from_text(path: &Path) -> Vec<Use> {
    let bytes = std::fs::read(path).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('!') && !l.starts_with('#'))
        .collect();
    let key = |l: &str| l.get(..4).map(str::to_ascii_uppercase);
    let (mut surface, mut name, mut section) = (0, String::new(), 0);
    let mut in_surface = false;
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        match key(l).as_deref() {
            Some("SURF") => {
                surface += 1;
                name = lines[i + 1].to_string();
                section = 0;
                in_surface = true;
            }
            Some("BODY") => in_surface = false,
            Some("SECT") if in_surface => section += 1,
            Some("DESI") if in_surface => {
                let mut w = lines[i + 1].split_whitespace();
                let d = w.next().unwrap().to_string();
                let weight = w.next().map_or(1.0, |x| x.parse::<f64>().unwrap());
                out.push((d, surface, name.clone(), section, weight));
            }
            _ => {}
        }
    }
    out
}

fn samples_with_designs() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(runs_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "avl"))
        .filter(|p| {
            String::from_utf8_lossy(&std::fs::read(p).unwrap())
                .lines()
                .any(|l| l.trim_start().starts_with("DESIGN"))
        })
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn every_design_line_is_listed() {
    let names = samples_with_designs();
    assert!(names.len() >= 8, "{names:?}");
    for name in &names {
        let want = from_text(&runs_dir().join(name));
        assert!(!want.is_empty(), "{name}");
        let out = volar(&["check", name, "--designs"]);
        let text = String::from_utf8(out.stdout).unwrap();
        let lines: Vec<&str> = text
            .lines()
            .filter(|l| l.starts_with(&format!("{name}: design ")))
            .collect();
        let expected: Vec<String> = want
            .iter()
            .map(|(d, s, sn, sec, w)| {
                format!("{name}: design {d}: surface {s} ({sn}), section {sec}, weight {w}")
            })
            .collect();
        assert_eq!(lines, expected, "{name}");
        let json = volar(&["check", name, "--designs", "--json"]);
        let v: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
        let used = v["designs_used"].as_array().unwrap();
        assert_eq!(used.len(), want.len(), "{name}");
        for (u, (d, s, sn, sec, w)) in used.iter().zip(&want) {
            assert_eq!(u["name"], d.as_str(), "{name}");
            assert_eq!(u["surface"], *s, "{name}");
            assert_eq!(u["surface_name"], sn.as_str(), "{name}");
            assert_eq!(u["section"], *sec, "{name}");
            assert_eq!(u["weight"].as_f64(), Some(*w), "{name}");
        }
    }
}

#[test]
fn a_file_without_design_variables_lists_none() {
    let plain = volar(&["check", "vanilla.avl"]);
    let with = volar(&["check", "vanilla.avl", "--designs"]);
    assert_eq!(with.status.code(), Some(0));
    assert_eq!(with.stdout, plain.stdout);
    let v: serde_json::Value =
        serde_json::from_slice(&volar(&["check", "vanilla.avl", "--designs", "--json"]).stdout)
            .unwrap();
    assert_eq!(v["designs_used"], serde_json::json!([]));
    let v: serde_json::Value =
        serde_json::from_slice(&volar(&["check", "vanilla.avl", "--json"]).stdout).unwrap();
    assert!(v.get("designs_used").is_none());
}
