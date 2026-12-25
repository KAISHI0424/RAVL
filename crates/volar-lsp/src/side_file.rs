//! T3059: the section polars' side file (`NAME.polars`, docs/polars.md) that
//! the extension's "New Section Polars File" starts for a model: a line for
//! every section, commented out until its polar is there. T3066: and the
//! marks on such a file in the editor; T3067: the links and hovers of the
//! polar files it names.

use std::path::{Path, PathBuf};

use lsp_types::{
    Diagnostic, DiagnosticSeverity, DocumentLink, Hover, HoverContents, MarkupContent, MarkupKind,
    Position, Range,
};
use serde_json::{Value, json};
use volar_io::avl::{Airfoil, AvlFile, parse_avl};
use volar_io::case::companion_path;
use volar_io::polar::PolarSet;
use volar_io::polar_side::{FlapLines, SideReader, polar_file_spans, read_table_text};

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
    let mut reader = SideReader::new(text, &file, dir, FlapLines::Read);
    let lines = text.lines().enumerate();
    let refused = lines.filter_map(|(k, l)| reader.read(k + 1, l).err());
    refused
        .map(|e| {
            // The place says the line, and the files are beside this one.
            let words = e.to_string();
            let words = words.strip_prefix(&format!("line {}: ", e.line()));
            let words = words.unwrap_or_default().replace(&folder, "");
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
