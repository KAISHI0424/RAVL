//! Column hints for `.avl` files (T508): an inlay hint before each number
//! of a data line naming its column (`Xle:`, `Chord:`, ...), so a bare row
//! of numbers reads like the commented header lines in AVL's samples.
//!
//! Airfoil point lists after `AIRFOIL` get no hints: they are long and
//! always `x/c y/c`.

use lsp_types::{InlayHint, InlayHintKind, InlayHintLabel, InlayHintTooltip, Position, Range};

use crate::hover::{column_markdown, utf16_column};
use crate::layout::{Data, Role, data_fields, fields, keyword_args, lsp_lines, roles};

/// The column hints of `text` whose position lies in `range` (start
/// inclusive, end exclusive by line and character), in file order.
pub fn avl_inlay_hints(text: &str, range: Range) -> Vec<InlayHint> {
    let raw = lsp_lines(text);
    let mut out = Vec::new();
    for r in roles(text) {
        let (data, fs) = match r.role {
            Role::Data(Data::AirfoilPoint) => continue,
            Role::Data(d) => (d, data_fields(d, fields(&r.line))),
            Role::Keyword("NACA" | "AIRF" | "AFIL" | "BFIL") => (
                Data::XRange,
                data_fields(Data::XRange, keyword_args(&r.line)),
            ),
            _ => continue,
        };
        let line = r.line.number - 1;
        let Some(raw_line) = raw.get(line) else {
            continue;
        };
        // The name of a CONTROL or DESIGN line is a word, not a number.
        let skip = usize::from(matches!(data, Data::Control | Data::Design));
        for (i, f) in fs.iter().enumerate().skip(skip) {
            let pos = Position::new(line as u32, utf16_column(raw_line, f.start));
            if pos < range.start || pos >= range.end {
                continue;
            }
            let c = data.columns()[i];
            out.push(InlayHint {
                position: pos,
                label: InlayHintLabel::String(format!("{}:", c.name)),
                kind: Some(InlayHintKind::PARAMETER),
                text_edits: None,
                tooltip: column_markdown(data, i).map(|m| {
                    InlayHintTooltip::MarkupContent(lsp_types::MarkupContent {
                        kind: lsp_types::MarkupKind::Markdown,
                        value: m,
                    })
                }),
                padding_left: None,
                padding_right: Some(true),
                data: None,
            });
        }
    }
    out
}

/// [`avl_inlay_hints`] of the `.avl` file at `path` (T2401): an `AFILE` or
/// `BFILE` file name whose file reads also gets the shape's name and point
/// count after it (`SD7037, 160 points`), its tooltip the hover's words.
pub fn avl_inlay_hints_at(
    text: &str,
    path: Option<&std::path::Path>,
    range: Range,
) -> Vec<InlayHint> {
    let mut out = avl_inlay_hints(text, range);
    let Some(dir) = path.map(|p| p.parent().unwrap_or(std::path::Path::new(""))) else {
        return out;
    };
    let raw = lsp_lines(text);
    for r in roles(text) {
        if r.role != Role::FileName {
            continue;
        }
        let line = r.line.number - 1;
        let Some(raw_line) = raw.get(line) else {
            continue;
        };
        let pos = Position::new(line as u32, raw_line.encode_utf16().count() as u32);
        if pos < range.start || pos >= range.end {
            continue;
        }
        let Some(name) = volar_io::avl::file_name(r.line.text).filter(|n| !n.is_empty()) else {
            continue;
        };
        let file = dir.join(&name);
        let Some((first, points)) = crate::hover::shape_file_summary(&file) else {
            continue;
        };
        out.push(InlayHint {
            position: pos,
            label: InlayHintLabel::String(format!(
                "{first}, {points} point{}",
                if points == 1 { "" } else { "s" }
            )),
            kind: None,
            text_edits: None,
            tooltip: Some(InlayHintTooltip::String(crate::hover::shape_file_words(
                &file, &name,
            ))),
            padding_left: Some(true),
            padding_right: None,
            data: None,
        });
    }
    out.sort_by_key(|h| (h.position.line, h.position.character));
    out
}
