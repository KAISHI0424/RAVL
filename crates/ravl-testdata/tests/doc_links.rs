//! T1867: every relative link (`[text](path)`, outside code) of the docs
//! pages, the READMEs (workspace, VS Code extension, Python module) and
//! the tools' pages points at a file or folder of the repository. Links
//! with a scheme (`https:`, `mailto:`) and in-page anchors are skipped; a
//! `#anchor` after a path is dropped.

use std::path::{Path, PathBuf};

use ravl_testdata::workspace_root;

fn md_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries {
        let p = e.unwrap().path();
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        if p.is_dir() {
            if name != "node_modules" && name != "target" && name != "out" {
                md_files(&p, out);
            }
        } else if name.ends_with(".md") {
            out.push(p);
        }
    }
}

/// The page without fenced blocks and inline code, line by line.
fn prose(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut fenced = false;
    for (i, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        // Drop `code` spans.
        let mut kept = String::new();
        for (k, part) in line.split('`').enumerate() {
            if k % 2 == 0 {
                kept.push_str(part);
            }
        }
        out.push((i + 1, kept));
    }
    out
}

/// The link targets of one line.
fn targets(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(k) = rest.find("](") {
        let after = &rest[k + 2..];
        let Some(end) = after.find(')') else { break };
        out.push(after[..end].to_string());
        rest = &after[end..];
    }
    out
}

#[test]
fn every_relative_link_resolves() {
    let root = workspace_root();
    let mut pages = Vec::new();
    md_files(&root.join("docs"), &mut pages);
    md_files(&root.join("tools"), &mut pages);
    pages.push(root.join("README.md"));
    pages.push(root.join("editors/vscode/README.md"));
    pages.push(root.join("python/ravl-py/README.md"));
    let (mut checked, mut broken) = (0, Vec::new());
    for page in &pages {
        let text = std::fs::read_to_string(page).unwrap();
        for (line_no, line) in prose(&text) {
            for t in targets(&line) {
                let t = t.split_whitespace().next().unwrap_or("").to_string();
                let scheme = t.split_once(':').is_some_and(|(s, _)| {
                    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '+')
                });
                if t.is_empty() || t.starts_with('#') || scheme {
                    continue;
                }
                let path = t.split('#').next().unwrap();
                checked += 1;
                if !page.parent().unwrap().join(path).exists() {
                    broken.push(format!(
                        "{}:{line_no}: {t}",
                        page.strip_prefix(&root).unwrap().display()
                    ));
                }
            }
        }
    }
    assert!(broken.is_empty(), "broken links:\n{}", broken.join("\n"));
    assert!(checked >= 100, "{checked}");
    eprintln!("{checked} relative links");
}
