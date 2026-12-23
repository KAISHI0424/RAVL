//! Document links and folding for `.avl` files (T509).
//!
//! - The file name after `AFILE` or `BFILE` links to the file, resolved as
//!   VOLAR's loader resolves it (relative to the `.avl` file's folder). A
//!   file that does not exist gets no link; the error checks already warn
//!   about it.
//! - SURFACE and BODY blocks fold from their keyword to their last
//!   significant line, and so does each SECTION inside a surface.

use std::path::Path;

use lsp_types::{DocumentLink, FoldingRange, FoldingRangeKind, Position, Range};
use volar_io::avl::file_name;

use crate::diagnostics::path_to_uri;
use crate::hover::utf16_column;
use crate::layout::{LineRole, Role, lsp_lines, roles};

/// The character range of the file name in a file-name line's `text`, as
/// [`file_name`] reads it (inside double quotes when there are any).
fn name_span(text: &str) -> Option<(usize, usize)> {
    let name = file_name(text)?;
    if name.is_empty() {
        return None;
    }
    let byte = match text.find('"') {
        Some(q1) => q1 + 1 + text[q1 + 1..].find(&name)?,
        None => text.find(&name)?,
    };
    let start = text[..byte].chars().count();
    Some((start, start + name.chars().count()))
}

/// Links for the AFILE and BFILE names of `text` whose files exist under
/// `dir` (the `.avl` file's folder).
pub fn avl_links(text: &str, dir: &Path) -> Vec<DocumentLink> {
    let raw = lsp_lines(text);
    let mut out = Vec::new();
    for r in roles(text) {
        if r.role != Role::FileName {
            continue;
        }
        let Some((s, e)) = name_span(r.line.text) else {
            continue;
        };
        let name = file_name(r.line.text).unwrap_or_default();
        let path = dir.join(&name);
        if !path.is_file() {
            continue;
        }
        let Some(target) = path_to_uri(&path) else {
            continue;
        };
        let line = r.line.number - 1;
        let raw_line = raw[line];
        let base = r.line.column - 1;
        // T2405: the shape's name and point count, as the hover gives.
        let tooltip = match crate::hover::shape_file_summary(&path) {
            Some((first, points)) => format!(
                "{name}: {first}, {points} point{}.",
                if points == 1 { "" } else { "s" }
            ),
            None => name,
        };
        out.push(DocumentLink {
            range: Range::new(
                Position::new(line as u32, utf16_column(raw_line, base + s)),
                Position::new(line as u32, utf16_column(raw_line, base + e)),
            ),
            target: Some(target),
            tooltip: Some(tooltip),
            data: None,
        });
    }
    out
}

fn fold(start: &LineRole<'_>, end: &LineRole<'_>) -> Option<FoldingRange> {
    (end.line.number > start.line.number).then(|| FoldingRange {
        start_line: start.line.number as u32 - 1,
        start_character: None,
        end_line: end.line.number as u32 - 1,
        end_character: None,
        kind: Some(FoldingRangeKind::Region),
        collapsed_text: None,
    })
}

/// Folding ranges for SURFACE, BODY and SECTION blocks, in order of their
/// first line.
pub fn avl_folding(text: &str) -> Vec<FoldingRange> {
    let rs = roles(text);
    let mut out = Vec::new();
    let mut block: Option<usize> = None; // SURFACE/BODY keyword
    let mut section: Option<usize> = None;
    let close = |out: &mut Vec<FoldingRange>, open: &mut Option<usize>, last: usize| {
        if let Some(s) = open.take()
            && let Some(f) = fold(&rs[s], &rs[last])
        {
            out.push(f);
        }
    };
    for (i, r) in rs.iter().enumerate() {
        let Role::Keyword(k) = r.role else { continue };
        match k {
            "SURF" | "BODY" | "EOF " => {
                close(&mut out, &mut section, i - 1);
                close(&mut out, &mut block, i - 1);
                if k != "EOF " {
                    block = Some(i);
                }
            }
            "SECT" if block.is_some_and(|b| rs[b].role == Role::Keyword("SURF")) => {
                close(&mut out, &mut section, i - 1);
                section = Some(i);
            }
            _ => {}
        }
    }
    if let Some(last) = rs.len().checked_sub(1) {
        close(&mut out, &mut section, last);
        close(&mut out, &mut block, last);
    }
    out.sort_by_key(|f| (f.start_line, std::cmp::Reverse(f.end_line)));
    out
}

/// T2399: quick fixes for the AFILE and BFILE names on lines
/// `first..=last` (from 0) of `text` whose file does not exist under `dir`:
/// "Change to `NAME`" for the `.dat` files beside it (and one folder down)
/// at most 2 edits away, nearest first, at most three; each names the
/// `published` diagnostics on its line, and a lone candidate is preferred.
pub fn avl_file_fixes(
    text: &str,
    uri: &lsp_types::Uri,
    dir: &Path,
    (first, last): (u32, u32),
    published: &[lsp_types::Diagnostic],
) -> Vec<lsp_types::CodeAction> {
    let raw = lsp_lines(text);
    let known = crate::sweep::files_of_kind(dir, "dat");
    let mut out = Vec::new();
    for r in roles(text) {
        if r.role != Role::FileName {
            continue;
        }
        let line = r.line.number - 1;
        if (line as u32) < first || (line as u32) > last {
            continue;
        }
        let Some(name) = file_name(r.line.text).filter(|n| !n.is_empty()) else {
            continue;
        };
        if dir.join(&name).is_file() {
            continue;
        }
        let Some((s, e)) = name_span(r.line.text) else {
            continue;
        };
        let base = r.line.column - 1;
        let range = Range::new(
            Position::new(line as u32, utf16_column(raw[line], base + s)),
            Position::new(line as u32, utf16_column(raw[line], base + e)),
        );
        let mut near: Vec<(usize, usize)> = known
            .iter()
            .enumerate()
            .map(|(k, n)| (crate::sweep::edit_distance(&name, n), k))
            .filter(|&(d, _)| d <= 2)
            .collect();
        near.sort_unstable();
        let fixes: Vec<lsp_types::Diagnostic> = published
            .iter()
            .filter(|d| d.range.start.line == line as u32)
            .cloned()
            .collect();
        let preferred = near.len() == 1;
        for (_, k) in near.into_iter().take(3) {
            let edit = lsp_types::TextEdit::new(range, known[k].clone());
            out.push(lsp_types::CodeAction {
                title: format!("Change to `{}`", known[k]),
                kind: Some(lsp_types::CodeActionKind::QUICKFIX),
                edit: Some(lsp_types::WorkspaceEdit {
                    changes: Some(std::iter::once((uri.clone(), vec![edit])).collect()),
                    ..lsp_types::WorkspaceEdit::default()
                }),
                diagnostics: (!fixes.is_empty()).then(|| fixes.clone()),
                is_preferred: preferred.then_some(true),
                ..lsp_types::CodeAction::default()
            });
        }
    }
    out
}
