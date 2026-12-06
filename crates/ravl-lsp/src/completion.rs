//! Keyword completion for `.avl` files (T516): every keyword AVL reads,
//! inserted with the data lines it takes as a snippet whose placeholders
//! are the column names (`SECTION` inserts `Xle Yle Zle Chord Ainc`).
//! Optional trailing columns are left out.
//!
//! Completion is offered only where a keyword can go: not in the header,
//! not on a line AVL reads as data, a name or a file name, not in a
//! comment, and not after `EOF`.

use lsp_types::{
    CompletionItem, CompletionItemKind, Documentation, InsertTextFormat, MarkupContent, MarkupKind,
    Position,
};

use crate::hover::{keyword_doc, keyword_markdown};
use crate::layout::{KEYWORDS, Role, lsp_lines, roles, takes};

/// The snippet one line of `role` adds (`None` for a role with no line).
fn line_snippet(role: Role, next: &mut usize) -> Option<String> {
    let mut tab = |text: &str| {
        let s = format!("${{{}:{}}}", *next, text);
        *next += 1;
        s
    };
    Some(match role {
        Role::Name => tab("name"),
        Role::FileName => tab("file.dat"),
        Role::Data(d) => d
            .columns()
            .iter()
            .filter(|c| !c.meaning.contains("[optional"))
            .map(|c| tab(c.name))
            .collect::<Vec<_>>()
            .join("  "),
        _ => return None,
    })
}

/// The snippet a keyword inserts: its full name and its data lines.
pub fn keyword_snippet(key: &str) -> Option<String> {
    let doc = keyword_doc(key)?;
    let mut out = doc.name.to_string();
    let mut next = 1;
    for role in takes(key) {
        out.push('\n');
        out.push_str(&line_snippet(role, &mut next)?);
    }
    if key == "AIRF" {
        out.push_str("\n${1:1.0}  ${2:0.0}");
    }
    Some(out)
}

/// One completion item per keyword, in [`KEYWORDS`] order.
pub fn keyword_items() -> Vec<CompletionItem> {
    KEYWORDS
        .iter()
        .filter_map(|&k| {
            let doc = keyword_doc(k)?;
            Some(CompletionItem {
                label: doc.name.to_string(),
                kind: Some(CompletionItemKind::KEYWORD),
                detail: Some(doc.text.to_string()),
                documentation: Some(Documentation::MarkupContent(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value: keyword_markdown(&doc),
                })),
                insert_text: keyword_snippet(k),
                insert_text_format: Some(InsertTextFormat::SNIPPET),
                ..CompletionItem::default()
            })
        })
        .collect()
}

/// Whether a keyword can be typed at `pos`: on a line that already holds
/// a keyword, or on a blank or unreadable line where putting one keeps
/// every other line's role (so not in
/// the header, not where AVL expects a data, name or file-name line, not
/// inside an airfoil point list, not after `EOF`), and never in a comment
/// or after the first word of the line.
pub fn keyword_allowed(text: &str, pos: Position) -> bool {
    let lines = lsp_lines(text);
    let Some(&line) = lines.get(pos.line as usize) else {
        return false;
    };
    if line.trim_start_matches([' ', '\t']).starts_with(['#', '!']) {
        return false;
    }
    let mut units = 0u32;
    let before: String = line
        .chars()
        .take_while(|c| {
            units += c.len_utf16() as u32;
            units <= pos.character
        })
        .collect();
    if before.trim_start().contains([' ', '\t', ',', '!']) {
        return false;
    }
    let number = pos.line as usize + 1;
    let now = roles(text);
    match now.iter().find(|r| r.line.number == number).map(|r| r.role) {
        Some(Role::Keyword(_)) => return true,
        Some(Role::Other) | None => {}
        // A title, data, name or file-name line.
        Some(_) => return false,
    }
    // Put a keyword on the line and see what changes.
    let mut trial: Vec<&str> = lines.clone();
    trial[pos.line as usize] = "NOWAKE";
    let trial = trial.join("\n");
    let then = roles(&trial);
    if !then
        .iter()
        .any(|r| r.line.number == number && r.role == Role::Keyword("NOWA"))
    {
        return false;
    }
    let others = |rs: &[crate::layout::LineRole<'_>]| -> Vec<(usize, Role)> {
        rs.iter()
            .filter(|r| r.line.number != number)
            .map(|r| (r.line.number, r.role))
            .collect()
    };
    others(&now) == others(&then)
}

/// The completion items at `pos` (empty where no keyword can go).
pub fn avl_completion(text: &str, pos: Position) -> Vec<CompletionItem> {
    if keyword_allowed(text, pos) {
        keyword_items()
    } else {
        Vec::new()
    }
}
