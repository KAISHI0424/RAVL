//! T3056: every answer that the extension's panel tests draw
//! (`tests/run/*.json`) is named in the README beside them with the test of
//! `volar`'s command-line crate that compares it with the program.

use std::collections::BTreeMap;
use volar_testdata::{doc_text, workspace_root};

/// The README's table: each file and the test that compares it.
fn listed() -> BTreeMap<String, String> {
    doc_text("crates/volar-lsp/tests/run/README.md")
        .lines()
        .filter(|l| l.starts_with("| `"))
        .map(|l| {
            let cells: Vec<&str> = l.trim_matches(['|', ' ']).split(" | ").collect();
            assert_eq!(cells.len(), 3, "{l}");
            let name = |cell: &str| cell.trim_matches('`').to_string();
            (name(cells[0]), name(cells[2]))
        })
        .collect()
}

/// The text of the test `name` in `source`, from its `fn` to its closing brace.
fn body<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    let start = source.find(&format!("#[test]\nfn {name}()"))?;
    let end = source[start..].find("\n}\n")?;
    Some(&source[start..start + end])
}

#[test]
fn each_fixture_has_the_test_that_compares_it() {
    let folder = workspace_root().join("crates/volar-lsp/tests/run");
    let mut files: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .filter(|f| f != "README.md")
        .collect();
    files.sort();
    let listed = listed();
    let names: Vec<_> = listed.keys().cloned().collect();
    assert_eq!(files, names, "the files of tests/run and its README's");

    let source = doc_text("crates/volar-cli/tests/lsp_run.rs");
    for (file, test) in &listed {
        let body = body(&source, test).unwrap_or_else(|| panic!("{file}: no test {test}"));
        // One test names its files by the sample and the case.
        let model = file.split(['-', '.']).next().unwrap();
        let built = body.contains("format!(\"{name}-{case}.json\")")
            && body.contains(&format!("(\"{model}\", "));
        assert!(
            body.contains(&format!("/{file}\"")) || built,
            "{file}: not in {test}"
        );
        // It compares the whole answer, and rewrites the file when asked to.
        assert!(
            body.contains("from_str(&std::fs::read_to_string(&snap)")
                && body.contains("fixture)")
                && body.contains("VOLAR_UPDATE_SNAPSHOTS"),
            "{file}: {test} does not compare it"
        );
    }
    let sweep = doc_text("crates/volar-cli/tests/lsp_sweep_summary.rs");
    let stand_in = body(&sweep, "the_stand_ins_summary_is_the_programs").unwrap();
    assert!(stand_in.contains("editors/vscode/test/stand-in/summary.json"));
}
