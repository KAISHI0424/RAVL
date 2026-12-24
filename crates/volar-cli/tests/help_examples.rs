//! T911: the "Examples:" of `--help` of solve, derivs, hinge, shear and
//! trim (also the man pages' EXAMPLES section) all run: each command line,
//! in a copy of the sample folder, exits with code 0, and the files the
//! `--output` and `--mrf` examples name get written.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use clap::CommandFactory;
use volar_cli::cli::{Cli, examples};
use volar_testdata::runs_dir;

/// A copy of the sample folder (the examples write files into it).
fn sample_copy() -> PathBuf {
    let d = std::env::temp_dir().join(format!("volar-help-examples-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_file() {
            std::fs::copy(e.path(), d.join(e.file_name())).unwrap();
        }
    }
    d
}

fn run(dir: &Path, line: &str) -> std::process::Output {
    let words: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(words[0], "volar", "{line}");
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(&words[1..])
        .output()
        .unwrap()
}

#[test]
fn every_example_runs() {
    let cmd = Cli::command();
    let dir = sample_copy();
    let mut count = 0;
    for name in ["solve", "derivs", "hinge", "shear", "trim"] {
        let sub = cmd.find_subcommand(name).unwrap();
        let list = examples(sub);
        assert!(list.len() >= 2, "volar {name}: {list:?}");
        for (line, what) in list {
            assert!(line.starts_with(&format!("volar {name} ")), "{line}");
            assert!(!what.is_empty(), "{line}");
            let out = run(&dir, &line);
            assert_eq!(
                out.status.code(),
                Some(0),
                "{line}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            let words: Vec<&str> = line.split_whitespace().collect();
            if let Some(i) = words.iter().position(|w| *w == "--output") {
                assert!(out.stdout.is_empty(), "{line}");
                assert!(dir.join(words[i + 1]).is_file(), "{line}");
            } else {
                assert!(!out.stdout.is_empty(), "{line}");
            }
            if let Some(i) = words.iter().position(|w| *w == "--mrf") {
                assert!(dir.join(words[i + 1]).exists(), "{line}");
            }
            count += 1;
        }
    }
    assert_eq!(count, 15);
    // The other subcommands have none.
    for sub in cmd.get_subcommands() {
        if !["solve", "derivs", "hinge", "shear", "trim"].contains(&sub.get_name()) {
            assert!(examples(sub).is_empty(), "{}", sub.get_name());
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_example_reader() {
    let c = clap::Command::new("x").after_help(
        "Examples:\n  volar x a\n      Does a\n      over two lines\n  volar x b\n      Does b\n",
    );
    assert_eq!(
        examples(&c),
        [
            ("volar x a".to_string(), "Does a over two lines".to_string()),
            ("volar x b".to_string(), "Does b".to_string()),
        ]
    );
    assert!(examples(&clap::Command::new("y")).is_empty());
}
