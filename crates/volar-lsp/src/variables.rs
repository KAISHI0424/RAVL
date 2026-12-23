//! Go to definition and find references for CONTROL and DESIGN names in
//! `.avl` files (T517).
//!
//! Names are grouped into variables as AVL groups them
//! (`volar_geom::input::control_numbers` and `design_numbers`): the name is
//! the text of the data line up to its first blank, kept to its first 16
//! characters. A control name matches an earlier one when they are equal,
//! except that a 16-character name never matches (AVL compares its stored
//! name with the trimmed one, which then differ). A design name matches an
//! earlier one that starts with it. The "definition" of a variable is its
//! first line.

use lsp_types::{Location, Position, Range, Uri};
use volar_io::avl::VARIABLE_NAME_LENGTH;

use crate::hover::utf16_column;
use crate::layout::{Data, Role, lsp_lines, roles};

/// Which kind of variable a name belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Control,
    Design,
}

/// One CONTROL or DESIGN name in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence {
    pub kind: Kind,
    /// The variable's number among its kind, from 0, in order of first use.
    pub variable: usize,
    /// The name as AVL stores it (at most 16 characters).
    pub name: String,
    /// 0-based line and UTF-16 range of the name as written.
    pub range: Range,
}

/// Every CONTROL and DESIGN name of `text`, in file order.
pub fn occurrences(text: &str) -> Vec<Occurrence> {
    let raw = lsp_lines(text);
    let mut controls: Vec<String> = Vec::new();
    let mut designs: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for r in roles(text) {
        let kind = match r.role {
            Role::Data(Data::Control) => Kind::Control,
            Role::Data(Data::Design) => Kind::Design,
            _ => continue,
        };
        let written = &r.line.text[..r.line.text.find(' ').unwrap_or(r.line.text.len())];
        let name: String = written.chars().take(VARIABLE_NAME_LENGTH).collect();
        let variable = match kind {
            Kind::Control => {
                let short = name.chars().count() < VARIABLE_NAME_LENGTH;
                match controls
                    .iter()
                    .position(|k| short && k.chars().count() < VARIABLE_NAME_LENGTH && *k == name)
                {
                    Some(i) => i,
                    None => {
                        controls.push(name.clone());
                        controls.len() - 1
                    }
                }
            }
            Kind::Design => match designs.iter().position(|k| k.starts_with(name.as_str())) {
                Some(i) => i,
                None => {
                    designs.push(name.clone());
                    designs.len() - 1
                }
            },
        };
        let line = r.line.number - 1;
        let start = r.line.column - 1;
        let end = start + written.chars().count();
        let raw_line = raw[line];
        out.push(Occurrence {
            kind,
            variable,
            name,
            range: Range::new(
                Position::new(line as u32, utf16_column(raw_line, start)),
                Position::new(line as u32, utf16_column(raw_line, end)),
            ),
        });
    }
    out
}

fn holds(r: &Range, pos: Position) -> bool {
    r.start.line == pos.line
        && r.start.character <= pos.character
        && pos.character <= r.end.character
}

/// The occurrences of the variable whose name is at `pos`, first one first.
fn group_at(text: &str, pos: Position) -> Vec<Occurrence> {
    let all = occurrences(text);
    let Some(hit) = all.iter().find(|o| holds(&o.range, pos)).cloned() else {
        return Vec::new();
    };
    all.into_iter()
        .filter(|o| o.kind == hit.kind && o.variable == hit.variable)
        .collect()
}

/// Where the variable named at `pos` is first used.
pub fn definition(text: &str, uri: &Uri, pos: Position) -> Option<Location> {
    let first = group_at(text, pos).into_iter().next()?;
    Some(Location::new(uri.clone(), first.range))
}

/// Every use of the variable named at `pos` (without its first one unless
/// `include_declaration`).
pub fn references(
    text: &str,
    uri: &Uri,
    pos: Position,
    include_declaration: bool,
) -> Vec<Location> {
    group_at(text, pos)
        .into_iter()
        .skip(usize::from(!include_declaration))
        .map(|o| Location::new(uri.clone(), o.range))
        .collect()
}

/// T2483: document highlights: every occurrence of the variable named at
/// `pos` (its CONTROL or DESIGN lines, grouped as AVL groups them).
pub fn highlights(text: &str, pos: Position) -> Vec<lsp_types::DocumentHighlight> {
    group_at(text, pos)
        .into_iter()
        .map(|o| lsp_types::DocumentHighlight {
            range: o.range,
            kind: Some(lsp_types::DocumentHighlightKind::TEXT),
        })
        .collect()
}

/// T2474: the range of the DESIGN name at `pos`, for prepareRename.
pub fn design_name_range(text: &str, pos: Position) -> Option<Range> {
    occurrences(text)
        .into_iter()
        .find(|o| o.kind == Kind::Design && holds(&o.range, pos))
        .map(|o| o.range)
}

/// T2474: rename the DESIGN name at `pos`: every DESIGN line of that
/// variable. Refused (Err) for a name that is empty or holds a blank, and
/// for one that would change how AVL groups the file's design names (it
/// matches a name that starts with the one read, so a new name can join
/// or split variables). `Ok(None)` off a DESIGN name.
pub fn design_rename(
    text: &str,
    uri: &Uri,
    pos: Position,
    new_name: &str,
) -> Result<Option<lsp_types::WorkspaceEdit>, String> {
    let all = occurrences(text);
    let Some(hit) = all
        .iter()
        .find(|o| o.kind == Kind::Design && holds(&o.range, pos))
    else {
        return Ok(None);
    };
    if new_name.is_empty() || new_name.chars().any(char::is_whitespace) {
        return Err(format!(
            "`{new_name}` is not a design name: AVL reads a name up to its first blank"
        ));
    }
    let edits: Vec<lsp_types::TextEdit> = all
        .iter()
        .filter(|o| o.kind == Kind::Design && o.variable == hit.variable)
        .map(|o| lsp_types::TextEdit::new(o.range, new_name.to_string()))
        .collect();
    // The renamed file must group its names as before.
    let renamed = apply_edits(text, &edits);
    let groups = |t: &str| -> Vec<(Kind, usize)> {
        occurrences(t)
            .iter()
            .map(|o| (o.kind, o.variable))
            .collect()
    };
    if groups(&renamed) != groups(text) {
        return Err(format!(
            "`{new_name}` would change which DESIGN lines AVL reads as one variable"
        ));
    }
    Ok(Some(lsp_types::WorkspaceEdit {
        changes: Some(std::iter::once((uri.clone(), edits)).collect()),
        ..Default::default()
    }))
}

/// `text` with single-line `edits` (UTF-16 ranges, not overlapping) applied.
fn apply_edits(text: &str, edits: &[lsp_types::TextEdit]) -> String {
    let mut lines: Vec<String> = lsp_lines(text).into_iter().map(str::to_string).collect();
    let mut sorted: Vec<&lsp_types::TextEdit> = edits.iter().collect();
    sorted.sort_by_key(|e| std::cmp::Reverse((e.range.start.line, e.range.start.character)));
    for e in sorted {
        let line = &mut lines[e.range.start.line as usize];
        let byte = |c: u32| {
            let mut units = 0;
            line.char_indices()
                .find(|(_, ch)| {
                    let here = units;
                    units += ch.len_utf16() as u32;
                    here >= c
                })
                .map_or(line.len(), |(b, _)| b)
        };
        let (s, t) = (byte(e.range.start.character), byte(e.range.end.character));
        line.replace_range(s..t, &e.new_text);
    }
    lines.join("\n")
}
