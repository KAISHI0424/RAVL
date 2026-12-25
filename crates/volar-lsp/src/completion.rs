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
use crate::layout::{Data, KEYWORDS, Role, lsp_lines, roles, takes};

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
    avl_completion_at(text, None, pos)
}

/// [`avl_completion`] of the `.avl` file at `path` (T2397): on the line
/// after an `AFILE` or `BFILE` keyword (its file name line), the `.dat`
/// files beside the file and one folder down, sorted, instead, each in the
/// place of the whole name there (T2945; nothing off the name). On the line
/// where a `NACA` keyword's number goes: [`NACA_SECTIONS`] (T2579).
pub fn avl_completion_at(
    text: &str,
    path: Option<&std::path::Path>,
    pos: Position,
) -> Vec<CompletionItem> {
    if let Some(dir) = path.map(|p| p.parent().unwrap_or(std::path::Path::new("")))
        && file_name_line(text, pos.line as usize)
    {
        let line = lsp_lines(text).get(pos.line as usize).copied();
        let Some(range) = file_name_range(line.unwrap_or(""), pos) else {
            return Vec::new();
        };
        return crate::sweep::files_of_kind(dir, "dat")
            .into_iter()
            .map(|name| CompletionItem {
                text_edit: Some(lsp_types::CompletionTextEdit::Edit(
                    lsp_types::TextEdit::new(range, name.clone()),
                )),
                label: name,
                kind: Some(lsp_types::CompletionItemKind::FILE),
                detail: Some("airfoil or body file".to_string()),
                ..CompletionItem::default()
            })
            .collect();
    }
    if naca_number_line(text, pos) {
        return naca_items();
    }
    if keyword_allowed(text, pos) {
        keyword_items()
    } else {
        Vec::new()
    }
}

/// The 4-digit sections completion offers under `NACA` (T2579): the
/// common ones, in order.
pub const NACA_SECTIONS: [&str; 19] = [
    "0006", "0008", "0009", "0010", "0012", "0015", "0018", "0021", "0024", "1408", "1410", "1412",
    "2408", "2410", "2412", "2415", "4412", "4415", "4418",
];

/// One item per [`NACA_SECTIONS`] number, with its hover's text (T2578).
fn naca_items() -> Vec<CompletionItem> {
    NACA_SECTIONS
        .iter()
        .map(|&n| CompletionItem {
            label: n.to_string(),
            kind: Some(CompletionItemKind::VALUE),
            detail: crate::hover::naca_text(n),
            ..CompletionItem::default()
        })
        .collect()
}

/// T2579: whether a number at `pos` would be a `NACA` keyword's, with
/// nothing but digits before it on the line.
fn naca_number_line(text: &str, pos: Position) -> bool {
    let mut lines = lsp_lines(text);
    let at = pos.line as usize;
    let Some(line) = lines.get_mut(at) else {
        return false;
    };
    // Digits and blanks are one UTF-16 unit each, so characters do.
    let mut before = line.chars().take(pos.character as usize);
    if !before
        .by_ref()
        .skip_while(|c| matches!(c, ' ' | '\t'))
        .all(|c| c.is_ascii_digit())
    {
        return false;
    }
    *line = "0012";
    roles(&lines.join("\n"))
        .iter()
        .any(|r| r.line.number == at + 1 && r.role == Role::Data(Data::Naca))
}

/// T2945: what a file name picked at `pos` on its line `line` replaces: the
/// name as AVL reads it ([`volar_io::avl::file_name`]), so all between the
/// double quotes `pos` is in, else the line without its outer blanks and its
/// `!` comment; None past the comment's mark, or beside the quotes.
fn file_name_range(line: &str, pos: Position) -> Option<lsp_types::Range> {
    let units: Vec<u16> = line.encode_utf16().collect();
    let at = (pos.character as usize).min(units.len());
    let find = |c: u8| units.iter().position(|&u| u == u16::from(c));
    let end = find(b'!').unwrap_or(units.len());
    if at > end {
        return None;
    }
    let (from, to) = match find(b'"').filter(|&q| q < end) {
        Some(q) => {
            let inside = &units[q + 1..end];
            let close = inside.iter().position(|&u| u == u16::from(b'"'));
            (q + 1, close.map_or(end, |n| q + 1 + n))
        }
        None => (0, end),
    };
    if at < from || at > to {
        return None;
    }
    let blank = |u: &u16| b" \t".iter().any(|&c| *u == u16::from(c));
    let name = &units[from..to];
    let start = from + name.iter().take_while(|u| blank(u)).count();
    let stop = to - name.iter().rev().take_while(|u| blank(u)).count();
    // A name still to be written, or `pos` in the blanks around it.
    let (start, stop) = if start >= stop {
        (at, at)
    } else {
        (start.min(at), stop.max(at))
    };
    Some(lsp_types::Range::new(
        Position::new(pos.line, start as u32),
        Position::new(pos.line, stop as u32),
    ))
}

/// T2397: whether line `at` (from 0) is where an `AFILE` or `BFILE`
/// keyword's file name goes: the first line after it that is not blank or
/// a comment (`#`, `!`), or a blank line right after it.
fn file_name_line(text: &str, at: usize) -> bool {
    let lines: Vec<&str> = text.lines().collect();
    let blank = |l: &str| {
        let t = l.trim();
        t.is_empty() || t.starts_with('#') || t.starts_with('!')
    };
    let Some(prev) = lines
        .get(..at.min(lines.len()))
        .and_then(|ls| ls.iter().rev().find(|l| !blank(l)))
    else {
        return false;
    };
    let key = prev
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    key.starts_with("AFIL") || key.starts_with("BFIL")
}
