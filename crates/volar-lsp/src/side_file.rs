//! T3059: the section polars' side file (`NAME.polars`, docs/polars.md) that
//! the extension's "New Section Polars File" starts for a model: a line for
//! every section, commented out until its polar is there. T3066: and the
//! marks on such a file in the editor; T3067: the links and hovers of the
//! polar files it names; T3063: completion of its lines.

use std::path::{Path, PathBuf};

use lsp_types::{
    CompletionItem, CompletionItemKind, CompletionTextEdit, Diagnostic, DiagnosticSeverity,
    DocumentLink, Hover, HoverContents, MarkupContent, MarkupKind, Position, Range, TextEdit,
};
use serde_json::{Value, json};
use volar_io::avl::{Airfoil, AvlFile, parse_avl};
use volar_io::case::companion_path;
use volar_io::polar::PolarSet;
use volar_io::polar_side::{
    FLAP_KEYWORD, FlapLines, SWEPT_KEYWORD, polar_file_spans, read_table_text, refused_lines,
};

/// The request of "New Section Polars File".
pub const METHOD: &str = "volar/polarsFile";

/// A polar file's name for sections with this airfoil: sections of one
/// airfoil share it. `,` and `;` part the side file's names, and the name
/// must hold no folder, blank or control character.
fn polar_name(airfoil: Option<&Airfoil>, surface: &str, section: usize) -> String {
    let stem = match airfoil {
        None => "flat".to_string(),
        Some(Airfoil::Naca(digits)) => format!("naca{digits:04}"),
        Some(Airfoil::File(path)) => {
            let name = path.trim().rsplit(['/', '\\']).next().unwrap_or("");
            match name.rsplit_once('.') {
                Some((stem, _)) if !stem.is_empty() => stem.to_string(),
                _ => name.to_string(),
            }
        }
        Some(Airfoil::Coordinates(_)) => format!("{surface}-{section}"),
    };
    let plain = |c: char| {
        if c.is_alphanumeric() || "._+-".contains(c) {
            c
        } else {
            '-'
        }
    };
    format!("{}.csv", stem.chars().map(plain).collect::<String>())
}

/// Why no line of a side file can name `surface`, the surface `k` of `file`.
fn unnamed(file: &AvlFile, k: usize) -> Option<&'static str> {
    let name = file.surfaces[k].name.as_str();
    if name.is_empty() {
        Some("a surface without a name: give it one in the .avl file")
    } else if name.contains(',') {
        Some("its name has a comma, which parts a line's words here: rename it in the .avl file")
    } else if file.surfaces[..k].iter().any(|s| s.name == name) {
        Some("a line goes to the first surface of this name: rename it in the .avl file")
    } else {
        None
    }
}

/// The side file started for `file`, the model `model`: what a line holds,
/// then a commented line for each section with a name for its airfoil's
/// polar. It reads as a side file without a polar.
pub fn start_text(file: &AvlFile, model: &str) -> String {
    let mut out = format!(
        "# Section polars of {model}, a line per section: SURFACE, SECTION, POLAR\n\
         # POLAR is a CSV file with the columns re,mach,alpha,cl,cd,cm, or an XFOIL polar\n\
         # file, by its path from this folder; several (one per Re) are joined with \";\".\n\
         # For the stall curve its angles go past the largest cl.\n\
         #\n\
         # The names below are proposals, one per airfoil. Once a polar is there, take the\n\
         # \"#\" in front of its lines away, for all the sections of a surface: a surface\n\
         # without a line keeps its CDCL drag and does not stall.\n"
    );
    for (k, surface) in file.surfaces.iter().enumerate() {
        out.push('\n');
        if let Some(why) = unnamed(file, k) {
            out.push_str(&format!("# {}: {why}\n", surface.name).replace("# : ", "# "));
            continue;
        }
        for (s, section) in surface.sections.iter().enumerate() {
            let shape = section.airfoil.as_ref().map(|a| &a.shape);
            let polar = polar_name(shape, &surface.name, s + 1);
            out.push_str(&format!("# {}, {}, {polar}\n", surface.name, s + 1));
        }
    }
    out
}

