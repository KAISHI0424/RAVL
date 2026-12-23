//! Outline (T504): the structure of an `.avl` file as LSP document symbols.
//!
//! The outline is read from the file's keyword lines with AVL's own line
//! rules (`volar_io::lexer::significant_lines`: comments, 4-letter keywords),
//! so it still shows while the file has an error. Blocks run from their
//! keyword line to the last significant line before the next block.

#![allow(deprecated)] // `DocumentSymbol::deprecated` must still be filled in.

use lsp_types::{DocumentSymbol, Position, Range, SymbolKind};
use volar_io::lexer::{Line, records, significant_lines};

/// Symbol kinds for each AVL item (they pick VS Code's icons).
pub const HEADER_KIND: SymbolKind = SymbolKind::PACKAGE;
pub const SURFACE_KIND: SymbolKind = SymbolKind::CLASS;
pub const BODY_KIND: SymbolKind = SymbolKind::STRUCT;
pub const SECTION_KIND: SymbolKind = SymbolKind::PROPERTY;
pub const CONTROL_KIND: SymbolKind = SymbolKind::EVENT;
pub const DESIGN_KIND: SymbolKind = SymbolKind::CONSTANT;

/// The document symbols of an `.avl` file's text.
pub fn avl_symbols(text: &str) -> Vec<DocumentSymbol> {
    let raw: Vec<&str> = records(text).collect();
    let lines: Vec<Line<'_>> = significant_lines(text).collect();
    let kw = |i: usize| lines[i].keyword();
    let is_block = |k: &str| matches!(k, "SURF" | "BODY" | "EOF ");
    let is_keyword = |k: &str| {
        matches!(
            k,
            "SURF"
                | "BODY"
                | "EOF "
                | "SECT"
                | "YDUP"
                | "SCAL"
                | "TRAN"
                | "ANGL"
                | "AINC"
                | "NOWA"
                | "NOAL"
                | "NOLO"
                | "COMP"
                | "INDE"
                | "NACA"
                | "AIRF"
                | "AFIL"
                | "CLAF"
                | "CDCL"
                | "CONT"
                | "DESI"
                | "CORE"
                | "BSEC"
                | "BFIL"
        )
    };
    let range = |first: usize, last: usize| -> Range {
        let end_line = lines[last].number - 1;
        let len = raw
            .get(end_line)
            .map_or(0, |l| l.chars().map(|c| c.len_utf16() as u32).sum());
        Range::new(
            Position::new(lines[first].number as u32 - 1, 0),
            Position::new(end_line as u32, len),
        )
    };
    let line_range = |i: usize| range(i, i);
    let symbol = |name: String,
                  detail: Option<String>,
                  kind: SymbolKind,
                  range: Range,
                  selection: Range,
                  children: Vec<DocumentSymbol>| DocumentSymbol {
        name: if name.trim().is_empty() {
            "(no name)".to_string()
        } else {
            name
        },
        detail,
        kind,
        tags: None,
        deprecated: None,
        range,
        selection_range: selection,
        children: if children.is_empty() {
            None
        } else {
            Some(children)
        },
    };
    let fields = |i: usize| -> Vec<&str> {
        lines
            .get(i)
            .map_or(vec![], |l| l.text.split_whitespace().collect())
    };
    let detail = |parts: &[(&str, Option<&&str>)]| -> Option<String> {
        let d: Vec<String> = parts
            .iter()
            .filter_map(|(label, v)| v.map(|v| format!("{label} {v}")))
            .collect();
        (!d.is_empty()).then(|| d.join(", "))
    };

    let mut out = Vec::new();
    let n = lines.len();
    // The header: the lines before the first keyword line.
    let first_kw = (0..n).find(|&i| is_keyword(&kw(i))).unwrap_or(n);
    if first_kw > 0 {
        out.push(symbol(
            lines[0].text.trim().to_string(),
            Some("configuration".to_string()),
            HEADER_KIND,
            range(0, first_kw - 1),
            line_range(0),
            vec![],
        ));
    }
    let mut i = first_kw;
    while i < n {
        let k = kw(i);
        if k == "EOF " {
            break;
        }
        if !matches!(k.as_str(), "SURF" | "BODY") {
            i += 1;
            continue;
        }
        let end = (i + 1..n).find(|&j| is_block(&kw(j))).unwrap_or(n);
        let name = lines
            .get(i + 1)
            .filter(|_| i + 1 < end)
            .map_or(String::new(), |l| l.text.trim().to_string());
        let data = fields(i + 2);
        let mut children = Vec::new();
        if k == "SURF" {
            let mut j = i + 1;
            let mut number = 0;
            while j < end {
                if kw(j) != "SECT" {
                    j += 1;
                    continue;
                }
                number += 1;
                let s_end = (j + 1..end).find(|&m| kw(m) == "SECT").unwrap_or(end);
                let d = fields(j + 1);
                let mut items = Vec::new();
                for m in j + 1..s_end {
                    let (kind, what) = match kw(m).as_str() {
                        "CONT" => (CONTROL_KIND, "control"),
                        "DESI" => (DESIGN_KIND, "design"),
                        _ => continue,
                    };
                    let has_data = m + 1 < s_end && !is_keyword(&kw(m + 1));
                    let name = if has_data {
                        fields(m + 1)
                            .first()
                            .map_or(String::new(), |s| (*s).to_string())
                    } else {
                        String::new()
                    };
                    items.push(symbol(
                        name,
                        Some(what.to_string()),
                        kind,
                        range(m, if has_data { m + 1 } else { m }),
                        line_range(m),
                        vec![],
                    ));
                }
                children.push(symbol(
                    format!("Section {number}"),
                    detail(&[("y", d.get(1)), ("chord", d.get(3))]),
                    SECTION_KIND,
                    range(j, s_end - 1),
                    line_range(j),
                    items,
                ));
                j = s_end;
            }
        }
        let (kind, d) = if k == "SURF" {
            (
                SURFACE_KIND,
                detail(&[("Nchord", data.first()), ("Nspan", data.get(2))]),
            )
        } else {
            (BODY_KIND, detail(&[("Nbody", data.first())]))
        };
        out.push(symbol(
            name,
            d,
            kind,
            range(i, end - 1),
            line_range(i),
            children,
        ));
        i = end;
    }
    out
}
