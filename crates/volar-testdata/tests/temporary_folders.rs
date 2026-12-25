//! T2628: tests run at the same time, so every temporary path of theirs
//! holds the running test's own name part (`volar_testdata::test_id`) or
//! a counter. Two tests that shared a folder broke each other now and
//! then (T2627).

use std::path::{Path, PathBuf};

use volar_testdata::{test_id, workspace_root};

/// The line numbers of `text` where a path under the temporary folder is
/// built from neither [`test_id`] nor a counter, and those that use the
/// process id, which every test of a file shares.
fn shared_paths(text: &str) -> Vec<usize> {
    let mut lines = Vec::new();
    for (at, _) in text.match_indices("temp_dir()") {
        let after = &text[at + "temp_dir()".len()..];
        // The statement: up to its `;`, or the end of the function.
        let end = [after.find(';'), after.find("\n}")]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(after.len());
        let statement = &after[..end];
        let joined = statement.trim_start().starts_with(".join(");
        if joined && !statement.contains("test_id()") && !statement.contains("fetch_add(") {
            lines.push(at);
        }
    }
    // Written in two parts, so this file is not a find itself.
    let process = concat!("process::", "id()");
    lines.extend(text.match_indices(process).map(|(at, _)| at));
    let mut lines: Vec<usize> = lines
        .into_iter()
        .map(|at| text[..at].matches('\n').count() + 1)
        .collect();
    lines.sort_unstable();
    lines.dedup();
    lines
}

/// Every `.rs` file under `dir`.
fn rust_files(dir: &Path, into: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            rust_files(&p, into);
        } else if p.extension().is_some_and(|x| x == "rs") {
            into.push(p);
        }
    }
}

#[test]
fn no_test_file_shares_a_temporary_path() {
    let mut files = Vec::new();
    for c in std::fs::read_dir(workspace_root().join("crates")).unwrap() {
        let tests = c.unwrap().path().join("tests");
        if tests.is_dir() {
            rust_files(&tests, &mut files);
        }
    }
    let (mut found, mut with_id) = (Vec::new(), 0);
    for f in &files {
        if f.file_name().unwrap() == "temporary_folders.rs" {
            continue;
        }
        let text = std::fs::read_to_string(f).unwrap().replace("\r\n", "\n");
        with_id += usize::from(text.contains("test_id()"));
        for line in shared_paths(&text) {
            found.push(format!("{}:{line}", f.display()));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
    // The scan saw the tests: 175 files have such a path today.
    assert!(with_id > 150, "{with_id} of {}", files.len());
}

/// The rule itself, on the helpers it is for: one named by its tag and
/// the process (`sweep_modes.rs` before T2627), one by its tag alone, one
/// with a counter, one with [`test_id`], and a folder used without a name.
#[test]
fn the_rule_names_what_it_should() {
    let process = concat!("std::process::", "id()");
    let old = format!(
        "fn folder(tag: &str) -> PathBuf {{\n    let d = std::env::temp_dir().join(format!(\n        \
         \"volar-sweep-modes-{{tag}}-{{}}\",\n        {process}\n    ));\n    d\n}}\n"
    );
    assert_eq!(shared_paths(&old), [2, 4]);
    let alone = "fn f() -> PathBuf {\n    std::env::temp_dir().join(\"volar-x\")\n}\nfn g() { test_id(); }\n";
    assert_eq!(shared_paths(alone), [2]);
    let across = "let d = std::env::temp_dir()\n    .join(\"volar-x\");\nlet n = test_id();\n";
    assert_eq!(shared_paths(across), [1]);
    let counter =
        "let d = std::env::temp_dir().join(format!(\"v-{}\", N.fetch_add(1, Relaxed)));\n";
    assert!(shared_paths(counter).is_empty());
    let id =
        "let d = std::env::temp_dir().join(format!(\"v-{tag}-{}\", volar_testdata::test_id()));\n";
    assert!(shared_paths(id).is_empty());
    let bare = "let dir = std::env::temp_dir();\nlet f = load(&dir);\n";
    assert!(shared_paths(bare).is_empty());
}

/// A test's thread takes its files with it when it ends, and only its own:
/// nested folders, plain files and names with more behind the id go; files
/// of other threads (also one whose number only starts the same), files
/// that are not a test's, and everything of a thread that panicked stay.
#[test]
fn a_test_removes_what_it_left() {
    let tmp = std::env::temp_dir();
    let mine = tmp.join(format!("volar-leftovers-{}", test_id()));
    std::fs::write(&mine, "x").unwrap();
    let (gone, kept) = {
        let (tmp, mine) = (tmp.clone(), test_id());
        std::thread::spawn(move || {
            let id = test_id();
            let gone = [
                tmp.join(format!("volar-leftovers-{id}")),
                tmp.join(format!("volar-leftovers-{id}-3.avl")),
                tmp.join(format!("volar_leftovers_{id}")),
            ];
            std::fs::create_dir_all(gone[0].join("a/b")).unwrap();
            std::fs::write(gone[0].join("a/b/c.txt"), "x").unwrap();
            std::fs::write(&gone[1], "x").unwrap();
            std::fs::create_dir_all(&gone[2]).unwrap();
            // Two with a longer number (they hold the outer test's id too,
            // so they go with it) and one that is not a test's.
            let kept = [
                tmp.join(format!("volar-leftovers-{mine}-{id}7")),
                tmp.join(format!("volar-leftovers-{mine}-7{id}")),
                tmp.join(format!("not-volar-{id}")),
            ];
            for k in &kept {
                std::fs::write(k, "x").unwrap();
            }
            (gone, kept)
        })
        .join()
        .unwrap()
    };
    for g in &gone {
        assert!(!g.exists(), "{}", g.display());
    }
    for k in kept.iter().chain([&mine]) {
        assert!(k.exists(), "{}", k.display());
    }
    std::fs::remove_file(&kept[2]).unwrap();

    // A panic, caught as the test runner catches a failed test's.
    let seen = std::thread::spawn(|| {
        let p = std::env::temp_dir().join(format!("volar-leftovers-{}", test_id()));
        std::fs::write(&p, "x").unwrap();
        let caught = std::panic::catch_unwind(|| panic!("a failed test, on purpose"));
        assert!(caught.is_err());
        p
    })
    .join()
    .unwrap();
    assert!(seen.exists(), "{}", seen.display());
    std::fs::remove_file(&seen).unwrap();
}

/// The same all through one test, another in a thread running beside it,
/// and safe in a file name.
#[test]
fn test_id_is_the_threads_own() {
    let here = test_id();
    assert_eq!(here, test_id());
    let others: Vec<String> = std::thread::scope(|s| {
        let t: Vec<_> = (0..4).map(|_| s.spawn(test_id)).collect();
        t.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let mut all = others.clone();
    all.push(here.clone());
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 5, "{here} {others:?}");
    for id in &all {
        let (process, thread) = id.split_once('-').unwrap();
        assert_eq!(process, std::process::id().to_string());
        assert!(!thread.is_empty() && thread.bytes().all(|b| b.is_ascii_digit()));
    }
}
