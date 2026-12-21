//! T1855: the docs pages whose ```text or ```toml blocks (T1863: or
//! ```console blocks) no test or source
//! file reads (none names the page's path) are pinned here, so a new page
//! with examples can't go unchecked unnoticed, and the list shrinks as
//! pages get tests. Since T1862 every such page has a reader, so the list
//! is empty.

use std::path::{Path, PathBuf};

use ravl_testdata::workspace_root;

/// Every file below `dir` whose name ends with one of `exts`.
fn files(dir: &Path, exts: &[&str], out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries {
        let p = e.unwrap().path();
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        if p.is_dir() {
            if name != "node_modules" && name != "target" && name != "out" {
                files(&p, exts, out);
            }
        } else if exts.iter().any(|x| name.ends_with(x)) {
            out.push(p);
        }
    }
}

const UNREAD: [&str; 0] = [];

#[test]
fn pages_with_unread_examples_are_the_pinned_ones() {
    let root = workspace_root();
    let mut readers = Vec::new();
    files(&root.join("crates"), &[".rs"], &mut readers);
    files(&root.join("python"), &[".py", ".rs"], &mut readers);
    files(&root.join("editors/vscode/src"), &[".ts"], &mut readers);
    let mut text = String::new();
    for f in &readers {
        // This file names the pinned pages; it reads none of them.
        if f.ends_with("docs_blocks_read.rs") {
            continue;
        }
        text.push_str(&std::fs::read_to_string(f).unwrap_or_default());
    }
    let mut pages = Vec::new();
    files(&root.join("docs"), &[".md"], &mut pages);
    let mut unread: Vec<String> = pages
        .iter()
        .filter(|p| {
            let s = std::fs::read_to_string(p).unwrap().replace("\r\n", "\n");
            s.contains("```text\n") || s.contains("```toml\n") || s.contains("```console\n")
        })
        .map(|p| {
            p.strip_prefix(&root)
                .unwrap()
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        })
        .filter(|rel| !text.contains(rel.as_str()))
        .collect();
    unread.sort();
    assert_eq!(unread, UNREAD);
    // T1863: the console pages are among those checked: four pages show
    // console examples, each with a reader.
    let console = pages
        .iter()
        .filter(|p| std::fs::read_to_string(p).unwrap().contains("```console"))
        .count();
    assert_eq!(console, 4);
    // The pages read do exist: sweep.md is among them.
    assert!(text.contains("docs/sweep.md"));
}
