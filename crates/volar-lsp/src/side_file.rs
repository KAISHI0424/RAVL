//! T3059: the section polars' side file (`NAME.polars`, docs/polars.md) that
//! the extension's "New Section Polars File" starts for a model: a line for
//! every section, commented out until its polar is there.

use std::path::Path;

use serde_json::{Value, json};
use volar_io::avl::{Airfoil, AvlFile, parse_avl};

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
    let path = volar_io::case::companion_path(model, "polars");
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
