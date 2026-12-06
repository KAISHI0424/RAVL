//! Go to definition and find references for CONTROL and DESIGN names in
//! `.avl` files (T517).
//!
//! Names are grouped into variables as AVL groups them
//! (`ravl_geom::input::control_numbers` and `design_numbers`): the name is
//! the text of the data line up to its first blank, kept to its first 16
//! characters. A control name matches an earlier one when they are equal,
//! except that a 16-character name never matches (AVL compares its stored
//! name with the trimmed one, which then differ). A design name matches an
//! earlier one that starts with it. The "definition" of a variable is its
//! first line.

use lsp_types::{Location, Position, Range, Uri};
use ravl_io::avl::VARIABLE_NAME_LENGTH;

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
