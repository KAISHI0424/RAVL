//! `volar airfoil DIGITS`: a NACA 4- or 5-digit section as the coordinate
//! file an `AFILE` line reads (task T2575).

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use volar_geom::naca_airfoil::Naca;
use volar_geom::naca_shape::TrailingEdge;

/// Runs `volar airfoil`. Exit code 1, with nothing written, for digits that
/// name no section, an output file that exists (without `force`) or one that
/// can't be written.
pub fn run(
    designation: &str,
    output: Option<&Path>,
    n: usize,
    closed_te: bool,
    force: bool,
) -> ExitCode {
    let fail = |message: String| {
        eprintln!("volar airfoil: {message}");
        ExitCode::FAILURE
    };
    let naca = match Naca::parse(designation) {
        Ok(s) => s,
        Err(e) => return fail(e),
    };
    let te = if closed_te {
        TrailingEdge::Closed
    } else {
        TrailingEdge::Open
    };
    let text = naca.file_text(n, te);
    let Some(out) = output else {
        return match std::io::stdout().lock().write_all(text.as_bytes()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    };
    let name = out.display();
    if !force && std::fs::symlink_metadata(out).is_ok() {
        return fail(format!("{name} exists; add --force to replace it"));
    }
    if let Err(e) = std::fs::write(out, &text) {
        return fail(format!("can't write {name}: {e}"));
    }
    eprintln!(
        "volar airfoil: wrote {name}: {}, {} points",
        naca.name(),
        2 * n - 1
    );
    ExitCode::SUCCESS
}
