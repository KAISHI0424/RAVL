//! `ravl solve FILE.avl [--case N]` (task T350): one untrimmed run case,
//! solved as a fresh AVL session would (the bodies set up about the case's
//! own reference point, see T098), printed as AVL's `FT` listing.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use ravl_aero::{
    AxisOptions, BodyForceHeader, OperatingPoint, TotalForceHeader, body_force_row,
    body_forces_text, element_blocks, element_forces_text, operating_point, references, solve,
    strip_force_blocks, strip_forces_text, surface_force_rows, surface_forces_text,
    total_force_values, total_forces_text,
};
use ravl_geom::mesh::Mesh;
use ravl_io::case::{RunFile, companion_path};
use ravl_io::run::names::RunNames;
use ravl_io::run::read::{RunGetError, RunTables, read_run_bytes};
use ravl_io::run::tables::{Constraint, ICTOT, IVTOT, Parameter, UNNAMED, Variable};

use ravl_cli::cli::CaseArg;
use ravl_io::avl::AvlFile;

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
pub fn run(path: &Path, case: CaseArg, overrides: &Overrides, listings: Listings) -> ExitCode {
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
    let control_names = file.control_names();
    let mut controls = Vec::new();
    for (wanted, deg) in &overrides.controls {
        match control_names.iter().position(|c| c == wanted) {
            Some(i) => controls.push((i, *deg)),
            None => {
                let list = if control_names.is_empty() {
                    "it has none".to_string()
                } else {
                    format!("its controls: {}", control_names.join(", "))
                };
                return fail(format!(
                    "--control {wanted}={deg}: {name} has no control named {wanted:?} ({list})"
                ));
            }
        }
    }
    let model = Model {
        path,
        name: &name,
        file: &file,
        mesh: &mesh,
        run: &run,
        overrides,
        controls,
        listings,
    };
    match case {
        CaseArg::One(case) => match model.listing(case) {
            Ok(text) => print!("{text}"),
            Err(Stop::Trim(why)) => {
                return fail(format!(
                    "{why}; ravl solve runs only run cases whose variables are all set directly"
                ));
            }
            Err(Stop::Error(msg)) => return fail(msg),
        },
        CaseArg::All => {
            let n = match &run {
                RunFile::Read { tables, .. } => tables.nrun,
                _ => 1,
            };
            if n == 0 {
                return fail(format!(
                    "{} holds no run cases",
                    companion_path(path, "run").display()
                ));
            }
            let mut skipped = 0;
            for case in 1..=n {
                match model.listing(case) {
                    Ok(text) => print!("{text}"),
                    Err(Stop::Trim(why)) => {
                        eprintln!("ravl solve: skipped {why}");
                        skipped += 1;
                    }
                    Err(Stop::Error(msg)) => return fail(msg),
                }
            }
            if skipped > 0 {
                let cases = |k: usize| format!("{k} run case{}", if k == 1 { "" } else { "s" });
                return fail(format!(
                    "{} of {} need trim and {} skipped; ravl solve runs only run cases whose \
                     variables are all set directly",
                    skipped,
                    cases(n),
                    if skipped == 1 { "was" } else { "were" }
                ));
            }
        }
    }
    ExitCode::SUCCESS
}

/// What `--alpha`, `--beta`, `--mach` and `--control` set (task T381).
#[derive(Debug, Clone, Default)]
pub struct Overrides {
    /// Alpha, degrees, set directly.
    pub alpha: Option<f64>,
    /// Beta, degrees, set directly.
    pub beta: Option<f64>,
    /// The Mach number.
    pub mach: Option<f64>,
    /// Control deflections by name, degrees, set directly.
    pub controls: Vec<(String, f64)>,
}

/// Why one run case printed no listing.
enum Stop {
    /// The case needs trim: what `run case N of X.run needs trim (...)`
    /// says.
    Trim(String),
    /// Any other error, as printed after `ravl solve: `.
    Error(String),
}

/// A loaded configuration and its run cases.
struct Model<'a> {
    path: &'a Path,
    name: &'a str,
    file: &'a AvlFile,
    mesh: &'a Mesh,
    run: &'a RunFile,
    overrides: &'a Overrides,
    /// `overrides.controls` by control index.
    controls: Vec<(usize, f64)>,
    listings: Listings,
}

/// The listings `ravl solve` prints after the total forces (task T378),
/// in this order: AVL's FN, FS, FE and FB.
#[derive(Debug, Clone, Copy, Default)]
pub struct Listings {
    /// FN: the forces of each surface.
    pub surfaces: bool,
    /// FS: the forces of each strip.
    pub strips: bool,
    /// FE: the vortex strengths and loads of each element.
    pub elements: bool,
    /// FB: the forces of each body.
    pub bodies: bool,
}

