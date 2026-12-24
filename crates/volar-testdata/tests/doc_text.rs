//! T2807: tests read the repository's pages with `doc_text`, which gives LF
//! line ends whatever git checked out (a test that looked for a text across
//! lines failed on Windows only).

use std::path::{Path, PathBuf};
use volar_testdata::{doc_text, workspace_root};

#[test]
fn a_page_has_lf_line_ends() {
    for page in ["docs/sweep.md", "README.md", "docs/theory/validation.md"] {
        let text = doc_text(page);
        assert!(text.lines().count() > 10 && !text.contains('\r'), "{page}");
        let raw = std::fs::read(workspace_root().join(page)).unwrap();
        let raw = String::from_utf8(raw).unwrap();
        assert!(raw.lines().eq(text.lines()), "{page}");
    }
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten() {
        let p = e.unwrap().path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The argument of every call of `name` in `text`, up to its closing
/// parenthesis.
fn arguments<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    text.match_indices(&format!("{name}("))
        .map(|(at, found)| {
            let rest = &text[at + found.len()..];
            let mut depth = 1;
            let end = rest.find(|c| {
                match c {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                depth == 0
            });
            &rest[..end.unwrap_or(rest.len())]
        })
        .collect()
}

#[test]
fn no_test_reads_a_page_by_itself() {
    let sample = "a(read_to_string(root().join(\"docs/sweep.md\")), 1); read_to_string(p)";
    let found = arguments(sample, "read_to_string");
    assert_eq!(found, ["root().join(\"docs/sweep.md\")", "p"]);

    let mut files = Vec::new();
    for e in std::fs::read_dir(workspace_root().join("crates")).unwrap() {
        rust_files(&e.unwrap().path().join("tests"), &mut files);
    }
    assert!(files.len() > 300, "{}", files.len());
    let mut calls = 0;
    for f in files {
        if f.ends_with("volar-testdata/tests/doc_text.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap();
        for a in arguments(&text, "read_to_string") {
            let page = a.contains(".md\"") && !a.contains("dir.join");
            assert!(!page, "{}: read_to_string({a})", f.display());
        }
        calls += text.matches("doc_text(").count();
    }
    assert!(calls >= 80, "{calls}");
}
