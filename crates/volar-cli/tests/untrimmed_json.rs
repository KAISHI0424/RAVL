//! T2633: what `--json` prints for a run case that can't be trimmed, for
//! every command that solves one, as the table of docs/cli-json.md's last
//! section says: the exit code, standard output and standard error whole.

use std::path::PathBuf;

use assert_cmd::Command;
use serde_json::{Value, json};
use volar_testdata::{runs_dir, workspace_root};

/// test.avl's files as `untrim`, whose run case asks for a CL of 50.
fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volar-untrimmed-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let avl = std::fs::read_to_string(runs_dir().join("test.avl")).unwrap();
    std::fs::write(dir.join("untrim.avl"), avl).unwrap();
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "dat") {
            std::fs::copy(&p, dir.join(p.file_name().unwrap())).unwrap();
        }
    }
    let data = workspace_root().join("tests/data/polars");
    for (from, to) in [
        ("test.polars", "untrim.polars"),
        ("root.csv", "root.csv"),
        ("tip.csv", "tip.csv"),
    ] {
        std::fs::copy(data.join(from), dir.join(to)).unwrap();
    }
    let run = std::fs::read_to_string(data.join("test.run")).unwrap();
    let alpha = " alpha        ->  alpha       =   4.00000";
    assert_eq!(run.matches(alpha).count(), 1);
    let lift = " alpha        ->  CL          =   50.0000";
    std::fs::write(dir.join("untrim.run"), run.replace(alpha, lift)).unwrap();
    dir
}

/// The commands of the table's two rows.
fn table() -> [Vec<String>; 2] {
    let page = volar_testdata::doc_text("docs/cli-json.md");
    let at = page
        .find("\n## When a run case can't be trimmed\n")
        .expect("the section");
    let rows: Vec<&str> = page[at..]
        .lines()
        .filter(|l| l.starts_with("| `volar "))
        .collect();
    let names = |row: &str, out: &str, err: &str| -> Vec<String> {
        let cells: Vec<&str> = row.trim_matches('|').split('|').map(str::trim).collect();
        assert_eq!(&cells[1..], [out, err]);
        let all = cells[0].replace("volar ", "");
        all.split(", ")
            .map(|c| c.trim_matches('`').to_string())
            .collect()
    };
    let listed = "the object, with the case in `skipped`";
    assert_eq!(rows.len(), 2);
    [
        names(rows[0], listed, "empty"),
        names(rows[1], "empty", "the message"),
    ]
}

#[test]
fn every_command_does_as_the_table_says() {
    let dir = scratch();
    let options: [(&str, &[&str]); 16] = [
        ("solve", &[]),
        ("trim", &[]),
        ("run", &[]),
        ("derivs", &[]),
        ("hinge", &[]),
        ("shear", &[]),
        ("modes", &[]),
        ("loads", &[]),
        ("survey", &["--line=0,0,1:1,0,1:2"]),
        ("pressures", &[]),
        ("response", &["--control=elevator", "--step=1"]),
        ("bode", &["--control=elevator"]),
        ("locus", &["--speed=20:40:3"]),
        ("grid", &["--vary=alpha=0:8:3"]),
        ("polars", &["--alpha=0"]),
        ("stall", &["--alpha=0"]),
    ];
    let [listed, silent] = table();
    let mut named: Vec<&str> = listed.iter().chain(&silent).map(String::as_str).collect();
    let mut all: Vec<&str> = options.iter().map(|(c, _)| *c).collect();
    named.sort_unstable();
    all.sort_unstable();
    assert_eq!(named, all, "the table's commands");

    let mut messages = Vec::new();
    for (command, extra) in options {
        let file = if command == "run" {
            "untrim.run"
        } else {
            "untrim.avl"
        };
        let out = Command::cargo_bin("volar")
            .unwrap()
            .current_dir(&dir)
            .args([command, file, "--json"])
            .args(extra)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1), "{command}");
        let stdout = String::from_utf8(out.stdout).unwrap();
        let stderr = String::from_utf8(out.stderr).unwrap();
        if listed.iter().any(|c| c == command) {
            assert_eq!(stderr, "", "{command}");
            let v: Value = serde_json::from_str(&stdout).unwrap();
            assert_eq!(v["cases"], json!([]), "{command}");
            let skipped = v["skipped"].as_array().unwrap();
            assert_eq!(skipped.len(), 1, "{command}");
            assert_eq!(skipped[0]["case"], json!(1), "{command}");
            let message = skipped[0]["message"].as_str().unwrap();
            messages.push((command, message.to_string()));
        } else {
            assert_eq!(stdout, "", "{command}");
            let line = stderr
                .strip_prefix(&format!("volar {command}: "))
                .and_then(|l| l.strip_suffix('\n'))
                .unwrap_or_else(|| panic!("{command}: {stderr}"));
            assert!(!line.contains('\n'), "{command}: {stderr}");
            messages.push((command, line.to_string()));
        }
    }
    // The same trim, so the same message everywhere.
    let first = messages[0].1.clone();
    let start = "run case 1 of untrim.run: Cannot trim.  Alpha too large.  a =";
    assert!(first.starts_with(start), "{first}");
    for (command, message) in &messages {
        assert_eq!(message, &first, "{command}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
