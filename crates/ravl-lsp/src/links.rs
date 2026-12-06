//! Document links and folding for `.avl` files (T509).
//!
//! - The file name after `AFILE` or `BFILE` links to the file, resolved as
//!   RAVL's loader resolves it (relative to the `.avl` file's folder). A
//!   file that does not exist gets no link; the error checks already warn
//!   about it.
//! - SURFACE and BODY blocks fold from their keyword to their last
//!   significant line, and so does each SECTION inside a surface.

use std::path::Path;

use lsp_types::{DocumentLink, FoldingRange, FoldingRangeKind, Position, Range};
use ravl_io::avl::file_name;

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
        out.push(DocumentLink {
            range: Range::new(
                Position::new(line as u32, utf16_column(raw_line, base + s)),
                Position::new(line as u32, utf16_column(raw_line, base + e)),
            ),
            target: Some(target),
            tooltip: Some(name),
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
