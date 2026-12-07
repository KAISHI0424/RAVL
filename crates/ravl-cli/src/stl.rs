//! `ravl stl <file.avl> -o out.stl`: the case's surfaces (lofted with their
//! airfoil thickness) and bodies as one binary STL (task T633).
//!
//! The file is loaded as `ravl check` loads it. Every surface and body
//! becomes a closed solid (`ravl_geom::solids::case_solids`), with its
//! `YDUPLICATE` image; a surface and its image that touch on the symmetry
//! plane are merged into one solid, so no wall is left between them. The
//! binary header lists the solids' names. Surfaces with no thickness (flat
//! default sections) and bodies that can't be meshed are skipped with a
//! note.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ravl_geom::solids::{CaseSolids, SolidKind, case_solids};

use crate::check::{error_text, warning_lines};

/// Points around each body ring.
pub const BODY_POINTS: usize = 24;

/// The output path: `output` if given, else `<file>` with `.stl` for its
/// extension.
pub fn output_path(file: &Path, output: Option<&Path>) -> PathBuf {
    output.map_or_else(|| file.with_extension("stl"), Path::to_path_buf)
}

/// "surface" or "body" for a skipped item.
fn kind_word(k: SolidKind) -> &'static str {
    match k {
        SolidKind::Surface { .. } | SolidKind::SurfaceImage { .. } => "surface",
        SolidKind::Body { .. } | SolidKind::BodyImage { .. } => "body",
    }
}

/// The solids `ravl stl` writes for a loaded file: [`case_solids`] with
/// [`BODY_POINTS`], touching pairs merged.
///
/// # Errors
/// The text of [`ravl_geom::solids::LayoutFailed`].
pub fn solids(
    file: &ravl_io::avl::AvlFile,
    dir: &Path,
    latin1: bool,
) -> Result<CaseSolids, String> {
    let c = case_solids(file, dir, latin1, BODY_POINTS).map_err(|e| e.to_string())?;
    Ok(c.with_touching_pairs_merged(file))
}

/// The notes `ravl stl` prints before writing: one per skipped surface or
/// body, then one per solid with triangles that collapse in the STL's
/// `f32` coordinates.
pub fn notes(c: &CaseSolids) -> String {
    let mut text = String::new();
    for s in &c.skipped {
        text.push_str(&format!(
            "ravl stl: skipped {} {}: {}\n",
            kind_word(s.kind),
            s.name,
            s.reason
        ));
    }
    let collapsed = c.f32_collapsed();
    for (i, s) in c.solids.iter().enumerate() {
        let n = collapsed.iter().filter(|(k, _)| *k == i).count();
        if n > 0 {
            text.push_str(&format!(
                "ravl stl: warning: {n} triangles of {} collapse in the STL's f32 coordinates\n",
                s.name
            ));
        }
    }
    text
}

/// The line `ravl stl` prints after writing `out_name`.
pub fn summary(out_name: &str, c: &CaseSolids) -> String {
    let triangles: usize = c.solids.iter().map(|s| s.triangles.len()).sum();
    let plural =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    format!(
        "ravl stl: wrote {out_name}: {}, {}\n",
        plural(c.solids.len(), "solid", "solids"),
        plural(triangles, "triangle", "triangles")
    )
}

/// Runs `ravl stl`: the file's warnings (as `ravl check` prints them),
/// [`notes`] and, once written, [`summary`] on stderr; the STL in `output` (default
/// `<file>.stl`). Exit code 1, with no file written, when the file can't
/// be read or is refused, or when nothing in it can be meshed.
pub fn run(path: &Path, output: Option<&Path>) -> ExitCode {
    let name = path.display().to_string();
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("ravl stl: can't read {name}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let dir = path.parent().unwrap_or(Path::new(""));
    let latin1 = ravl_io::text::decode(&bytes).latin1;
    let file = match ravl_geom::input::load_avl_bytes(&bytes, dir) {
        Ok(f) => f,
        Err(e) => {
            let _ = std::io::stderr()
                .lock()
                .write_all(&error_text(&name, &bytes, latin1, &e));
            return ExitCode::FAILURE;
        }
    };
    let _ = std::io::stderr()
        .lock()
        .write_all(&warning_lines(&name, &file, latin1));
    let c = match solids(&file, dir, latin1) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("ravl stl: can't mesh {name}: {e}");
            return ExitCode::FAILURE;
        }
    };
    eprint!("{}", notes(&c));
    if c.solids.is_empty() {
        eprintln!("ravl stl: nothing in {name} can be meshed; no STL written");
        return ExitCode::FAILURE;
    }
    let stl = match c.binary_stl() {
        Ok(b) => b,
        Err(e) => {
            eprintln!("ravl stl: can't write the STL of {name}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let out = output_path(path, output);
    let out_name = out.display().to_string();
    if let Err(e) = std::fs::write(&out, &stl) {
        eprintln!("ravl stl: can't write {out_name}: {e}");
        return ExitCode::FAILURE;
    }
    eprint!("{}", summary(&out_name, &c));
    ExitCode::SUCCESS
}