impl Model<'_> {
    /// The run file with run case `case` (from 1) edited as a `.run`
    /// file's lines would set the overrides: each overridden variable
    /// constrained by its own value. `None` without a run file read (the
    /// default case then takes the overrides in
    /// [`Self::edited_default_point`]) or without overrides.
    fn edited_run(&self, case: usize) -> Option<RunFile> {
        let o = self.overrides;
        if o.alpha.is_none() && o.beta.is_none() && o.mach.is_none() && self.controls.is_empty() {
            return None;
        }
        let RunFile::Read { tables, report } = self.run else {
            return None;
        };
        let mut tables = tables.clone();
        let ir = case - 1;
        if ir < tables.nrun {
            let mut set = |v: Variable, c: Constraint, value: Option<f64>| {
                if let Some(x) = value {
                    tables.icon[ir][v as usize] = c.index();
                    tables.conval[ir][c.index() - 1] = x;
                }
            };
            set(Variable::Alpha, Constraint::Alpha, o.alpha);
            set(Variable::Beta, Constraint::Beta, o.beta);
            for &(i, deg) in &self.controls {
                tables.icon[ir][IVTOT + i] = ICTOT + i + 1;
                tables.conval[ir][ICTOT + i] = deg;
            }
            if let Some(m) = o.mach {
                tables.parval[ir][Parameter::Mach as usize] = m;
            }
        }
        Some(RunFile::Read {
            tables,
            report: report.clone(),
        })
    }

    /// AVL's default case (no run file read) with the overrides: its
    /// rates are zero, so the angles set directly are all that changes.
    fn edited_default_point(&self, mut p: OperatingPoint) -> OperatingPoint {
        let o = self.overrides;
        let dtr = std::f64::consts::PI / 180.0;
        if let Some(a) = o.alpha {
            p.alpha = a * dtr;
        }
        if let Some(b) = o.beta {
            p.beta = b * dtr;
        }
        if let Some(m) = o.mach {
            p.mach = m;
        }
        for &(i, deg) in &self.controls {
            p.delcon[i] = deg;
        }
        p
    }

    /// The FT listing of run case `case` (from 1), solved afresh: the
    /// bodies set up about the case's own reference point (T098).
    fn listing(&self, case: usize) -> Result<String, Stop> {
        let (file, mesh) = (self.file, self.mesh);
        let edited = self.edited_run(case);
        let run = edited.as_ref().unwrap_or(self.run);
        let axes = AxisOptions::default();
        let control_names = file.control_names();
        let point = match operating_point(run, &file.header, control_names.len(), case - 1, axes) {
            Ok(p) if edited.is_none() => self.edited_default_point(p),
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
                return Err(Stop::Trim(format!(
                    "run case {case} of {} needs trim ({var} is set by {by})",
                    companion_path(self.path, "run").display()
                )));
            }
            Err(e) => {
                let source = match run {
                    RunFile::Read { .. } => companion_path(self.path, "run").display().to_string(),
                    _ => format!(
                        "{} (no run-case file read: AVL's one default case)",
                        self.name
                    ),
                };
                return Err(Stop::Error(format!("{source}: {e}")));
            }
        };
        let solution = solve(file, mesh, &point, &vec![0.0; mesh.n_designs]).map_err(|e| {
            Stop::Error(format!("can't solve run case {case} of {}: {e}", self.name))
        })?;
        let refs = references(&file.header);
        let values = total_force_values(&point, &solution, refs, axes);
        let run_title = match run {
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
        let mut out = total_forces_text(&head, &values, &controls, &designs);
        let (dir, xyz_ref) = (axes.dir(), point.xyz_ref);
        let l = self.listings;
        if l.surfaces {
            let rows = surface_force_rows(mesh, &solution, dir);
            out += &surface_forces_text(refs, xyz_ref, axes, &rows);
        }
        if l.strips {
            let blocks = strip_force_blocks(mesh, &solution, xyz_ref, dir);
            out += &strip_forces_text(refs, xyz_ref, axes, &blocks);
        }
        if l.elements {
            out += &element_forces_text(axes, &element_blocks(mesh, &solution, xyz_ref, dir));
        }
        if l.bodies {
            let rows: Vec<_> = mesh
                .bodies
                .iter()
                .zip(&solution.bodies)
                .map(|(b, f)| body_force_row(b, f, dir))
                .collect();
            let head = BodyForceHeader {
                refs,
                xyz_ref,
                axes,
                run_title: &run_title,
            };
            out += &body_forces_text(&head, &values, &rows);
        }
        Ok(out)
    }
}
