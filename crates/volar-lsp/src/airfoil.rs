//! NACA airfoil files beside a model (T2577, T2581): the text of
//! `volar airfoil`'s file and the name it can be written to.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use volar_geom::naca_airfoil::Naca;
use volar_geom::naca_shape::TrailingEdge;

/// The request of the extension's "New Airfoil File" (T2581).
pub const METHOD: &str = "volar/airfoil";

/// An airfoil's file in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AirfoilFile {
    /// The file's name, and its path in the folder.
    pub file: String,
    pub path: PathBuf,
    /// What to write: `None` when the file is there and holds that already.
    pub text: Option<String>,
}

/// The file `STEM.dat` in `dir` for `naca`'s coordinates, as `volar airfoil`
/// writes them. A file of that name with other text in it is kept, and
/// `STEM-2.dat` (and on) taken; `None` when 99 names are.
pub fn airfoil_file(dir: &Path, stem: &str, naca: &Naca) -> Option<AirfoilFile> {
    let text = naca.file_text(100, TrailingEdge::Open);
    (1..100).find_map(|k| {
        let file = if k == 1 {
            format!("{stem}.dat")
        } else {
            format!("{stem}-{k}.dat")
        };
        let path = dir.join(&file);
        let new = std::fs::symlink_metadata(&path).is_err();
        let same = || std::fs::read_to_string(&path).is_ok_and(|t| t.replace("\r\n", "\n") == text);
        (new || same()).then(|| AirfoilFile {
            file,
            path,
            text: new.then(|| text.clone()),
        })
    })
}

/// The `volar/airfoil` answer for the airfoil `input` names, beside the
/// model at `model`: `{"name", "file", "path", "text"}` (see
/// [`AirfoilFile`]) or `{"error"}`. `input` is the digits, and after a blank
/// a thickness in percent (with or without a `%`) in place of the last two.
pub fn airfoil(model: &Path, input: &str) -> Value {
    let mut words = input.split_whitespace();
    let digits = words.next().unwrap_or("");
    let thickness = words.collect::<Vec<_>>().join(" ");
    let naca = Naca::parse(digits).and_then(|naca| {
        if thickness.is_empty() {
            return Ok(naca);
        }
        let number = thickness.strip_suffix('%').unwrap_or(&thickness).trim_end();
        match number.parse::<f64>() {
            Ok(t) => naca.with_thickness(t),
            Err(_) => Err(format!("NACA {digits}: '{thickness}' is no thickness")),
        }
    });
    let naca = match naca {
        Ok(naca) => naca,
        Err(e) => return json!({ "error": e }),
    };
    let stem = match naca.own_thickness() {
        None => format!("naca{digits}"),
        Some(t) => format!("naca{digits}-t{t}"),
    };
    let dir = model.parent().unwrap_or(Path::new(""));
    match airfoil_file(dir, &stem, &naca) {
        Some(f) => json!({
            "name": naca.name(),
            "file": f.file,
            "path": f.path.to_string_lossy(),
            "text": f.text,
        }),
        None => json!({ "error": format!("{stem}.dat to {stem}-99.dat all hold something else") }),
    }
}
