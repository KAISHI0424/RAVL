//! `ravl polars FILE.avl --alpha A,B,...` (task T1138, a RAVL addition):
//! each strip's polar over an alpha sweep about a run case's state, solved
//! with the section polars beside the `.avl` file
//! (`ravl_aero::polar::PolarSession::strip_polars_csv_for`).

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use ravl_aero::polar::PolarSession;
use ravl_aero::{AxisOptions, DirectError, Prepared, Session, TRIM_ITERATIONS};
use ravl_io::case::{Case, RunFile, companion_path};

use crate::modes::{load, wanted_cases};

/// Runs `ravl polars`: the CSV on stdout (or into `output`), errors on
/// stderr. Exit code 1 when the files can't be read, the case has no
/// side file, the run case doesn't exist or can't be trimmed, or a state
/// doesn't solve.
pub fn run(
    path: &Path,
    case: usize,
    alphas: &[f64],
    (output, force): (Option<&Path>, bool),
    quiet: bool,
) -> ExitCode {
    let fail = |msg: String| {
        eprintln!("ravl polars: {msg}");
        ExitCode::FAILURE
    };
    if let Some(out) = output
        && !force
        && std::fs::symlink_metadata(out).is_ok()
    {
        return fail(format!(
            "{} exists; add --force to replace it",
            out.display()
        ));
    }
    let side = companion_path(path, "polars");
    if !side.is_file() {
        return fail(format!(
            "{} has no side file {} beside it",
            path.display(),
            side.display()
        ));
    }
    let loaded = match load(path, quiet, "polars") {
        Ok(l) => l,
        Err(code) => return code,
    };
    let n = match &loaded.run {
        RunFile::Read { tables, .. } => tables.nrun,
        _ => 0,
    };
    if let Err(msg) = wanted_cases(ravl_cli::cli::CaseArg::One(case), n, &loaded.run_name) {
        return fail(msg);
    }
    let mass_path = companion_path(path, "mass");
    let case_files = Case {
        avl_path: path.to_path_buf(),
        avl: loaded.file,
        mass: ravl_io::mass::read_mass_file(&mass_path).ok(),
        mass_path,
        run_path: companion_path(path, "run"),
        run: loaded.run,
    };
    let (file, mesh) = (&case_files.avl, &loaded.mesh);
    let session = match PolarSession::for_case(&case_files, mesh, case - 1) {
        Ok(Some(s)) => s,
        Ok(None) => unreachable!("the side file is there"),
        Err(e) => return fail(format!("run case {case} of {}: {e}", path.display())),
    };
    // The run case's state: as given, or trimmed from a fresh session.
    let axes = AxisOptions::default();
    let deldes = vec![0.0; mesh.n_designs];
    let base = match ravl_aero::operating_point(
        &case_files.run,
        &file.header,
        mesh.n_controls,
        case - 1,
        axes,
    ) {
        Ok(p) => p,
        Err(DirectError::Trimmed { .. }) => {
            let c = match ravl_aero::case_constraints(
                &case_files.run,
                &file.header,
                mesh.n_controls,
                case - 1,
            ) {
                Ok(c) => c,
                Err(e) => return fail(format!("{}: {e}", loaded.run_name)),
            };
            match Session::new().exec(file, mesh, &c, &deldes, TRIM_ITERATIONS, axes) {
                Ok(t) => t.point,
                Err(e) => {
                    return fail(format!(
                        "run case {case} of {}: {}",
                        loaded.run_name,
                        e.to_string().trim_end()
                    ));
                }
            }
        }
        Err(e) => return fail(format!("{}: {e}", loaded.run_name)),
    };
    let points: Vec<_> = alphas
        .iter()
        .map(|a| {
            let mut p = base.clone();
            p.alpha = a.to_radians();
            p
        })
        .collect();
    let prep = match Prepared::new(file, mesh, base.mach, base.xyz_ref, base.xyz_ref) {
        Ok(p) => p,
        Err(e) => return fail(format!("can't solve run case {case}: {e}")),
    };
    let csv = match session.strip_polars_csv_for(&prep, file, mesh, &points) {
        Ok(c) => c,
        Err(e) => return fail(format!("run case {case} of {}: {e}", path.display())),
    };
    let written = match output {
        Some(out) => if force {
            std::fs::write(out, csv.as_bytes())
        } else {
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(out)
                .and_then(|mut f| f.write_all(csv.as_bytes()))
        }
        .map_err(|e| format!("can't write {}: {e}", out.display())),
        None => std::io::stdout()
            .lock()
            .write_all(csv.as_bytes())
            .map_err(|e| format!("can't write the CSV: {e}")),
    };
    match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => fail(msg),
    }
}
