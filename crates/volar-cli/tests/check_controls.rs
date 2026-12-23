//! T273: `volar check --controls <file.avl>`, run as a user runs it: for every
//! sample and scenario file that loads, the output is the plain report
//! followed by exactly the variable/constraint table the reference AVL 3.52
//! printed after `LOAD` and `OPER` (`tests/data/oper-controls.txt`), byte for
//! byte. A refused file prints no table. With `--json` (T279) the list is a
//! `controls` array in the JSON object.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use volar_testdata::workspace_root;

fn run(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

/// File -> AVL's table bytes (None: AVL printed none).
fn avl_tables() -> BTreeMap<String, Option<Vec<u8>>> {
    let raw = std::fs::read(workspace_root().join("tests/data/oper-controls.txt")).unwrap();
    let mut out: BTreeMap<String, Option<Vec<u8>>> = BTreeMap::new();
    let mut current = None;
    for line in raw.split(|&b| b == b'\n').skip(1) {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix(b"== ") {
            let name = String::from_utf8(name.to_vec()).unwrap();
            out.insert(name.clone(), None);
            current = Some(name);
        } else {
            let v = out
                .get_mut(current.as_ref().unwrap())
                .unwrap()
                .get_or_insert_with(Vec::new);
            v.extend_from_slice(line);
            v.push(b'\n');
        }
    }
    out
}

fn path_of(name: &str) -> PathBuf {
    match name.strip_prefix("runs/") {
        Some(rest) => workspace_root().join("reference/avl-3.52/runs").join(rest),
        None => workspace_root().join("tests/data/avl-quirks").join(name),
    }
}

#[test]
fn check_controls_prints_avls_table_after_the_report() {
    let (mut equal, mut refused, mut volar_only) = (0, 0, 0);
    for (name, want) in avl_tables() {
        let path = path_of(&name);
        let dir = path.parent().unwrap();
        let file = path.file_name().unwrap().to_str().unwrap();
        let plain = run(dir, &["check", file]);
        let with = run(dir, &["check", "--controls", file]);
        assert_eq!(with.status.code(), plain.status.code(), "{name}");
        assert_eq!(with.stderr, plain.stderr, "{name}");
        if plain.status.code() != Some(0) {
            assert!(with.stdout.is_empty(), "{name}");
            refused += 1;
            continue;
        }
        let Some(want) = want else {
            // AVL stops on >300 airfoil points; VOLAR warns and loads.
            assert!(name.starts_with("point-limits/p_"), "{name}");
            volar_only += 1;
            continue;
        };
        let mut expect = plain.stdout.clone();
        expect.extend_from_slice(&want);
        assert_eq!(
            String::from_utf8_lossy(&with.stdout),
            String::from_utf8_lossy(&expect),
            "{name}"
        );
        assert_eq!(with.stdout, expect, "{name}");
        equal += 1;
    }
    assert_eq!((equal, refused, volar_only), (442, 202, 10));
}

/// Text of AVL's bytes the way `--json` writes names: Latin-1 for a file
/// read as Latin-1, else UTF-8 with a character cut at the end dropped.
fn text_of(b: &[u8], latin1: bool) -> String {
    let s: String = if latin1 {
        b.iter().map(|&c| char::from(c)).collect()
    } else {
        match std::str::from_utf8(b) {
            Ok(t) => t.to_string(),
            Err(e) => {
                assert!(e.error_len().is_none(), "invalid UTF-8 inside {b:?}");
                std::str::from_utf8(&b[..e.valid_up_to()])
                    .unwrap()
                    .to_string()
            }
        }
    };
    s.trim_end_matches(' ').to_string()
}

/// T279: `volar check --controls --json` is the `--json` object plus a
/// `controls` list that says what AVL's table says, on every file both
/// load: the numbers 1..n with n = the summary's control count, each key
/// and constraint name equal to AVL's columns (as text), and the stored
/// name's bytes starting with AVL's constraint bytes.
#[test]
fn controls_json_says_what_avls_table_says() {
    let (mut equal, mut rows, mut cut) = (0, 0, 0);
    for (name, want) in avl_tables() {
        let Some(want) = want else { continue };
        let path = path_of(&name);
        let dir = path.parent().unwrap();
        let file = path.file_name().unwrap().to_str().unwrap();
        let plain = run(dir, &["check", "--json", file]);
        if plain.status.code() != Some(0) {
            continue;
        }
        let with = run(dir, &["check", "--json", "--controls", file]);
        assert_eq!(with.status.code(), Some(0), "{name}");
        assert!(with.stderr.is_empty(), "{name}");
        let out = String::from_utf8(with.stdout).unwrap();
        assert!(
            out.ends_with('\n') && out.matches('\n').count() == 1,
            "{name}"
        );
        let mut v: serde_json::Value = serde_json::from_str(&out).unwrap();
        let controls = v.as_object_mut().unwrap().remove("controls").unwrap();
        let base: serde_json::Value = serde_json::from_slice(&plain.stdout).unwrap();
        assert_eq!(v, base, "{name}");
        let latin1 = base["latin1"].as_bool().unwrap();
        // AVL's D lines: key in columns 3-14, constraint in 21-32.
        let lines: Vec<&[u8]> = want
            .split(|&b| b == b'\n')
            .filter(|l| l.starts_with(b"  D"))
            .collect();
        let list = controls.as_array().unwrap();
        assert_eq!(list.len(), lines.len(), "{name}");
        assert_eq!(
            Some(list.len() as u64),
            base["summary"]["controls"].as_u64(),
            "{name}"
        );
        for (i, (c, line)) in list.iter().zip(&lines).enumerate() {
            let keys: Vec<&String> = c.as_object().unwrap().keys().collect();
            assert_eq!(
                keys,
                ["bytes", "constraint", "key", "name", "number"],
                "{name}"
            );
            assert_eq!(c["number"].as_u64(), Some(i as u64 + 1), "{name}");
            assert_eq!(
                c["key"].as_str().unwrap(),
                text_of(&line[2..14], latin1),
                "{name}"
            );
            assert_eq!(
                c["constraint"].as_str().unwrap(),
                text_of(&line[20..32], latin1),
                "{name}"
            );
            let bytes: Vec<u8> = c["bytes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|b| u8::try_from(b.as_u64().unwrap()).unwrap())
                .collect();
            assert!((1..=16).contains(&bytes.len()), "{name}");
            let shown = &line[20..32];
            let n = shown.iter().position(|&b| b == b' ').unwrap_or(12);
            assert_eq!(&bytes[..n.min(bytes.len())], &shown[..n], "{name}");
            assert_eq!(
                c["name"].as_str().unwrap(),
                text_of(&bytes, latin1),
                "{name}"
            );
            if !latin1 && text_of(&bytes, latin1).len() != bytes.len() {
                cut += 1;
            }
            rows += 1;
        }
        equal += 1;
    }
    assert_eq!(equal, 442);
    assert_eq!(rows, ROWS);
    // Names AVL stored cut inside a UTF-8 character (more bytes than text).
    assert_eq!(cut, CUT);
}

const ROWS: usize = 412;
const CUT: usize = 4;

/// The JSON text of one control entry.
fn entry(n: u32, key: &str, constraint: &str, name: &str, bytes: &[u8]) -> String {
    let b: Vec<String> = bytes.iter().map(u8::to_string).collect();
    format!(
        "{{\"bytes\":[{}],\"constraint\":\"{constraint}\",\"key\":\"{key}\",\"name\":\"{name}\",\"number\":{n}}}",
        b.join(",")
    )
}

/// Exact `--controls --json` on two samples, a UTF-8 file whose names AVL
/// cuts inside a character, and a Latin-1 file.
#[test]
fn controls_json_exact() {
    let runs = workspace_root().join("reference/avl-3.52/runs");
    let get = |dir: &Path, file: &str| -> String {
        let out = run(dir, &["check", "--json", "--controls", file]);
        assert_eq!(out.status.code(), Some(0), "{file}");
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        v["controls"].to_string()
    };
    let plain =
        |n: u32, name: &str| entry(n, &format!("D{n}  {name}"), name, name, name.as_bytes());
    assert_eq!(
        get(&runs, "b737.avl"),
        format!(
            "[{}]",
            [
                plain(1, "slat"),
                plain(2, "flap"),
                plain(3, "aileron"),
                plain(4, "elevator"),
                plain(5, "rudder"),
            ]
            .join(",")
        )
    );
    assert_eq!(get(&runs, "circle.avl"), "[]");
    let utf8 = workspace_root().join("tests/data/avl-quirks/utf8-names");
    let a15 = "aaaaaaaaaaaaaaa";
    let split = [a15.as_bytes(), &[0xc3]].concat();
    let cut = |n: u32| entry(n, &format!("D{n}  aaaaaaaa"), "aaaaaaaaaaaa", a15, &split);
    assert_eq!(
        get(&utf8, "u12_control_split_then_short.avl"),
        format!(
            "[{},{},{}]",
            cut(1),
            entry(2, "D2  aaaaaaaa", "aaaaaaaaaaaa", a15, a15.as_bytes()),
            cut(3)
        )
    );
    let l01 = get(&utf8, "l01_latin1.avl");
    assert!(l01.contains("\u{e9}"), "{l01}");
}
