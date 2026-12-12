//! T1000: `docs/sweeps.md` names every public item of `ravl_aero::sweep`
//! and only test files that exist. (Its code block runs as a doc test
//! through `ravl_aero::SweepsDoc`.)

use ravl_testdata::workspace_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .replace("\r\n", "\n")
}

#[test]
fn the_page_names_every_public_item() {
    let page = read("docs/sweeps.md");
    let src = read("crates/ravl-aero/src/sweep.rs");
    let quoted: Vec<&str> = page.split('`').skip(1).step_by(2).collect();
    let mut items = Vec::new();
    for l in src.lines() {
        for k in ["fn", "struct", "enum", "const"] {
            if let Some(rest) = l.strip_prefix(&format!("pub {k} ")) {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                items.push(name);
            }
        }
    }
    assert!(items.len() >= 10, "{items:?}");
    for item in &items {
        let full = format!("ravl_aero::sweep::{item}");
        assert!(
            quoted.iter().any(|q| *q == item || *q == full),
            "docs/sweeps.md does not name `{item}`"
        );
    }
    let mut files = 0;
    for q in quoted.iter().filter(|q| q.ends_with(".rs")) {
        let path = workspace_root().join("crates/ravl-aero/tests").join(q);
        assert!(
            path.is_file(),
            "docs/sweeps.md names {q}, which is not a test file"
        );
        files += 1;
    }
    assert!(files >= 4, "{files}");
}
