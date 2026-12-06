//! T193: `ravl check --json <file.avl>`, run as a user runs it, on every
//! sample and scenario file: the JSON object says what the text output says
//! (status, warnings with their lines, the Latin-1 note, surface and body
//! counts, the error with its line and column), standard error stays empty,
//! and the exit code is the same.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use ravl_testdata::workspace_root;
use serde_json::Value;

fn run(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::cargo_bin("ravl")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

fn avl_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            avl_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "avl") {
            out.push(p);
        }
    }
}

/// The number before `word` in the text summary line.
fn count_before(line: &str, words: &[&str]) -> u64 {
    let toks: Vec<&str> = line.split([' ', ',']).filter(|t| !t.is_empty()).collect();
    let i = toks.iter().position(|t| words.contains(t)).unwrap();
    toks[i - 1].parse().unwrap()
}

/// Compare `ravl check --json` with `ravl check` for `name` in `dir`.
/// Returns whether the file loaded.
fn compare(dir: &Path, name: &str) -> bool {
    let plain = run(dir, &["check", name]);
    let json = run(dir, &["check", "--json", name]);
    assert_eq!(json.status.code(), plain.status.code(), "{name}");
    assert_eq!(text(&json.stderr), "", "{name}");
    let out = text(&json.stdout);
    assert!(
        out.ends_with('\n') && out.matches('\n').count() == 1,
        "{name}: {out}"
    );
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["file"], name, "{name}");
    let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
    match v["status"].as_str().unwrap() {
        "loaded" => {
            assert_eq!(plain.status.code(), Some(0), "{name}");
            assert_eq!(
                keys,
                ["bodies", "file", "latin1", "status", "surfaces", "warnings"],
                "{name}"
            );
            let txt = text(&plain.stdout);
            let warn_prefix = format!("{name}:");
            let want: Vec<(u64, String)> = txt
                .lines()
                .filter_map(|l| {
                    let rest = l.strip_prefix(&warn_prefix)?;
                    let (line, msg) = rest.split_once(": warning: ")?;
                    Some((line.parse().ok()?, msg.to_string()))
                })
                .collect();
            let got: Vec<(u64, String)> = v["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| {
                    (
                        w["line"].as_u64().unwrap(),
                        w["message"].as_str().unwrap().to_string(),
                    )
                })
                .collect();
            assert_eq!(got, want, "{name}");
            let note = txt.contains(&format!("{name}: note: read as Latin-1"));
            assert_eq!(v["latin1"].as_bool(), Some(note), "{name}");
            let last = txt.lines().last().unwrap();
            assert!(last.starts_with(&format!("{name}: loaded, ")), "{name}");
            assert_eq!(
                v["surfaces"].as_u64(),
                Some(count_before(last, &["surface", "surfaces"])),
                "{name}"
            );
            assert_eq!(
                v["bodies"].as_u64(),
                Some(count_before(last, &["body", "bodies"])),
                "{name}"
            );
            assert_eq!(
                got.len() as u64,
                count_before(last, &["warning", "warnings"]),
                "{name}"
            );
            true
        }
        "error" => {
            assert_eq!(plain.status.code(), Some(1), "{name}");
            assert_eq!(keys, ["error", "file", "status"], "{name}");
            let e = &v["error"];
            assert_eq!(
                text(&plain.stderr),
                format!(
                    "{name}:{}:{}: error: {}\n",
                    e["line"].as_u64().unwrap(),
                    e["column"].as_u64().unwrap(),
                    e["message"].as_str().unwrap()
                ),
                "{name}"
            );
            false
        }
        s => panic!("{name}: status {s}"),
    }
}

#[test]
fn every_sample_and_scenario_file_matches_the_text_output() {
    let mut files = Vec::new();
    avl_files(&workspace_root().join("tests/data/avl-quirks"), &mut files);
    avl_files(
        &workspace_root().join("reference/avl-3.52/runs"),
        &mut files,
    );
    files.sort();
    let (mut loaded, mut refused) = (0, 0);
    for path in &files {
        let dir = path.parent().unwrap();
        let name = path.file_name().unwrap().to_str().unwrap();
        if compare(dir, name) {
            loaded += 1;
        } else {
            refused += 1;
        }
    }
    // The 551 scenario files of `check.rs` and the 55 samples.
    assert_eq!(files.len(), 606);
    assert_eq!((loaded, refused), (353 + 55, 198));
}

#[test]
fn exact_json_on_samples_and_scenarios() {
    let runs = workspace_root().join("reference/avl-3.52/runs");
    let out = run(&runs, &["check", "--json", "vanilla.avl"]);
    assert_eq!(
        text(&out.stdout),
        "{\"bodies\":0,\"file\":\"vanilla.avl\",\"latin1\":false,\"status\":\"loaded\",\
         \"surfaces\":5,\"warnings\":[]}\n"
    );
    let dir = workspace_root().join("tests/data/avl-quirks/utf8-names");
    let out = run(&dir, &["check", "--json", "l01_latin1.avl"]);
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["latin1"], true);
    let out = run(&dir, &["check", "--json", "u04_surface_split.avl"]);
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["latin1"], false);
    let w = v["warnings"].as_array().unwrap();
    // The cut name, the non-ASCII note (same line, in that order) and the
    // body without a shape file.
    let lines: Vec<u64> = w.iter().map(|w| w["line"].as_u64().unwrap()).collect();
    assert_eq!(lines, [11, 11, 19]);
    assert!(
        w[0]["message"]
            .as_str()
            .unwrap()
            .contains("cuts it inside '\u{e9}'")
    );
    assert!(
        w[1]["message"]
            .as_str()
            .unwrap()
            .starts_with("non-ASCII text")
    );
    assert!(
        w[2]["message"]
            .as_str()
            .unwrap()
            .starts_with("body 'Pod' has no usable BFILE")
    );
}

#[test]
fn unreadable_file_is_a_json_error() {
    let dir = workspace_root();
    let out = run(&dir, &["check", "--json", "no-such-file.avl"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stderr), "");
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["status"], "error");
    assert_eq!(v["error"]["line"], Value::Null);
    assert_eq!(v["error"]["column"], Value::Null);
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("can't read no-such-file.avl: ")
    );
    // The text form says the same on standard error.
    let plain = run(&dir, &["check", "no-such-file.avl"]);
    assert_eq!(
        text(&plain.stderr),
        format!("ravl check: {}\n", v["error"]["message"].as_str().unwrap())
    );
}
