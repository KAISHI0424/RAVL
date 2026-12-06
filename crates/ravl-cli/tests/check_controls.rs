//! T273: `ravl check --controls <file.avl>`, run as a user runs it: for every
//! sample and scenario file that loads, the output is the plain report
//! followed by exactly the variable/constraint table the reference AVL 3.52
//! printed after `LOAD` and `OPER` (`tests/data/oper-controls.txt`), byte for
//! byte. A refused file prints no table, and `--controls` with `--json` is a
//! usage error.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use ravl_testdata::workspace_root;

fn run(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::cargo_bin("ravl")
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
    let (mut equal, mut refused, mut ravl_only) = (0, 0, 0);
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
            // AVL stops on >300 airfoil points; RAVL warns and loads.
            assert!(name.starts_with("point-limits/p_"), "{name}");
            ravl_only += 1;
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
    assert_eq!((equal, refused, ravl_only), (412, 199, 10));
}

#[test]
fn controls_with_json_is_a_usage_error() {
    let dir = workspace_root().join("reference/avl-3.52/runs");
    let out = run(&dir, &["check", "--controls", "--json", "b737.avl"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(
        err.starts_with("error: the argument '--controls' cannot be used with '--json'"),
        "{err}"
    );
}
