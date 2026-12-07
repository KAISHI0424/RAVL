//! `ravl runcases <file.run>`: the run cases of a `.run` file as AVL reads
//! them at start-up, printed as AVL's `RUNSAV` writes them (task T626):
//! per case its number and title, each variable's constraint and value, and
//! the parameters with their units.
//!
//! The `.run` file names controls, so it is read with its configuration:
//! the `.avl` file given with `--avl`, else the `.run` file's name with
//! `.avl` (AVL's start-up pairs `<name>.avl` with `<name>.run`). The units
//! come from the configuration's `.mass` file when there is one, as in AVL.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ravl_io::case::companion_path;
use ravl_io::run::names::RunNames;
use ravl_io::run::read::{RunGetError, RunTables, read_run_bytes};
use ravl_io::run::tables::UnitNames;
use ravl_io::run::write::write_run;

use crate::check::error_text;

/// The `.avl` file `ravl runcases` reads `run` with: `avl`, else `run`'s
/// name up to its first `.`, then `avl` (as [`companion_path`] names the
/// `.run` file of an `.avl` file).
pub fn avl_for(run: &Path, avl: Option<&Path>) -> PathBuf {
    avl.map_or_else(|| companion_path(run, "avl"), Path::to_path_buf)
}

/// Runs `ravl runcases`: the run cases on stdout, the `.run` file's
/// warnings (`file:line: warning: ...`) on stderr. Exit code 1 when the
/// `.avl` or `.run` file can't be read or is refused, or when AVL would
/// stop on or reject the `.run` file (it then uses its default run cases).
pub fn run(path: &Path, avl: Option<&Path>) -> ExitCode {
    let name = path.display().to_string();
    let avl_path = avl_for(path, avl);
    let avl_name = avl_path.display().to_string();
    let avl_bytes = match std::fs::read(&avl_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("ravl runcases: can't read {avl_name}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let dir = avl_path.parent().unwrap_or(Path::new(""));
    let latin1 = ravl_io::text::decode(&avl_bytes).latin1;
    let file = match ravl_geom::input::load_avl_bytes(&avl_bytes, dir) {
        Ok(f) => f,
        Err(e) => {
            let _ = std::io::stderr()
                .lock()
                .write_all(&error_text(&avl_name, &avl_bytes, latin1, &e));
            return ExitCode::FAILURE;
        }
    };
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("ravl runcases: can't read {name}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let controls = file.control_name_bytes();
    let mut tables = RunTables::zeroed(controls.len());
    let report = read_run_bytes(&bytes, &RunNames::new(&controls), &mut tables);
    for w in &report.warnings {
        eprintln!("{name}:{}: warning: {}", w.line, w.message());
    }
    match report.error {
        Some(RunGetError::ReadError { line, text }) => {
            eprintln!(
                "{name}:{line}: error: not a number: {text}; AVL 3.52 reads no run cases \
                 from the file and uses its default ones"
            );
            return ExitCode::FAILURE;
        }
        Some(RunGetError::AvlCrash { line }) => {
            eprintln!(
                "{name}:{line}: error: a blank value or run-case index; AVL 3.52 stops with \
                 \"Fortran runtime error: End of file\""
            );
            return ExitCode::FAILURE;
        }
        None => {}
    }
    let units = ravl_io::mass::read_mass_file(&companion_path(&avl_path, "mass"))
        .map_or_else(|_| UnitNames::default(), |m| UnitNames::from_mass(&m));
    let out = write_run(&tables, &controls, &units, report.latin1);
    if tables.nrun == 0 {
        eprintln!("{name}: note: no run cases");
    }
    let mut stdout = std::io::stdout().lock();
    if stdout
        .write_all(&out)
        .and_then(|()| stdout.flush())
        .is_err()
    {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
