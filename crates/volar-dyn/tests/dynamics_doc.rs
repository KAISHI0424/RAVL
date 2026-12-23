//! T870: `docs/dynamics.md` names every public item of `volar_dyn` and
//! every test file of the crate. This test keeps the page true: every
//! `volar_dyn::<module>::<item>` it names is public in that module, every
//! public item of every module is named, every `<file>.rs::<test>` is a
//! test of an existing file, and every test file is named. (Its code
//! block runs as a doc test through `volar_dyn::DynamicsDoc`.)

use volar_testdata::workspace_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .replace("\r\n", "\n")
}

/// The words in backticks.
fn quoted(text: &str) -> Vec<&str> {
    text.split('`').skip(1).step_by(2).collect()
}

/// The top-level public items of a source file (functions, types, traits,
/// constants and modules), as `pub <kind> <name>` at the start of a line.
fn pub_items(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for l in src.lines() {
        for k in ["fn", "struct", "enum", "trait", "const", "type", "mod"] {
            if let Some(rest) = l.strip_prefix(&format!("pub {k} ")) {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                out.push(name);
            }
        }
    }
    out
}

/// The test functions of a test file (`#[test]` or inside `proptest!`).
fn test_functions(src: &str) -> Vec<String> {
    let lines: Vec<&str> = src.lines().collect();
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if l.trim() != "#[test]" {
            continue;
        }
        let f = lines[i + 1..]
            .iter()
            .find(|s| s.trim_start().starts_with("fn "))
            .unwrap();
        out.push(
            f.trim_start()["fn ".len()..]
                .split('(')
                .next()
                .unwrap()
                .to_string(),
        );
    }
    out
}

/// The crate's modules, from the `pub mod` lines of lib.rs, so a new
/// module must be on the page too.
fn modules() -> Vec<String> {
    pub_items(&read("crates/volar-dyn/src/lib.rs"))
        .into_iter()
        .filter(|m| m != "CRATE_NAME" && m != "DynamicsDoc")
        .collect()
}

fn page_problems(page: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let modules = modules();
    let words = quoted(page);
    // Named items exist.
    for w in &words {
        if let Some(path) = w.strip_prefix("volar_dyn::") {
            let mut parts = path.split("::");
            let (m, item) = (parts.next().unwrap(), parts.next());
            if !modules.iter().any(|x| x == m) {
                problems.push(format!("no module {w}"));
            } else if let Some(item) = item
                && !pub_items(&read(&format!("crates/volar-dyn/src/{m}.rs")))
                    .iter()
                    .any(|p| p == item)
            {
                problems.push(format!("{w} is not public in {m}.rs"));
            }
        }
    }
    // Every public item is named.
    for m in &modules {
        for item in pub_items(&read(&format!("crates/volar-dyn/src/{m}.rs"))) {
            let name = format!("volar_dyn::{m}::{item}");
            if !words.contains(&name.as_str()) {
                problems.push(format!("{name} is not on the page"));
            }
        }
    }
    // Named tests exist; every test file is named.
    for w in &words {
        if let Some((file, test)) = w.split_once(".rs::") {
            let file = format!("{file}.rs");
            match std::fs::read_to_string(workspace_root().join(&file)) {
                Ok(src) if test_functions(&src).iter().any(|t| t == test) => {}
                Ok(_) => problems.push(format!("{file} has no test {test}")),
                Err(_) => problems.push(format!("no file {file}")),
            }
        }
    }
    let dir = workspace_root().join("crates/volar-dyn/tests");
    for e in std::fs::read_dir(dir).unwrap() {
        let name = e.unwrap().file_name().into_string().unwrap();
        if name.ends_with(".rs") && name != "dynamics_doc.rs" {
            let prefix = format!("crates/volar-dyn/tests/{name}::");
            if !words.iter().any(|w| w.starts_with(&prefix)) {
                problems.push(format!("test file {name} is not named"));
            }
        }
    }
    problems
}

#[test]
fn the_page_names_every_item_and_test_file() {
    let problems = page_problems(&read("docs/dynamics.md"));
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn a_wrong_or_missing_name_is_caught() {
    let page = read("docs/dynamics.md");
    let wrong = page.replacen(
        "`volar_dyn::eigen::left_modes`",
        "`volar_dyn::eigen::left_mode`",
        1,
    );
    let p = page_problems(&wrong);
    assert!(
        p.iter().any(|s| s.contains("left_mode is not public")),
        "{p:?}"
    );
    assert!(
        p.iter()
            .any(|s| s.contains("volar_dyn::eigen::left_modes is not on the page")),
        "{p:?}"
    );
    let wrong = page.replace(
        "crates/volar-dyn/tests/runchk.rs::",
        "crates/volar-dyn/tests/runcheck.rs::",
    );
    let p = page_problems(&wrong);
    assert!(
        p.iter()
            .any(|s| s.contains("no file crates/volar-dyn/tests/runcheck.rs")),
        "{p:?}"
    );
    assert!(
        p.iter()
            .any(|s| s.contains("test file runchk.rs is not named")),
        "{p:?}"
    );
    let wrong = page.replacen(
        "eigen_port.rs::eigenvalues_match_avls_eig_files",
        "eigen_port.rs::eigenvalues_match",
        1,
    );
    assert!(
        page_problems(&wrong)
            .iter()
            .any(|s| s.contains("has no test eigenvalues_match"))
    );
}