/// The `volar/polarsFile` answer for the model at `model` with the editor's
/// `text`: `{"file", "path", "text"}`, `text` null when the file is there
/// already, or `{"error"}` for a model that can't be read.
pub fn polars_file(model: &Path, text: &str) -> Value {
    let path = companion_path(model, "polars");
    let name = |p: &Path| {
        let name = p.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    };
    let new = std::fs::symlink_metadata(&path).is_err();
    let start = match parse_avl(text) {
        _ if !new => None,
        Ok(file) if file.surfaces.is_empty() => {
            return json!({"error": format!("{} has no surface", name(model))});
        }
        Ok(file) => Some(start_text(&file, &name(model))),
        Err(e) => return json!({"error": format!("{} can't be read: {e}", name(model))}),
    };
    json!({"file": name(&path), "path": path.to_string_lossy(), "text": start})
}

/// The model that the side file `side` is for: the `.avl` file of its name
/// beside it, else one whose side file it is (`w.v2.avl` has `w.polars`).
pub fn model_of(side: &Path) -> Option<PathBuf> {
    let own = side.with_extension("avl");
    if own.is_file() {
        return Some(own);
    }
    let entries = std::fs::read_dir(side.parent()?).ok()?;
    let mut models: Vec<PathBuf> = entries
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("avl")))
        .filter(|p| crate::same_path(&companion_path(p, "polars"), side))
        .collect();
    models.sort();
    models.into_iter().next()
}

/// The marks on the side file `text` at `side`: each line that `volar check`
/// refuses, all of them at once, in its words; `model` is the model's path
/// and text ([`model_of`]). Without a model that can be read nothing is
/// checked, and the first line says so.
pub fn side_diagnostics(text: &str, side: &Path, model: Option<(&Path, &str)>) -> Vec<Diagnostic> {
    let mark = |line, severity, message: &str| {
        crate::diagnostics::diagnostic(text, line, 1, severity, message)
    };
    let unchecked = |why: String| {
        let note = format!("{why}: the lines of this file are not checked");
        vec![mark(1, DiagnosticSeverity::INFORMATION, &note)]
    };
    let name = |p: &Path| {
        let name = p.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    };
    let Some((model, model_text)) = model else {
        let wanted = name(&side.with_extension("avl"));
        return unchecked(format!("there is no {wanted} beside it"));
    };
    let file = match parse_avl(model_text) {
        Ok(file) => file,
        Err(e) => return unchecked(format!("{} can't be read ({e})", name(model))),
    };
    let dir = side.parent().unwrap_or(Path::new(""));
    let folder = dir.join("").display().to_string();
    refused_lines(text, &file, dir, FlapLines::Read)
        .iter()
        .map(|e| {
            // The place says the line, and the files are beside this one.
            let words = e.message().replace(&folder, "");
            mark(e.line(), DiagnosticSeverity::ERROR, &words)
        })
        .collect()
}

/// The polar files that line `line` (from 0) of a side file names: each name
/// and where it is.
fn named_files<'a>(raw: &'a str, line: u32, model: Option<&AvlFile>) -> Vec<(&'a str, Range)> {
    let position = |byte: usize| {
        let column = raw[..byte].chars().count();
        Position::new(line, crate::hover::utf16_column(raw, column))
    };
    polar_file_spans(raw, model)
        .into_iter()
        .map(|s| {
            (
                &raw[s.clone()],
                Range::new(position(s.start), position(s.end)),
            )
        })
        .collect()
}

/// The polar file at `path`, or why it can't be read.
fn polar_file(path: &Path) -> Result<Vec<PolarSet>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    read_table_text(&text)
}

/// T3067: links for the polar files that the side file `text` in `dir`
/// names, those that exist.
pub fn side_links(text: &str, dir: &Path, model: Option<&AvlFile>) -> Vec<DocumentLink> {
    let lines = crate::layout::lsp_lines(text).into_iter().zip(0..);
    let named = lines.flat_map(|(raw, line)| named_files(raw, line, model));
    named
        .filter_map(|(name, range)| {
            let path = dir.join(name);
            let target = path
                .is_file()
                .then(|| crate::diagnostics::path_to_uri(&path))??;
            let tooltip = match polar_file(&path) {
                Ok(sets) => format!("{name}: {}", polars(sets.len())),
                Err(_) => name.to_string(),
            };
            Some(DocumentLink {
                range,
                target: Some(target),
                tooltip: Some(tooltip),
                data: None,
            })
        })
        .collect()
}

