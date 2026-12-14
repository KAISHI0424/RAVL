//! T1201: docs/polars.md's `## Command line` section names every
//! subcommand docs/cli.md lists with a `--polars` option, and every
//! command line in it runs with exit code 0 on test.avl with its run file
//! (tests/data/polars/test.run) and side file (test.polars) beside it.

use std::path::PathBuf;

use assert_cmd::Command;
use ravl_testdata::{runs_dir, workspace_root};

fn read(rel: &str) -> String {
    std::fs::read_to_string(workspace_root().join(rel))
        .unwrap()
        .replace("\r\n", "\n")
}

/// The `## Command line` section of docs/polars.md.
fn section() -> String {
    let page = read("docs/polars.md");
    let start = page.find("\n## Command line\n").expect("the section");
    let rest = &page[start + 1..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |e| e + 4);
    rest[..end].to_string()
}

#[test]
fn every_polars_subcommand_is_named() {
    let cli = read("docs/cli.md");
    let mut current = String::new();
    let mut with = Vec::new();
    for line in cli.lines() {
        if let Some(h) = line.strip_prefix("## `ravl ") {
            current = h.trim_end_matches('`').to_string();
        } else if line.starts_with("| `--polars` |") {
            with.push(current.clone());
        }
    }
    assert!(with.len() >= 10, "{with:?}");
    let sec = section();
    for sub in &with {
        assert!(sec.contains(&format!("`ravl {sub}`")), "{sub} is not named");
    }
}

fn scratch() -> PathBuf {
    let d = std::env::temp_dir().join(format!("ravl-polars-doc-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in ["test.avl", "sd7037.dat"] {
        std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
    }
    let data = workspace_root().join("tests/data/polars");
    for f in ["test.run", "test.polars", "root.csv", "tip.csv"] {
        std::fs::copy(data.join(f), d.join(f)).unwrap();
    }
    d
}

#[test]
fn every_command_line_runs() {
    let sec = section();
    let lines: Vec<&str> = sec
        .lines()
        .filter_map(|l| l.strip_prefix("$ ravl "))
        .collect();
    assert_eq!(lines.len(), 13);
    let dir = scratch();
    for line in lines {
        let out = Command::cargo_bin("ravl")
            .unwrap()
            .current_dir(&dir)
            .args(line.split_whitespace())
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(0),
            "ravl {line}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!out.stdout.is_empty() || line.contains(" -o "), "{line}");
    }
    assert!(dir.join("test-loads.csv").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

/// T1389: docs/polars.md's `## Critical Mach outputs per command` table
/// has a row for every subcommand docs/cli.md lists with a `--kappa`
/// option, and no other rows.
#[test]
fn every_kappa_subcommand_has_a_row() {
    let cli = read("docs/cli.md");
    let mut current = String::new();
    let mut with = Vec::new();
    for line in cli.lines() {
        if let Some(h) = line.strip_prefix("## `ravl ") {
            current = h.trim_end_matches('`').to_string();
        } else if line.starts_with("| `--kappa") {
            with.push(current.clone());
        }
    }
    assert!(with.len() >= 12, "{with:?}");
    let page = read("docs/polars.md");
    let start = page
        .find("\n## Critical Mach outputs per command\n")
        .expect("the section");
    let rest = &page[start + 1..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |e| e + 4);
    let mut rows: Vec<String> = rest[..end]
        .lines()
        .filter_map(|l| l.strip_prefix("| `ravl "))
        .map(|l| l.split('`').next().unwrap().to_string())
        .collect();
    rows.sort();
    with.sort();
    assert_eq!(rows, with);
}
