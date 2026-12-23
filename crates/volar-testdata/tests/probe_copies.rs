//! Code that a probe copies from AVL (because it sits inline in a routine the
//! probe cannot call) must still match the pinned AVL source verbatim.
//! Copies are marked `C---- BEGIN copied from <file>` / `C---- END copied from <file>`.

use std::fs;

use volar_testdata::{AVL_VERSION, workspace_root};

#[test]
fn copied_blocks_match_the_avl_source() {
    let root = workspace_root();
    let src_dir = root.join(format!("reference/avl-{AVL_VERSION}/src"));
    let mut checked = 0;
    for entry in fs::read_dir(root.join("tools/probes/src")).unwrap() {
        let path = entry.unwrap().path();
        let text = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        let mut rest = text.as_str();
        while let Some(k) = rest.find("C---- BEGIN copied from ") {
            let after = &rest[k + "C---- BEGIN copied from ".len()..];
            let file = after.lines().next().unwrap().trim();
            let body_start = after.find('\n').unwrap() + 1;
            let end_marker = format!("C---- END copied from {file}");
            let body_len = after[body_start..]
                .find(&end_marker)
                .unwrap_or_else(|| panic!("{}: no '{end_marker}'", path.display()));
            let body = &after[body_start..body_start + body_len];
            let avl = fs::read_to_string(src_dir.join(file))
                .unwrap()
                .replace("\r\n", "\n");
            assert!(
                !body.trim().is_empty() && avl.contains(body),
                "{}: the block copied from {file} no longer matches the AVL source",
                path.display()
            );
            checked += 1;
            rest = &after[body_start + body_len..];
        }
    }
    assert!(checked >= 1, "no copied blocks found");
}