/// `1 polar` or `n polars`.
fn polars(n: usize) -> String {
    format!("{n} polar{}", if n == 1 { "" } else { "s" })
}

/// How many of a file's polars a hover lists.
const LISTED: usize = 12;

/// T3067: the hover on a polar file's name at `at`: a line for each of its
/// polars with the Reynolds and Mach numbers and the ranges of alpha and cl,
/// or why the file can't be read.
pub fn side_hover(text: &str, dir: &Path, model: Option<&AvlFile>, at: Position) -> Option<Hover> {
    let raw = crate::hover::nth_line(text, at.line as usize)?;
    let mut named = named_files(raw, at.line, model).into_iter();
    let (name, range) = named.find(|(_, r)| r.start <= at && at < r.end)?;
    let value = match polar_file(&dir.join(name)) {
        Err(why) => format!("**{name}** can't be read: {why}"),
        Ok(sets) => {
            let mut value = format!("**{name}** - {}\n", polars(sets.len()));
            for s in sets.iter().take(LISTED) {
                // A polar's alphas increase, and it has a row.
                let alphas = [s.alpha.first(), s.alpha.last()].map(|a| a.copied().unwrap_or(0.0));
                let low = s.cl.iter().copied().fold(f64::INFINITY, f64::min);
                let high = s.cl.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                value.push_str(&format!(
                    "\n- Re {:.3e}, Mach {:.2}: alpha {} to {} deg, cl {low:.3} to {high:.3}",
                    s.reynolds, s.mach, alphas[0], alphas[1]
                ));
            }
            if sets.len() > LISTED {
                value.push_str(&format!("\n- and {} more", sets.len() - LISTED));
            }
            value
        }
    };
    Some(Hover {
        contents: HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value,
        }),
        range: Some(range),
    })
}

/// The largest file that completion reads to see whether it is a polar.
const LARGEST_POLAR: u64 = 4 << 20;

