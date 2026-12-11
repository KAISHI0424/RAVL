//! `ravl solve FILE.avl [--case N]` (task T350): one untrimmed run case,
//! solved as a fresh AVL session would (the bodies set up about the case's
//! own reference point, see T098), printed as AVL's `FT` listing.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use ravl_aero::{
    AxisOptions, TotalForceHeader, operating_point, references, solve, total_force_values,
    total_forces_text,
};
use ravl_geom::mesh::Mesh;
use ravl_io::case::{RunFile, companion_path};
use ravl_io::run::names::RunNames;
use ravl_io::run::read::{RunGetError, RunTables, read_run_bytes};
use ravl_io::run::tables::{Constraint, ICTOT, IVTOT, UNNAMED, Variable};

use crate::check::{error_text, warning_lines};

/// The run-case file beside `path` as AVL's start-up reads it, with its
/// warnings (`<run>:<line>: warning: ...`) printed on stderr. `Err` with
/// the message when AVL would stop on it.
fn run_file(path: &Path, controls: &[&[u8]]) -> Result<RunFile, String> {
    let run = companion_path(path, "run");
    let Ok(bytes) = std::fs::read(&run) else {
        return Ok(RunFile::Missing);
    };
    let name = run.display().to_string();
    let mut tables = RunTables::zeroed(controls.len());
    let report = read_run_bytes(&bytes, &RunNames::new(controls), &mut tables);
    for w in &report.warnings {
        eprintln!("{name}:{}: warning: {}", w.line, w.message());
    }
    match report.error {
        None => Ok(RunFile::Read { tables, report }),
        Some(RunGetError::ReadError { line, ref text }) => {
            eprintln!(
                "{name}:{line}: warning: not a number: {text}; AVL 3.52 reads no run cases \
                 from the file and uses its default one"
            );
            Ok(RunFile::ReadError { tables, report })
        }
        Some(RunGetError::AvlCrash { line }) => Err(format!(
            "{name}:{line}: error: a blank value or run-case index; AVL 3.52 stops with \
             \"Fortran runtime error: End of file\""
        )),
    }
}

/// Runs `ravl solve`: the listing on stdout; the file's warnings and any
/// error on stderr. Exit code 1 when the file can't be read or is refused,
/// when the run case doesn't exist or needs trim, or when the solver stops.
pub fn run(path: &Path, case: usize) -> ExitCode {
    let name = path.display().to_string();
    let fail = |msg: String| {
        eprintln!("ravl solve: {msg}");
        ExitCode::FAILURE
    };
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => return fail(format!("can't read {name}: {e}")),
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
    let run = match run_file(path, &file.control_name_bytes()) {
        Ok(r) => r,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::FAILURE;
        }
    };
    let mesh = match Mesh::from_avl(&file, dir, latin1) {
        Ok(m) => m,
        Err(e) => return fail(format!("can't build the vortex lattice of {name}: {e}")),
    };
    let axes = AxisOptions::default();
    let control_names = file.control_names();
    let point = match operating_point(&run, &file.header, control_names.len(), case - 1, axes) {
        Ok(p) => p,
        Err(ravl_aero::DirectError::Trimmed {
            variable,
            constraint,
        }) => {
            let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
            let var = if variable < IVTOT {
                text(&Variable::ALL[variable].name())
            } else {
                control_names[variable - IVTOT].to_string()
            };
            let by = if constraint <= ICTOT {
                text(&Constraint::ALL[constraint - 1].name())
            } else {
                control_names[constraint - ICTOT - 1].to_string()
            };
            return fail(format!(
                "run case {case} of {} needs trim ({var} is set by {by}); ravl solve runs \
                 only run cases whose variables are all set directly",
                companion_path(path, "run").display()
            ));
        }
        Err(e) => {
            let source = match run {
                RunFile::Read { .. } => companion_path(path, "run").display().to_string(),
                _ => format!("{name} (no run-case file read: AVL's one default case)"),
            };
            return fail(format!("{source}: {e}"));
        }
    };
    let solution = match solve(&file, &mesh, &point, &vec![0.0; mesh.n_designs]) {
        Ok(s) => s,
        Err(e) => return fail(format!("can't solve run case {case} of {name}: {e}")),
    };
    let refs = references(&file.header);
    let values = total_force_values(&point, &solution, refs, axes);
    let run_title = match &run {
        RunFile::Read { tables, .. } => tables.titles[case - 1]
            .clone()
            .unwrap_or_else(|| UNNAMED.trim_start().to_string()),
        _ => UNNAMED.to_string(),
    };
    let head = TotalForceHeader {
        title: &file.header.title,
        n_surfaces: mesh.surfaces.len(),
        n_strips: mesh.strips.len(),
        n_vortices: mesh.vortices.len(),
        refs,
        xyz_ref: point.xyz_ref,
        axes,
        run_title: &run_title,
    };
    let controls: Vec<(&str, f64)> = control_names
        .iter()
        .copied()
        .zip(point.delcon.iter().copied())
        .collect();
    let designs: Vec<(&str, f64)> = file.design_names().iter().map(|n| (*n, 0.0)).collect();
    print!("{}", total_forces_text(&head, &values, &controls, &designs));
    ExitCode::SUCCESS
}
