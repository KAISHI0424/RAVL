//! T1867: every relative link (`[text](path)`, outside code) of the docs
//! pages, the READMEs (workspace, VS Code extension, Python module) and
//! the tools' pages points at a file or folder of the repository. Links
//! with a scheme (`https:`, `mailto:`) are skipped. T1868: an anchor
//! (`page.md#heading` or `#heading`) must name a heading of the target
//! Markdown page, by GitHub's slug rules.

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

/// GitHub's anchor for a heading: lower case, characters other than
/// letters, digits, `-`, `_` and spaces dropped, spaces turned into `-`.
fn slug(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || *c == ' ')
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// The anchors of a page's headings (outside fenced blocks); a repeated
/// heading gets `-1`, `-2`, ... as on GitHub.
fn anchors(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let hashes = line.chars().take_while(|&c| c == '#').count();
        if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
            let base = slug(&line[hashes + 1..]);
            let seen = out
                .iter()
                .filter(|a| {
                    **a == base
                        || a.strip_prefix(&format!("{base}-"))
                            .is_some_and(|n| n.parse::<u32>().is_ok())
                })
                .count();
            out.push(if seen == 0 {
                base
            } else {
                format!("{base}-{seen}")
            });
        }
    }
    out
}

#[test]
fn slugs_follow_github() {
    assert_eq!(slug("Sampling examples"), "sampling-examples");
    assert_eq!(
        slug("`ravl sweep` and CSV: the header"),
        "ravl-sweep-and-csv-the-header"
    );
    assert_eq!(slug("Phase 12: Follow-ups"), "phase-12-follow-ups");
    assert_eq!(
        anchors("# A\n## A\n```\n# A\n```\n### A\n"),
        ["a", "a-1", "a-2"]
    );
}

#[test]
fn every_anchor_names_a_heading() {
    let root = workspace_root();
    let mut pages = Vec::new();
    md_files(&root.join("docs"), &mut pages);
    md_files(&root.join("tools"), &mut pages);
    pages.push(root.join("README.md"));
    pages.push(root.join("editors/vscode/README.md"));
    pages.push(root.join("python/ravl-py/README.md"));
    let (mut checked, mut broken) = (0, Vec::new());
    for page in &pages {
        let text = std::fs::read_to_string(page).unwrap().replace("\r\n", "\n");
        for (line_no, line) in prose(&text) {
            for t in targets(&line) {
                let t = t.split_whitespace().next().unwrap_or("").to_string();
                let Some((path, anchor)) = t.split_once('#') else {
                    continue;
                };
                if path.contains(':') {
                    continue;
                }
                let target = if path.is_empty() {
                    page.clone()
                } else {
                    page.parent().unwrap().join(path)
                };
                if !path.is_empty() && !path.ends_with(".md") {
                    continue;
                }
                let Ok(target_text) = std::fs::read_to_string(&target) else {
                    continue; // every_relative_link_resolves reports it
                };
                checked += 1;
                if !anchors(&target_text.replace("\r\n", "\n"))
                    .iter()
                    .any(|a| a == anchor)
                {
                    broken.push(format!(
                        "{}:{line_no}: {t}",
                        page.strip_prefix(&root).unwrap().display()
                    ));
                }
            }
        }
    }
    assert!(
        broken.is_empty(),
        "anchors with no heading:\n{}",
        broken.join("\n")
    );
    assert!(checked >= 20, "{checked}");
    eprintln!("{checked} anchors");
}