/// T3063: what can stand at `at` in the side file `text` in `dir`: at a
/// line's start the model's surfaces that have a section without a line, and
/// the words `flap` and `swept`; after a surface its sections that have no
/// line yet; after `flap` the controls that have none; and where a polar file
/// goes, those of the folder and one down that read as one. Each takes the
/// place of what stands between the commas (or `;` and `=`) around `at`.
pub fn side_completion(
    text: &str,
    dir: &Path,
    model: Option<&AvlFile>,
    at: Position,
) -> Vec<CompletionItem> {
    let lines = crate::layout::lsp_lines(text);
    let Some(&raw) = lines.get(at.line as usize) else {
        return Vec::new();
    };
    let cursor: usize = {
        let column = crate::hover::char_column(raw, at.character);
        raw.chars().take(column).map(char::len_utf8).sum()
    };
    let (before, after) = raw.split_at(cursor);
    if before.trim_start().starts_with('#') {
        return Vec::new();
    }
    let surfaces = model.map_or(&[][..], |m| &m.surfaces);
    let others = || {
        let lines = lines.iter().enumerate();
        lines
            .filter(|(k, _)| *k != at.line as usize)
            .map(|(_, l)| l.trim())
    };
    // The line of a flap table, unless a surface has the word's name.
    let first = raw.split(',').next().unwrap_or_default().trim();
    let named = surfaces.iter().any(|s| s.name == first);
    let control = |line: &str| -> Option<String> {
        let rest = line.trim_start().strip_prefix(FLAP_KEYWORD)?;
        let name = rest.split(',').next()?;
        name.starts_with(char::is_whitespace)
            .then(|| name.trim().to_string())
    };
    let flap = !named && control(before).is_some();
    let commas = before.matches(',').count();
    // What the item takes the place of: from the mark before the cursor.
    let marks: &[char] = if flap { &[',', ';', '='] } else { &[',', ';'] };
    let mut start = before.rfind(marks).map_or(0, |k| k + 1);
    if flap && commas == 0 {
        start = before.len() - before.trim_start().len() + FLAP_KEYWORD.len();
    }
    let end = cursor + after.find(marks).unwrap_or(after.len());
    let field = &raw[start..end];
    let start = (start + field.len() - field.trim_start().len()).min(cursor);
    let end = (start + raw[start..end].trim_end().len()).max(cursor);
    let position = |byte: usize| {
        let column = raw[..byte].chars().count();
        Position::new(at.line, crate::hover::utf16_column(raw, column))
    };
    let range = Range::new(position(start), position(end));
    let mut items: Vec<CompletionItem> = Vec::new();
    let mut offer = |label: String, kind, detail: String| {
        items.push(CompletionItem {
            // In this order, which for section 10 is not the letters'.
            sort_text: Some(format!("{:04}", items.len())),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit::new(
                range,
                label.clone(),
            ))),
            label,
            kind: Some(kind),
            detail: Some(detail),
            ..CompletionItem::default()
        });
    };
    // The sections of `name` that no other line gives a polar.
    let open = |name: &str, count: usize| -> Vec<usize> {
        let taken: Vec<usize> = others()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let mut parts = l.split(',').map(str::trim);
                (parts.next()? == name).then(|| parts.next()?.parse().ok())?
            })
            .collect();
        (1..=count).filter(|k| !taken.contains(k)).collect()
    };
    match (flap, commas) {
        (true, 0) => {
            let taken: Vec<String> = others().filter_map(control).collect();
            let names = model.map(AvlFile::control_names).unwrap_or_default();
            for name in names {
                if !name.contains(',') && !taken.iter().any(|t| t == name) {
                    let detail = "control without a flap table".to_string();
                    offer(name.to_string(), CompletionItemKind::VARIABLE, detail);
                }
            }
        }
        (false, 0) => {
            for (k, s) in surfaces.iter().enumerate() {
                // The reader takes the first surface of a name.
                let again = surfaces[..k].iter().any(|o| o.name == s.name);
                let left = open(&s.name, s.sections.len()).len();
                if again || left == 0 || s.name.contains(',') || s.name.trim() != s.name {
                    continue;
                }
                let of = s.sections.len();
                let detail = format!("surface: {left} of {of} sections without a polar");
                offer(s.name.clone(), CompletionItemKind::CLASS, detail);
            }
            let words = [
                (FLAP_KEYWORD, "a control's polars, one per deflection"),
                (SWEPT_KEYWORD, "simple sweep theory for every polar"),
            ];
            for (word, detail) in words {
                if word != SWEPT_KEYWORD || others().all(|l| l != SWEPT_KEYWORD) {
                    offer(
                        word.to_string(),
                        CompletionItemKind::KEYWORD,
                        detail.to_string(),
                    );
                }
            }
        }
        (false, 1) => {
            let surface = surfaces.iter().find(|s| s.name == first);
            if let Some(s) = surface {
                for k in open(first, s.sections.len()) {
                    let section = &s.sections[k - 1];
                    let [_, y, z] = section.xle;
                    let detail = format!("section at y {y}, z {z}, chord {}", section.chord);
                    offer(k.to_string(), CompletionItemKind::VALUE, detail);
                }
            }
        }
        // After a deflection's `=`, or a section's number.
        (true, 1) if before[..start].trim_end().ends_with('=') => {
            polar_items(dir, &mut offer);
        }
        (false, 2) => polar_items(dir, &mut offer),
        _ => {}
    }
    items
}

/// Offers the polar files of `dir` and one folder down.
fn polar_items(dir: &Path, offer: &mut impl FnMut(String, CompletionItemKind, String)) {
    let mut names: Vec<String> = ["csv", "pol", "txt"]
        .iter()
        .flat_map(|ext| crate::sweep::files_of_kind(dir, ext))
        .filter(|n| !n.contains([',', ';']) && n.trim() == n)
        .collect();
    // The folder's own first, as they are found.
    names.sort_by_key(|n| (n.contains('/'), n.clone()));
    for name in names {
        let path = dir.join(&name);
        let small = std::fs::metadata(&path).is_ok_and(|m| m.len() <= LARGEST_POLAR);
        if let Some(sets) = small.then(|| polar_file(&path).ok()).flatten() {
            let detail = format!("polar file: {}", polars(sets.len()));
            offer(name, CompletionItemKind::FILE, detail);
        }
    }
}
