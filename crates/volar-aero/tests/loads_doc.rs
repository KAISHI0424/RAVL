//! T989: `docs/loads.md` names every public item of `volar_aero::loads`
//! and only test files that exist. (Its code block runs as a doc test
//! through `volar_aero::LoadsDoc`.)

use volar_testdata::workspace_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .replace("\r\n", "\n")
}

#[test]
fn the_page_names_every_public_item() {
    let page = read("docs/loads.md");
    let src = read("crates/volar-aero/src/loads.rs");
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
    assert!(items.len() >= 9, "{items:?}");
    for item in &items {
        let full = format!("volar_aero::loads::{item}");
        assert!(
            quoted.iter().any(|q| *q == item || *q == full),
            "docs/loads.md does not name `{item}`"
        );
    }
    // Every `<name>.rs` it names is a test file of the crate.
    let mut files = 0;
    for q in quoted.iter().filter(|q| q.ends_with(".rs")) {
        let path = workspace_root().join("crates/volar-aero/tests").join(q);
        assert!(
            path.is_file(),
            "docs/loads.md names {q}, which is not a test file"
        );
        files += 1;
    }
    assert!(files >= 5, "{files}");
}
