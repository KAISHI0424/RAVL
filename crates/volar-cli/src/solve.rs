//! `volar solve FILE.avl [--case N]` (task T350): one run case (trimmed by
//! EXEC's Newton loop when it needs trim, T759),
//! solved as a fresh AVL session would (the bodies set up about the case's
//! own reference point, see T098), printed as AVL's `FT` listing (and
//! FN, FS, FE, FB on request, T378), or as JSON (`--json`, T351).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use volar_aero::tpforc::FarFieldValues;
use volar_aero::{
    AxisOptions, BodyForceHeader, HingeRow, OperatingPoint, Solution, TotalForceHeader,
    TotalForceValues, VariableColumn, VariableDerivative, body_axis_derivatives,
    body_axis_derivatives_text, body_force_row, body_forces_text, element_blocks,
    element_forces_text, force_derivatives, hinge_moment_dimensional, hinge_table,
    moment_derivatives, operating_point, references, solve, stability_derivatives_text,
    stability_rates, stability_summary, strip_force_blocks, strip_forces_text, surface_force_rows,
    surface_forces_text, total_force_values, total_forces_text, variable_derivatives, vinfab,
};
use volar_aero::{BodyMomentDerivatives, Listing, SolvedState, body_moment_derivatives_text};
use volar_aero::{
    Session, TRIM_ITERATIONS, TrimStep, Trimmed, case_constraints, exec, trim_listing,
};
use volar_aero::{ShearStation, shear_bending};
use volar_aero::{
    body_axis_derivatives_mrf, body_moment_derivatives, body_moment_derivatives_mrf, image_planes,
    stability_derivatives_mrf, strip_forces_mrf, surface_forces_mrf, total_forces_mrf,
};
use volar_geom::mesh::Mesh;
use volar_io::case::{Case, RunFile, companion_path};
use volar_io::run::names::RunNames;
use volar_io::run::read::{RunGetError, RunTables, read_run_bytes};
use volar_io::run::tables::{Constraint, ICTOT, Parameter, UNNAMED, Variable};

use serde_json::{Value, json};
use volar_cli::cli::CaseArg;
use volar_io::avl::AvlFile;

use crate::check::{error_text, warning_lines};

/// The run-case file `run` (the `.run` beside the `.avl` file, or the one
/// `--run` names) as AVL's start-up reads it, with its warnings
/// (`<run>:<line>: warning: ...`) printed on stderr; a missing file is
/// AVL's one default case. `Err` with the message when AVL would stop on
/// it. `quiet` (`--quiet`, T916) leaves the warnings out.
pub(crate) fn run_file(run: &Path, controls: &[&[u8]], quiet: bool) -> Result<RunFile, String> {
    let Ok(bytes) = std::fs::read(run) else {
        return Ok(RunFile::Missing);
    };
    let name = run.display().to_string();
    let mut tables = RunTables::zeroed(controls.len());
    let report = read_run_bytes(&bytes, &RunNames::new(controls), &mut tables);
    if !quiet {
        for w in &report.warnings {
            eprintln!("{name}:{}: warning: {}", w.line, w.message());
        }
    }
    match report.error {
        None => Ok(RunFile::Read { tables, report }),
        Some(RunGetError::ReadError { line, ref text }) => {
            if !quiet {
                eprintln!(
                    "{name}:{line}: warning: not a number: {text}; AVL 3.52 reads no run \
                     cases from the file and uses its default one"
                );
            }
            Ok(RunFile::ReadError { tables, report })
        }
        Some(RunGetError::AvlCrash { line }) => Err(format!(
            "{name}:{line}: error: a blank value or run-case index; AVL 3.52 stops with \
             \"Fortran runtime error: End of file\""
        )),
    }
}

/// Runs `volar solve` (or `volar derivs`, T379): the listing on stdout; the
/// file's warnings and any error on stderr. Exit code 1 when the file
/// can't be read or is refused, when the run case doesn't exist, when
/// its trim fails, or when the solver stops.
pub fn run(path: &Path, case: CaseArg, overrides: &Overrides, listings: Listings) -> ExitCode {
    let command = if listings.check_solve {
        "check"
    } else if listings.loads.is_some() {
        "loads"
    } else if listings.grid.is_some() {
        "grid"
    } else if listings.as_run {
        "run"
    } else if listings.hinge {
        "hinge"
    } else if listings.shear {
        "shear"
    } else if listings.trim {
        "trim"
    } else if listings.derivs.is_some() {
        "derivs"
    } else {
        "solve"
    };
    let name = path.display().to_string();
    let fail = |msg: String| {
        eprintln!("volar {command}: {msg}");
        ExitCode::FAILURE
    };
    // `volar loads` for several cases (T942): `--output` is a folder.
    let loads_dir = listings.loads.is_some() && !matches!(case, CaseArg::One(_));
    if loads_dir && listings.output.is_none() {
        // T1213: the files are JSON with `--json` (T1211).
        let ext = if listings.loads_json { "json" } else { "csv" };
        return fail(format!(
            "several run cases need --output DIR: each case's loads go into DIR/NAME_case<k>.{ext}"
        ));
    }
    // `--output FILE` (T904): refuse an existing file before any work
    // unless `--force`.
    if let Some(out) = &listings.output
        && !loads_dir
        && !listings.force
        && std::fs::symlink_metadata(out).is_ok()
    {
        return fail(format!(
            "{} exists; add --force to replace it",
            out.display()
        ));
    }
    // T1580: and the grid's Parquet file.
    let parquet = listings.grid.as_ref().and_then(|g| g.parquet.as_deref());
    if let Some(msg) = refuse_existing(parquet.map(|p| (p, listings.force))) {
        return fail(msg);
    }
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => return fail(format!("can't read {name}: {e}")),
    };
    let dir = path.parent().unwrap_or(Path::new(""));
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = match volar_geom::input::load_avl_bytes(&bytes, dir) {
        Ok(f) => f,
        Err(e) => {
            let _ = std::io::stderr()
                .lock()
                .write_all(&error_text(&name, &bytes, latin1, &e));
            return ExitCode::FAILURE;
        }
    };
    if !listings.quiet {
        let _ = std::io::stderr()
            .lock()
            .write_all(&warning_lines(&name, &file, latin1));
    }
    // `--run FILE` (T903): that file instead of the `.run` beside the
    // `.avl` file, and it must exist.
    let run_path = match &listings.run {
        Some(p) => {
            if let Err(e) = std::fs::read(p) {
                return fail(format!("can't read {}: {e}", p.display()));
            }
            p.clone()
        }
        None => companion_path(path, "run"),
    };
    let run = match run_file(&run_path, &file.control_name_bytes(), listings.quiet) {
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
    // T1631: controls trimmed to zero moment.
    let moment_zero =
        match resolve_zero_moments(&overrides.zero_moments, &controls, &control_names, &name) {
            Ok(m) => m,
            Err(msg) => return fail(msg),
        };
    const RATE_FLAGS: [&str; 3] = ["--roll-rate", "--pitch-rate", "--yaw-rate"];
    let rate_flag = (0..3)
        .find(|&i| overrides.rates[i].is_some())
        .map(|i| RATE_FLAGS[i]);
    if (overrides.velocity.is_some() || !moment_zero.is_empty() || rate_flag.is_some())
        && !matches!(run, RunFile::Read { .. })
    {
        let flag = if overrides.velocity.is_some() {
            "--velocity"
        } else if let Some(f) = rate_flag {
            f
        } else {
            overrides.zero_moments[0].2
        };
        return fail(format!(
            "{flag} changes a run case of a .run file, and {name} has none ({} can't be read)",
            run_path.display()
        ));
    }
    // T1631: the run case's mass, gravity and density defaults and length
    // unit for --velocity, as C1 takes them (MASGET's, MASINI's without a
    // .mass file).
    let mass_file = volar_io::mass::read_mass_file(&volar_cli::mass_file::path_for(path)).ok();
    let mass = volar_io::run::mass::MassValues::from_file(mass_file.as_ref());
    let design_names = file.design_names();
    let mut deldes = vec![0.0; mesh.n_designs];
    for (wanted, value) in &overrides.designs {
        match design_names.iter().position(|d| d == wanted) {
            Some(i) => deldes[i] = *value,
            None => {
                let list = if design_names.is_empty() {
                    "it has none".to_string()
                } else {
                    format!("its design variables: {}", design_names.join(", "))
                };
                return fail(format!(
                    "--design {wanted}={value}: {name} has no design variable named {wanted:?} \
                     ({list})"
                ));
            }
        }
    }
    let polars = match &listings.polars {
        Some(p) => match read_polars(p, &file, path) {
            Ok(mut polars) => {
                polars.span.karman_tsien = listings.karman_tsien;
                // T1354: Lock's wave drag over each strip's profile drag.
                if let Some(kappa) = listings.wave_drag {
                    match volar_aero::polar::WaveDrag::new(&file, &mesh, dir, kappa) {
                        Ok(w) => polars.span.wave_drag = Some(w),
                        Err(msg) => return fail(format!("--wave-drag: {msg}")),
                    }
                }
                Some(polars.with_mesh(&mesh))
            }
            Err(msg) => return fail(msg),
        },
        None => None,
    };
    let model = Model {
        path,
        polars,
        deldes,
        run_path,
        name: &name,
        file: &file,
        mesh: &mesh,
        run: &run,
        overrides,
        controls,
        moment_zero,
        mass,
        sink: listings
            .output
            .as_ref()
            .map(|_| std::cell::RefCell::new(String::new())),
        listings,
        mrf_text: std::cell::RefCell::new(String::new()),
        stages: std::cell::RefCell::new(Vec::new()),
        grid_failed: std::cell::Cell::new((0, 0)),
    };
    if model.listings.check_solve {
        return model.check_cases(&run);
    }
    // T1509-T1512: every command of this family (`volar check --solve`
    // has its own report, T1181) names the polars that roll and yaw a
    // symmetric airplane once per run.
    if let (Some(p), Some(side), false) =
        (&model.polars, &model.listings.polars, model.listings.quiet)
        && model.command() != "volar check"
    {
        warn_symmetry_plane(model.command(), side, &p.span, &file);
    }
    if loads_dir {
        return model.loads_files(case, &run, &fail);
    }
    let mut code = model.print_cases(case, &run, &fail);
    // `volar grid` (T950): the table is written whole, failed states with
    // their error; then exit code 1.
    if let (failed @ 1.., total) = model.grid_failed.get() {
        code = fail(format!(
            "{failed} of {total} state{} failed to solve (see the table's error column)",
            if total == 1 { "" } else { "s" }
        ));
    }
    // `--output FILE` (T904): what would have gone to stdout, if anything.
    if let (Some(out), Some(sink)) = (&model.listings.output, &model.sink) {
        let text = sink.borrow();
        if !text.is_empty() {
            let written = if model.listings.force {
                std::fs::write(out, text.as_bytes())
            } else {
                std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(out)
                    .and_then(|mut f| f.write_all(text.as_bytes()))
            };
            if let Err(e) = written {
                return fail(format!("can't write {}: {e}", out.display()));
            }
        }
    }
    code
}

impl Model<'_> {
    /// The listings of the run cases asked for, on stdout or into
    /// `--output`'s text; failures through `fail`.
    fn print_cases(
        &self,
        case: CaseArg,
        run: &RunFile,
        fail: &dyn Fn(String) -> ExitCode,
    ) -> ExitCode {
        let model = self;
        let command = &self.command()["volar ".len()..];
        if model.listings.json {
            return model.print_json(case);
        }
        // T1461: a listing solved with swept polars (the side file's
        // `swept` line) says so in one line before the listings; plain
        // polars and no polars leave AVL's listings as they are. Not on
        // the CSV or JSON of `volar grid` and `volar loads`, nor in `volar
        // check --solve`'s summary.
        let l = &model.listings;
        let avl_text = !l.check_solve && l.grid.is_none() && l.loads.is_none() && !l.loads_json;
        if let (Some(p), Some(side)) = (&model.polars, &l.polars)
            && p.swept
            && avl_text
        {
            model.emit(&swept_header(side));
        }
        // `volar shear --mrf FILE` (T734): the MRF text of every case solved,
        // written once they are all done.
        let write_mrf = || match &model.listings.mrf_file {
            Some(out) => std::fs::write(out, model.mrf_text.borrow().as_bytes())
                .map_err(|e| format!("can't write {}: {e}", out.display())),
            None => Ok(()),
        };
        match case {
            CaseArg::One(case) => match model.timed_listing(case) {
                Ok(text) => {
                    model.emit(&text);
                    if let Err(msg) = write_mrf() {
                        return fail(msg);
                    }
                }
                Err(Stop::TrimFailed(why)) => return fail(why),
                Err(Stop::Error(msg)) => return fail(msg),
            },
            CaseArg::All | CaseArg::List(_) => {
                let cases: Vec<usize> = match case {
                    CaseArg::List(ks) => ks,
                    _ => {
                        let n = match run {
                            RunFile::Read { tables, .. } => tables.nrun,
                            _ => 1,
                        };
                        if n == 0 {
                            return fail(format!(
                                "{} holds no run cases",
                                model.run_path.display()
                            ));
                        }
                        (1..=n).collect()
                    }
                };
                let n = cases.len();
                let mut skipped = 0;
                for case in cases {
                    match model.timed_listing(case) {
                        Ok(text) => {
                            model.emit(&text);
                        }
                        Err(Stop::TrimFailed(why)) => {
                            eprintln!("volar {command}: skipped {why}");
                            skipped += 1;
                        }
                        Err(Stop::Error(msg)) => return fail(msg),
                    }
                }
                if let Err(msg) = write_mrf() {
                    return fail(msg);
                }
                if skipped > 0 {
                    let cases = |k: usize| format!("{k} run case{}", if k == 1 { "" } else { "s" });
                    return fail(format!(
                        "{} of {} failed to trim and {} skipped",
                        skipped,
                        cases(n),
                        if skipped == 1 { "was" } else { "were" }
                    ));
                }
            }
        }
        ExitCode::SUCCESS
    }

    /// `text` on stdout, or into `--output`'s text; false when stdout
    /// can't take it.
    fn emit(&self, text: &str) -> bool {
        match &self.sink {
            Some(sink) => {
                sink.borrow_mut().push_str(text);
                true
            }
            None => std::io::stdout().lock().write_all(text.as_bytes()).is_ok(),
        }
    }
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
    /// Design variables by name (`DELDES`; T917), the rest zero.
    pub designs: Vec<(String, f64)>,
    /// `volar trim --cl X` (T914): alpha trimmed to this lift coefficient.
    pub cl: Option<f64>,
    /// `volar trim --velocity V` (T1631): level flight at this velocity, as
    /// the C1 menu's `V` sets it (the CL from the run case's weight).
    pub velocity: Option<f64>,
    /// `volar trim --cm-zero`, `--roll-zero`, `--yaw-zero` (T1631): each
    /// control driven to zero of that moment, with the option's name.
    pub zero_moments: Vec<(Constraint, String, &'static str)>,
    /// `volar derivs --roll-rate`, `--pitch-rate`, `--yaw-rate` (T1649):
    /// p'b/2V, qc/2V and r'b/2V set directly, as a .run file's rate lines.
    pub rates: [Option<f64>; 3],
}

/// Why one run case printed no listing.
enum Stop {
    /// EXEC's Newton loop stopped without trimming the case (T759):
    /// `run case N of X.run: <AVL's message>`; `--case all` skips it.
    TrimFailed(String),
    /// Any other error, as printed after `volar solve: `.
    Error(String),
}

/// `--timing`'s stage names (T355), in the order they run.
pub const SETUP_STAGE: &str = "setup (AIC, LU, unit solutions, velocity matrices)";
/// The solve at the state.
pub const SOLVE_STAGE: &str = "solve (GAMSUM, VELSUM, forces)";
/// EXEC's whole trim, instead of the two above.
pub const TRIM_STAGE: &str = "trim (EXEC: setup and Newton steps)";
/// The listings' text, after the solve.
pub const LISTING_STAGE: &str = "listings";
/// `volar grid --timing`'s stage of every state's setup and solve (T953).
pub const GRID_STAGE: &str = "grid (setups and solves of every state)";

/// One run case solved.
struct Solved {
    /// The run case, from 1.
    case: usize,
    point: OperatingPoint,
    solution: Solution,
    values: TotalForceValues,
    /// The run case's title as the FT listing prints it.
    run_title: String,
    /// EXEC's Newton steps when the case was trimmed (T758), else none.
    steps: Vec<TrimStep>,
    /// `--polars` (T1171): the strips whose lookups went past a table's
    /// edge at the solved state; empty without `--polars`.
    clamps: volar_aero::polar::StripClamps,
}

/// A loaded configuration and its run cases.
struct Model<'a> {
    path: &'a Path,
    /// The run-case file read (`--run`, or the `.run` beside the file).
    run_path: PathBuf,
    name: &'a str,
    file: &'a AvlFile,
    mesh: &'a Mesh,
    run: &'a RunFile,
    overrides: &'a Overrides,
    /// T1631: controls driven to zero of a moment (control index, constraint).
    moment_zero: Vec<(usize, Constraint)>,
    /// T1631: the mass file's values (`MassValues::from_file`) for --velocity.
    mass: volar_io::run::mass::MassValues,
    /// `overrides.controls` by control index.
    controls: Vec<(usize, f64)>,
    /// `DELDES`: `overrides.designs` by design index, the rest zero.
    deldes: Vec<f64>,
    listings: Listings,
    /// The MRF files of `listings.listing` for each case solved, in
    /// order, when `listings.mrf_file` is set.
    mrf_text: std::cell::RefCell<String>,
    /// `--output FILE` (T904): the text that would go to stdout.
    sink: Option<std::cell::RefCell<String>>,
    /// `--timing` (T355): the stages of the case being solved, in order.
    stages: std::cell::RefCell<Vec<(&'static str, std::time::Duration)>>,
    /// `volar grid` (T950): the states that failed to solve, and how many
    /// the table holds.
    grid_failed: std::cell::Cell<(usize, usize)>,
    /// `--polars FILE` (T1032), read.
    polars: Option<Polars>,
}

/// The listings `volar solve` prints after the total forces (task T378),
/// in this order: AVL's FN, FS, FE and FB; or JSON instead (T351).
#[derive(Debug, Clone, Default)]
pub struct Listings {
    /// Print the solved cases as one JSON object instead of text.
    pub json: bool,
    /// FN: the forces of each surface.
    pub surfaces: bool,
    /// FS: the forces of each strip.
    pub strips: bool,
    /// FE: the vortex strengths and loads of each element.
    pub elements: bool,
    /// FB: the forces of each body.
    pub bodies: bool,
    /// `volar derivs` (T379): the derivative listing printed after FT.
    pub derivs: Option<Derivs>,
    /// `volar hinge` (T380): AVL's HM table alone, instead of FT.
    pub hinge: bool,
    /// `volar shear` (T705): names the command in messages; `listing`
    /// holds VM.
    pub shear: bool,
    /// `volar trim` (T738): every case goes through EXEC, a direct one
    /// too (its one step), as OPER's X command does.
    pub trim: bool,
    /// `--trace` (T758): EXEC's iteration listing before each trimmed
    /// case's totals.
    pub trace: bool,
    /// `--mrf DIR` (T717): also write AVL's machine-readable files of
    /// each solved case into this folder.
    pub mrf: Option<std::path::PathBuf>,
    /// `--listing CMD` (T748): print these listings (through
    /// `SolvedState`) instead of the default text.
    pub listing: Vec<Listing>,
    /// `volar shear --mrf FILE` (T734): also write the MRF file of each
    /// listing in `listing` of every case solved into this file.
    pub mrf_file: Option<std::path::PathBuf>,
    /// `--run FILE` (T903): read the run cases from this file instead of
    /// the `.run` file beside the `.avl` file.
    pub run: Option<std::path::PathBuf>,
    /// `--output FILE` (T904): write the listing (or JSON) to this file
    /// instead of stdout.
    pub output: Option<std::path::PathBuf>,
    /// `--force` (T904): replace an existing `--output` file.
    pub force: bool,
    /// `volar trim --max-iterations N` (T910): EXEC's iteration limit
    /// instead of AVL's `NITMAX` (20).
    pub max_iterations: Option<usize>,
    /// `--quiet` (T916): no `.avl` or `.run` warnings on stderr.
    pub quiet: bool,
    /// `volar run FILE.run` (T114): `volar solve --case all` under its own
    /// name (messages say `volar run:`).
    pub as_run: bool,
    /// `volar loads` (T994): instead of FT, every load of the state
    /// (`Prepared::loads`) times this dynamic pressure, as
    /// `volar_aero::loads::write_csv` writes them.
    pub loads: Option<f64>,
    /// `volar loads --json` (T1210): the loads as one JSON object instead
    /// of the CSV (docs/schema/loads.schema.json).
    pub loads_json: bool,
    /// `volar loads --resultant` (T1164): each kind's summed force and its
    /// moment about the reference point on stderr.
    pub loads_resultant: bool,
    /// `volar loads --couples` (T1118, with `--polars`): a `couple` line
    /// per strip with its section moment after the other loads.
    pub loads_couples: bool,
    /// `volar solve --timing` (T355): each case's stage times on stderr.
    pub timing: bool,
    /// `volar check --solve` (T941): solve every run case and print what
    /// went wrong as check diagnostics instead of any listing.
    pub check_solve: bool,
    /// `volar grid` (T950): instead of FT, the sweep table about the
    /// case's state.
    pub grid: Option<Grid>,
    /// `volar solve --polars FILE` (T1032), `volar trim --polars FILE`
    /// (T1105) and `volar grid --polars FILE` (T1104): each strip's
    /// profile drag and section moment from the section polars this side
    /// file names
    /// (`volar_aero::polar::solve_with_span_polars_clamps`, and
    /// `volar_aero::exec::exec_with_polars` for a trim).
    pub polars: Option<PathBuf>,
    /// `volar solve/trim --polars FILE --karman-tsien` (T1339): read the
    /// polars with the Karman-Tsien rule
    /// (`volar_aero::polar::SpanPolars::karman_tsien`).
    pub karman_tsien: bool,
    /// `volar solve/trim --polars FILE --wave-drag KAPPA` (T1354): Lock's
    /// wave drag with Korn's technology factor KAPPA
    /// (`volar_aero::polar::SpanPolars::wave_drag`).
    pub wave_drag: Option<f64>,
    /// `volar solve/trim/grid --karman-tsien --kappa KAPPA` (T1379): the
    /// critical Mach checks' technology factor without `--wave-drag`.
    pub kappa: Option<f64>,
    /// `volar derivs --alpha-dot` (T1106): VOLAR's alpha-dot block
    /// (`volar_aero::operx::alpha_dot_text`) after the ST listing.
    pub alpha_dot: bool,
    /// With `alpha_dot`: the lags along the freestream
    /// (`volar_aero::lag::alpha_dot_derivatives_along`,
    /// `beta_dot_derivatives_along`, T1315) instead of x.
    pub lag_along: bool,
    /// `volar derivs --lag-pairs` (T1331): with `alpha_dot`, the lag pairs
    /// by surface name (`volar_aero::lag::lag_distances_named`) instead of
    /// the COMPONENT rule.
    pub lag_pairs: Vec<(String, String)>,
}

/// `--polars` (T1032): the section polars and the units of the run
/// case's velocity and density and of the geometry (T1125:
/// `volar_aero::polar::unit_scales` of the `.mass` file, SI without one)
/// for the strips' Reynolds numbers.
pub(crate) struct Polars {
    pub(crate) span: volar_aero::polar::SpanPolars,
    pub(crate) scales: volar_aero::polar::UnitScales,
    /// The side file's `swept` line (T1456): simple sweep theory on, set
    /// on `span` by [`Polars::with_mesh`] once the mesh is built.
    pub(crate) swept: bool,
}

impl Polars {
    /// These polars on `mesh`: swept (`SpanPolars::swept`) when the side
    /// file has the `swept` line (T1456, Kaishi's choice of 2026-12-20:
    /// every `--polars` read honours it), unchanged otherwise.
    pub(crate) fn with_mesh(mut self, mesh: &Mesh) -> Self {
        if self.swept && self.span.sweep_cos.is_none() {
            self.span = self.span.swept(mesh);
        }
        self
    }
}

/// `re_range` in JSON (T1484, T1485): `[lo, hi]`, or null for `None`.
pub(crate) fn re_range_value(range: Option<(f64, f64)>) -> Value {
    range.map_or(Value::Null, |(lo, hi)| json!([number(lo), number(hi)]))
}

/// T1461: the line before a text listing solved with swept polars read
/// from `side`.
pub(crate) fn swept_header(side: &Path) -> String {
    format!("Section polars: {} (simple sweep theory)\n", side.display())
}

/// Reads `--polars FILE` (T1032) for the configuration `file` at
/// `avl_path`: the side file (its CSVs relative to it) and the `.mass`
/// file's units (a unit name VOLAR doesn't know is refused). `Err` holds
/// the message.
pub(crate) fn read_polars(side: &Path, file: &AvlFile, avl_path: &Path) -> Result<Polars, String> {
    let shown = side.display();
    let text = std::fs::read_to_string(side).map_err(|e| format!("can't read {shown}: {e}"))?;
    let dir = side.parent().unwrap_or(Path::new(""));
    let span =
        volar_aero::polar::read_side_file(&text, file, dir).map_err(|e| format!("{shown}: {e}"))?;
    // T1456: the `swept` line switches on simple sweep theory
    // (`Polars::with_mesh` applies it).
    let swept = volar_aero::polar::side_file_swept(&text);
    let mass_path = volar_cli::mass_file::path_for(avl_path);
    let mass = volar_io::mass::read_mass_file(&mass_path).ok();
    let scales = volar_aero::polar::unit_scales(mass.as_ref())
        .map_err(|e| format!("{}: {e}", mass_path.display()))?;
    Ok(Polars {
        span,
        scales,
        swept,
    })
}

/// T1509: `command`'s stderr lines for the section polars `span` (read
/// from `side`) that would roll and yaw the symmetric airplane `file`
/// (`volar_aero::polar::symmetry_plane_warnings`), one per table and
/// surface, as `volar check --polars` prints them (T1181).
pub(crate) fn warn_symmetry_plane(
    command: &str,
    side: &Path,
    span: &volar_aero::polar::SpanPolars,
    file: &AvlFile,
) {
    for w in volar_aero::polar::symmetry_plane_warnings(span, file) {
        eprintln!("{command}: warning: {}: {w}", side.display());
    }
}

/// The controls `--cm-zero`, `--roll-zero` and `--yaw-zero` name, by
/// index, with their moment constraints (T1631; `volar modes` too, T1663),
/// or the message for an unknown or twice-named control. `controls` are
/// the ones `--control` sets.
pub(crate) fn resolve_zero_moments(
    zero_moments: &[(Constraint, String, &'static str)],
    controls: &[(usize, f64)],
    control_names: &[&str],
    name: &str,
) -> Result<Vec<(usize, Constraint)>, String> {
    let mut moment_zero = Vec::new();
    for (c, wanted, flag) in zero_moments {
        match control_names.iter().position(|n| n == wanted) {
            Some(i) if controls.iter().any(|&(k, _)| k == i) => {
                return Err(format!(
                    "{flag} {wanted}: --control already sets {wanted:?}"
                ));
            }
            Some(i) if moment_zero.iter().any(|&(k, _)| k == i) => {
                return Err(format!("{flag} {wanted}: {wanted:?} is already trimmed"));
            }
            Some(i) => moment_zero.push((i, *c)),
            None => {
                let list = if control_names.is_empty() {
                    "it has none".to_string()
                } else {
                    format!("its controls: {}", control_names.join(", "))
                };
                return Err(format!(
                    "{flag} {wanted}: {name} has no control named {wanted:?} ({list})"
                ));
            }
        }
    }
    Ok(moment_zero)
}

/// T1523: the refusal of an existing `--output` FILE without `--force`,
/// before any work, as the listings refuse it (T904): `FILE exists; add
/// --force to replace it`.
pub(crate) fn refuse_existing(output: Option<(&Path, bool)>) -> Option<String> {
    match output {
        Some((out, false)) if std::fs::symlink_metadata(out).is_ok() => Some(format!(
            "{} exists; add --force to replace it",
            out.display()
        )),
        _ => None,
    }
}

/// T1522: `text` on standard output, or with `output` = (FILE, force)
/// into FILE as `--output` writes a listing (T904: an existing file is
/// refused unless `force`). `Err` holds the message (`can't write ...`)
/// or is empty when stdout can't be written.
pub(crate) fn emit(text: &str, output: Option<(&Path, bool)>) -> Result<(), String> {
    match output {
        None => std::io::stdout()
            .lock()
            .write_all(text.as_bytes())
            .map_err(|_| String::new()),
        Some((out, force)) => {
            let written = if force {
                std::fs::write(out, text.as_bytes())
            } else {
                std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(out)
                    .and_then(|mut f| f.write_all(text.as_bytes()))
            };
            written.map_err(|e| format!("can't write {}: {e}", out.display()))
        }
    }
}

/// The JSON outputs' `swept` key (T1459): whether the side file at
/// `side` has the `swept` line (simple sweep theory on); `false` when it
/// can't be read.
pub(crate) fn swept_json(side: &Path) -> serde_json::Value {
    serde_json::Value::Bool(
        std::fs::read(side)
            .is_ok_and(|b| volar_aero::polar::side_file_swept(&String::from_utf8_lossy(&b))),
    )
}

/// `read_polars`, then the tables read with the Karman-Tsien rule when
/// `karman_tsien` is set (`--karman-tsien`, T1341).
pub(crate) fn read_polars_kt(
    side: &Path,
    file: &AvlFile,
    avl_path: &Path,
    karman_tsien: bool,
) -> Result<Polars, String> {
    let mut polars = read_polars(side, file, avl_path)?;
    polars.span.karman_tsien = karman_tsien;
    Ok(polars)
}

/// `--wave-drag KAPPA` (T1354, T1355): `polars` with Lock's wave drag
/// for `mesh`'s strips (the airfoils read beside `avl_path`); unchanged
/// without a KAPPA. The polars are first put on `mesh`
/// ([`Polars::with_mesh`]: swept when the side file says so, T1456).
pub(crate) fn with_wave_drag(
    mut polars: Polars,
    file: &AvlFile,
    mesh: &Mesh,
    avl_path: &Path,
    kappa: Option<f64>,
) -> Result<Polars, String> {
    // T1456: the side file's `swept` line.
    polars = polars.with_mesh(mesh);
    if let Some(kappa) = kappa {
        let dir = avl_path.parent().unwrap_or(Path::new(""));
        polars.span.wave_drag = Some(
            volar_aero::polar::WaveDrag::new(file, mesh, dir, kappa)
                .map_err(|e| format!("--wave-drag: {e}"))?,
        );
    }
    Ok(polars)
}

/// What a clamp note names, and whether a strip's lookup clamped it.
type ClampKind = (&'static str, fn(&volar_aero::polar::Clamped) -> bool);

/// One resultant of `volar loads --resultant` (T1164): the kind
/// (`surface`, `viscous`, `body`, `couple` or `total`), the summed force
/// and its moment.
type Resultant = (&'static str, [f64; 3], [f64; 3]);

/// `volar loads --resultant` (T1164): for each kind of load present
/// (surface, viscous, body, couple), then for all of them (`total`), the
/// summed force and its moment about `about` (`sum (point - about) x
/// force`; a couple (T1118) adds its moment and no force). With
/// `polars` (T1271) the couple line is always there (zero when no strip
/// has a section moment), so the total moment holds the section moments.
fn resultants(loads: &[volar_aero::loads::Load], about: [f64; 3], polars: bool) -> Vec<Resultant> {
    use volar_aero::loads::Load;
    let parts = |l: &Load| match l {
        Load::Surface(e) => ("surface", e.point, e.force),
        Load::Viscous(v) => ("viscous", v.point, v.force),
        Load::Body(b) => ("body", b.point, b.force),
        Load::Couple(c) => ("couple", c.point, c.moment),
    };
    let sum = |keep: &dyn Fn(&str) -> bool| {
        let (mut f, mut m) = ([0.0; 3], [0.0; 3]);
        for (kind, p, g) in loads.iter().map(parts).filter(|(k, _, _)| keep(k)) {
            let g = [g.x, g.y, g.z];
            if kind == "couple" {
                for k in 0..3 {
                    m[k] += g[k];
                }
                continue;
            }
            let r = [p.x - about[0], p.y - about[1], p.z - about[2]];
            for k in 0..3 {
                f[k] += g[k];
            }
            m[0] += r[1] * g[2] - r[2] * g[1];
            m[1] += r[2] * g[0] - r[0] * g[2];
            m[2] += r[0] * g[1] - r[1] * g[0];
        }
        (f, m)
    };
    let mut out = Vec::new();
    for kind in ["surface", "viscous", "body", "couple"] {
        if loads.iter().any(|l| parts(l).0 == kind) || (polars && kind == "couple") {
            let (f, m) = sum(&|k| k == kind);
            out.push((kind, f, m));
        }
    }
    let (f, m) = sum(&|_| true);
    out.push(("total", f, m));
    out
}

/// The stderr lines of [`resultants`] for run case `case`, one each, the
/// numbers in full precision (`{:e}`: they read back to the same bits).
fn resultant_text(case: usize, res: &[Resultant]) -> String {
    res.iter()
        .map(|(name, f, m)| {
            format!(
                "volar loads: case {case}: {name} force {:e} {:e} {:e} moment {:e} {:e} {:e}\n",
                f[0], f[1], f[2], m[0], m[1], m[2]
            )
        })
        .collect()
}

/// `volar loads --resultant` (T1301): the `total` line of [`resultants`]
/// as coefficients in AVL's body axes (x forward, z down: a half turn
/// about y from the geometry axes), so it reads against the FT listing:
/// CX, CY, CZ = the force over `q` Sref plus the run case's baseline
/// drag `cdref` along the freestream `wind` (as AVL adds `CDREF` to
/// `CFTOT`; it is no load, and it adds no moment), Cl and Cn = the moment
/// over `q` Sref Bref, Cm = over `q` Sref Cref.
fn resultant_coefficients(
    res: &[Resultant],
    q: f64,
    refs: volar_aero::sfforc::References,
    (cdref, wind): (f64, volar_geom::Vec3),
) -> [f64; 6] {
    let (_, f, m) = res.last().expect("resultants end with the total");
    let qs = q * refs.sref;
    [
        -(f[0] / qs + cdref * wind.x),
        f[1] / qs + cdref * wind.y,
        -(f[2] / qs + cdref * wind.z),
        -m[0] / (qs * refs.bref),
        m[1] / (qs * refs.cref),
        -m[2] / (qs * refs.bref),
    ]
}

/// The names of [`resultant_coefficients`]' numbers, in order.
const COEFFICIENT_NAMES: [&str; 6] = ["CX", "CY", "CZ", "Cl", "Cm", "Cn"];

/// The stderr line of [`resultant_coefficients`] for run case `case`,
/// in full precision.
fn coefficients_text(case: usize, c: &[f64; 6]) -> String {
    let words: String = COEFFICIENT_NAMES
        .iter()
        .zip(c)
        .map(|(k, x)| format!(" {k} {x:e}"))
        .collect();
    format!("volar loads: case {case}: coefficients{words}\n")
}

/// `volar loads --resultant --json` (T1267): [`resultants`] as an object
/// keyed by kind, each with `force` and `moment`.
fn resultant_json(res: &[Resultant]) -> Value {
    let v = |a: &[f64; 3]| Value::Array(a.iter().map(|x| number(*x)).collect());
    Value::Object(
        res.iter()
            .map(|(name, f, m)| ((*name).to_string(), json!({"force": v(f), "moment": v(m)})))
            .collect(),
    )
}

/// `volar loads --polars` (T1112): `Prepared::loads` with each strip's
/// viscous load from the section polars' drag instead of its `CDCL`
/// (`volar_aero::sfforc::strip_viscous_with` with `polar_drag`, every
/// strip asked, as `solve_with_span_polars` adds the drag), in the same
/// order: the element loads, the strips' viscous loads (as
/// `volar_aero::loads::viscous_loads` places them), the body loads. The
/// section moments are couples, not forces: with `couples` (T1118) each
/// strip with a section moment adds a `couple` load at the end.
fn polar_loads(
    prep: &volar_aero::Prepared,
    file: &AvlFile,
    mesh: &volar_geom::mesh::Mesh,
    point: &OperatingPoint,
    deldes: &[f64],
    span: &volar_aero::polar::SpanPolars,
    reynolds: &[f64],
    couples: bool,
) -> Result<Vec<volar_aero::loads::Load>, volar_aero::polar::PolarSolveError> {
    use volar_aero::polar::{PolarSolveError, polar_drag, polar_moment, strip_weights};
    let weights = strip_weights(file).map_err(PolarSolveError::Spacing)?;
    let drag = polar_drag(span, &weights, reynolds, point.mach);
    // T1300: the library's loops (T1118's couples after every other load).
    if couples {
        let moment = polar_moment(span, &weights, reynolds, point.mach);
        prep.loads_with_polar_moments(mesh, point, deldes, &drag, &moment)
    } else {
        prep.loads_with_polars(mesh, point, deldes, &drag)
    }
    .map_err(PolarSolveError::Solve)
}

/// `volar grid --polars` (T1104): each state solved with the section
/// polars' drag and moments (`solve_with_span_polars_clamps`, as `volar
/// solve --polars` solves one), one `Prepared` per Mach number and
/// reference point. Returns the solutions in `points`' order, the setups
/// built, every strip whose lookups clamped at any state (what clamped,
/// joined over the states), and each state's own clamped strips (T1172;
/// none for a failed state). The side file's own stops (the strips'
/// spacing) end the whole grid. With `cdw` (T1371), each solved state's
/// wave drag share of CDvis too (`volar_aero::polar::wave_drag_share`,
/// from the same setup).
fn polar_grid(
    file: &AvlFile,
    mesh: &volar_geom::mesh::Mesh,
    points: &[OperatingPoint],
    deldes: &[f64],
    span: &volar_aero::polar::SpanPolars,
    reynolds: &[f64],
    cdw: bool,
) -> Result<PolarGrid, volar_aero::polar::PolarSolveError> {
    use rayon::prelude::*;
    use volar_aero::polar::{PolarSolveError, solve_with_span_polars_clamps, wave_drag_share};
    let key = |p: &OperatingPoint| (p.mach.to_bits(), p.xyz_ref.map(f64::to_bits));
    let mut groups: Vec<GridGroup> = Vec::new();
    for (k, p) in points.iter().enumerate() {
        match groups.iter_mut().find(|(g, _)| *g == key(p)) {
            Some((_, members)) => members.push(k),
            None => groups.push((key(p), vec![k])),
        }
    }
    type Solved = Result<volar_aero::Solution, volar_aero::SolveError>;
    let mut results: Vec<Option<Solved>> = (0..points.len()).map(|_| None).collect();
    let solved: Vec<(usize, PolarState)> = groups
        .par_iter()
        .flat_map_iter(|(_, members)| {
            let first = &points[members[0]];
            let prep =
                volar_aero::Prepared::new(file, mesh, first.mach, first.xyz_ref, first.xyz_ref);
            let states: Vec<(usize, PolarState)> = match prep {
                Err(e) => members
                    .iter()
                    .map(|&k| (k, Err(PolarSolveError::Solve(e.clone()))))
                    .collect(),
                Ok(prep) => members
                    .par_iter()
                    .map(|&k| {
                        let r = solve_with_span_polars_clamps(
                            &prep,
                            file,
                            mesh,
                            &points[k],
                            deldes,
                            Some(span),
                            reynolds,
                        );
                        let r = r.and_then(|(s, c)| {
                            let share = if cdw {
                                Some(wave_drag_share(
                                    &prep,
                                    file,
                                    mesh,
                                    &points[k],
                                    deldes,
                                    Some(span),
                                    reynolds,
                                )?)
                            } else {
                                None
                            };
                            Ok((s, c, share))
                        });
                        (k, r)
                    })
                    .collect(),
            };
            states
        })
        .collect();
    let mut clamped: Vec<(usize, volar_aero::polar::Clamped)> = Vec::new();
    let mut each: Vec<volar_aero::polar::StripClamps> = vec![Vec::new(); points.len()];
    let mut shares: Vec<Option<f64>> = vec![None; points.len()];
    for (k, r) in solved {
        let r = match r {
            Err(PolarSolveError::Solve(e)) => Err(e),
            Err(e) => return Err(e),
            Ok(r) => Ok(r),
        };
        if let Ok((_, clamps, _)) = &r {
            for &(strip, c) in clamps {
                match clamped.iter_mut().find(|(s, _)| *s == strip) {
                    Some((_, all)) => {
                        all.cl |= c.cl;
                        all.reynolds |= c.reynolds;
                        all.mach |= c.mach;
                    }
                    None => clamped.push((strip, c)),
                }
            }
        }
        results[k] = Some(r.map(|(s, c, share)| {
            each[k] = c;
            shares[k] = share;
            s
        }));
    }
    clamped.sort_by_key(|&(s, _)| s);
    let results = results
        .into_iter()
        .map(|r| r.expect("every state solved"))
        .collect();
    Ok((results, groups.len(), clamped, each, shares))
}

/// `--polars --json` (T1171, T1172): one object per clamped strip (from
/// 1) with what was outside its table.
pub(crate) fn clamped_json(clamps: &volar_aero::polar::StripClamps) -> Value {
    clamps
        .iter()
        .map(|&(j, c)| {
            json!({
                "strip": j + 1,
                "cl": c.cl,
                "reynolds": c.reynolds,
                "mach": c.mach,
            })
        })
        .collect()
}

/// `volar grid --polars`'s extras for the JSON rows: each state's clamped
/// strips (T1172) and its strips past Korn's critical Mach (T1370) and in
/// the band below it (T1375), and with `--wave-drag` its wave drag's
/// share of CDvis (T1371).
type GridPolarExtras = (
    Vec<volar_aero::polar::StripClamps>,
    Vec<(Vec<usize>, Vec<usize>)>,
    Vec<Option<f64>>,
);

/// What [`polar_grid`] returns: the states' solutions, the setups built
/// and the clamped strips, joined and per state, and each state's wave
/// drag share of CDvis (T1371; `None` unless asked for and solved).
type PolarGrid = (
    Vec<Result<volar_aero::Solution, volar_aero::SolveError>>,
    usize,
    volar_aero::polar::StripClamps,
    Vec<volar_aero::polar::StripClamps>,
    Vec<Option<f64>>,
);
/// A setup's key in [`polar_grid`] (Mach number and reference point
/// bits) and the states it serves.
type GridGroup = ((u64, [u64; 3]), Vec<usize>);
/// One state of [`polar_grid`]: its solution, clamped strips and wave
/// drag share.
type PolarState = Result<
    (
        volar_aero::Solution,
        volar_aero::polar::StripClamps,
        Option<f64>,
    ),
    volar_aero::polar::PolarSolveError,
>;

/// `--polars` (T1100): the strips (numbered from 1, runs as `a-b`) whose
/// polar lookups went past a table's edge, by what was outside: the lift
/// coefficient, the Reynolds number, the Mach number.
pub(crate) fn clamp_note(clamps: &volar_aero::polar::StripClamps) -> String {
    let kinds: [ClampKind; 3] = [
        ("lift coefficient", |c| c.cl),
        ("Reynolds number", |c| c.reynolds),
        ("Mach number", |c| c.mach),
    ];
    let mut parts = Vec::new();
    for (name, on) in kinds {
        let strips: Vec<usize> = clamps
            .iter()
            .filter(|(_, c)| on(c))
            .map(|(j, _)| j + 1)
            .collect();
        if strips.is_empty() {
            continue;
        }
        parts.push(format!("{name} on {}", strip_runs(&strips)));
    }
    format!(
        "section polars read past their tables' edges ({})",
        parts.join("; ")
    )
}

/// `strip 3` or `strips 1-4, 9`: strip numbers (from 1, increasing) with
/// their runs joined as `a-b`.
pub(crate) fn strip_runs(strips: &[usize]) -> String {
    let mut runs: Vec<String> = Vec::new();
    let mut k = 0;
    while k < strips.len() {
        let mut e = k;
        while e + 1 < strips.len() && strips[e + 1] == strips[e] + 1 {
            e += 1;
        }
        runs.push(if e == k {
            strips[k].to_string()
        } else {
            format!("{}-{}", strips[k], strips[e])
        });
        k = e + 1;
    }
    let s = if strips.len() == 1 { "" } else { "s" };
    format!("strip{s} {}", runs.join(", "))
}

/// `--karman-tsien` (T1344, T1045): the warning naming the strips whose
/// critical Mach number (`critical`, one per strip) `mach` passes, and the
/// one naming those within [`CRITICAL_BAND`] below theirs, each when it
/// names any; `command` is the command's name (`volar solve`), `name` the
/// .avl file's.
pub(crate) fn print_critical_lines(
    command: &str,
    case: usize,
    name: &str,
    mach: f64,
    critical: &[f64],
) {
    let (past, near) = critical_bands(critical, mach);
    if !past.is_empty() {
        eprintln!(
            "{command}: warning: run case {case} of {name}: Mach {mach} passes Korn's critical Mach on {} (the Karman-Tsien rule no longer holds there)",
            strip_runs(&past)
        );
    }
    // T1045 (plan C3): the strips within CRITICAL_BAND below theirs.
    if !near.is_empty() {
        eprintln!(
            "{command}: warning: run case {case} of {name}: Mach {mach} is within {CRITICAL_BAND} of Korn's critical Mach on {} (drag rise is near)",
            strip_runs(&near)
        );
    }
}

/// `volar modes/response/locus --polars --karman-tsien` (T1384): the
/// critical Mach lines of each trimmed case of `outcomes` (from its
/// `CaseSystem::strip_cl`), as `volar solve` prints them; the kappa is
/// `--wave-drag`'s, else `--kappa`'s, else the conventional 0.87. Nothing
/// without the rule. `Err` with the message when the airfoils can't be
/// read.
pub(crate) fn warn_dynamics_critical(
    command: &str,
    (file, mesh, avl_path): (&AvlFile, &Mesh, &Path),
    outcomes: &[(usize, volar_cli::dynamics::Outcome)],
    polars: &Polars,
    kappa: Option<f64>,
) -> Result<(), String> {
    use volar_aero::compress::{KAPPA_CONVENTIONAL, strip_critical_machs, strip_thickness_ratios};
    if !polars.span.karman_tsien {
        return Ok(());
    }
    let name = avl_path.display().to_string();
    let dir = avl_path.parent().unwrap_or(Path::new(""));
    let kappa = polars
        .span
        .wave_drag
        .as_ref()
        .map_or(kappa.unwrap_or(KAPPA_CONVENTIONAL), |w| w.kappa);
    for (k, outcome) in outcomes {
        if let volar_cli::dynamics::Outcome::System(cs) = outcome
            && let Some((cl, mach)) = &cs.strip_cl
        {
            let t = strip_thickness_ratios(file, dir)
                .map_err(|e| format!("run case {k} of {name}: {e}"))?;
            let critical = strip_critical_machs(mesh, cl, &t, kappa);
            print_critical_lines(command, *k, &name, *mach, &critical);
        }
    }
    Ok(())
}

/// Past and near critical-Mach strip lists of one case.
pub(crate) type CriticalLists = (Vec<usize>, Vec<usize>);

/// `volar modes --json --polars --karman-tsien` (T1385): a trimmed case's
/// strips past Korn's critical Mach and within [`CRITICAL_BAND`] below
/// it (from 1), from its `CaseSystem::strip_cl`, with technology factor
/// `kappa`; `None` for a case without strip cl. `Err` with the message
/// when the airfoils can't be read.
pub(crate) fn case_critical_lists(
    (file, mesh, avl_path): (&AvlFile, &Mesh, &Path),
    cs: &volar_cli::dynamics::CaseSystem,
    kappa: f64,
) -> Result<Option<CriticalLists>, String> {
    use volar_aero::compress::{strip_critical_machs, strip_thickness_ratios};
    let Some((cl, mach)) = &cs.strip_cl else {
        return Ok(None);
    };
    let dir = avl_path.parent().unwrap_or(Path::new(""));
    let t = strip_thickness_ratios(file, dir)
        .map_err(|e| format!("run case {} of {}: {e}", cs.case, avl_path.display()))?;
    Ok(Some(critical_bands(
        &strip_critical_machs(mesh, cl, &t, kappa),
        *mach,
    )))
}

/// T1045 (plan C3): how far below a strip's critical Mach number the
/// solve's Mach number starts the "drag rise is near" warning.
pub(crate) const CRITICAL_BAND: f64 = 0.05;

/// The strips (from 1) whose critical Mach number `mach` passes
/// (`mach > mcr`), and those in the band below it
/// (`mcr - CRITICAL_BAND < mach <= mcr`), from every strip's `critical`.
pub(crate) fn critical_bands(critical: &[f64], mach: f64) -> (Vec<usize>, Vec<usize>) {
    let mut past = Vec::new();
    let mut near = Vec::new();
    for (j, &m) in critical.iter().enumerate() {
        if mach > m {
            past.push(j + 1);
        } else if mach > m - CRITICAL_BAND {
            near.push(j + 1);
        }
    }
    (past, near)
}

/// What `volar grid` (T950) sweeps and how.
#[derive(Debug, Clone, Default)]
pub struct Grid {
    /// Each `--vary`: the variable's name (`alpha`, `beta`, `wx`, `wy`,
    /// `wz`, `mach`, `xref` or a control's name) and its values (degrees for angles and
    /// deflections), the first changing slowest.
    pub axes: Vec<(String, Vec<f64>)>,
    /// `--fast`: `Prepared::solve_batch` and moved setups.
    pub fast: bool,
    /// `--derivatives`: the table's derivative columns.
    pub derivatives: bool,
    /// `--printed-moments` (T2596): the table's `PRINTED_MOMENTS` columns.
    pub printed_moments: bool,
    /// `--json` (T952): one JSON object instead of the CSV.
    pub json: bool,
    /// `--states TABLE.csv` (T957): the states of a sweep table instead of
    /// `axes`.
    pub states: Option<PathBuf>,
    /// `--parquet FILE` (T1580): the table also as a Parquet file.
    pub parquet: Option<PathBuf>,
}

/// ST's columns of the controls or design variables.
fn columns<'a>(
    names: &[&'a str],
    derivs: &[VariableDerivative],
    far_field: &[FarFieldValues],
) -> Vec<VariableColumn<'a>> {
    names
        .iter()
        .zip(derivs)
        .zip(far_field)
        .map(|((n, d), f)| VariableColumn {
            name: n,
            derivs: *d,
            far_field: *f,
        })
        .collect()
}

/// The derivative listing `volar derivs` prints after the total forces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Derivs {
    /// AVL's ST: the stability-axis derivatives, neutral point and
    /// spiral parameter.
    Stability,
    /// AVL's SB: the geometry-axis (body-axis) derivatives.
    Body,
    /// AVL's SM (T703): stability-axis forces with body-axis moments.
    Mixed,
}

/// A number in the geometry JSON's rules: a JSON number when finite (the
/// shortest form that reads back to the same bits), else `"NaN"`,
/// `"Infinity"` or `"-Infinity"`.
pub(crate) fn number(v: f64) -> Value {
    volar_cli::modes_json::number(v)
}

/// `(name, value)` pairs as a JSON object of numbers, in order.
fn numbers(pairs: &[(&str, f64)]) -> Value {
    Value::Object(
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), number(*v)))
            .collect(),
    )
}

/// One HM line per control: its name, hinge moment and deflection.
fn hinge_rows<'a>(
    names: &[&'a str],
    solution: &Solution,
    point: &OperatingPoint,
) -> Vec<HingeRow<'a>> {
    names
        .iter()
        .zip(&solution.hinges)
        .zip(&point.delcon)
        .map(|((n, h), d)| HingeRow {
            name: n,
            chinge: h.value,
            deflection: *d,
        })
        .collect()
}

impl Model<'_> {
    /// `volar solve`, `volar derivs` or `volar hinge`, for messages.
    fn command(&self) -> &'static str {
        if self.listings.check_solve {
            "volar check"
        } else if self.listings.loads.is_some() {
            "volar loads"
        } else if self.listings.grid.is_some() {
            "volar grid"
        } else if self.listings.as_run {
            "volar run"
        } else if self.listings.hinge {
            "volar hinge"
        } else if self.listings.shear {
            "volar shear"
        } else if self.listings.trim {
            "volar trim"
        } else if self.listings.derivs.is_some() {
            "volar derivs"
        } else {
            "volar solve"
        }
    }

    /// `volar derivs --alpha-dot` (T1106): the alpha-dot and beta-dot
    /// derivatives at `point` (`volar_aero::lag::alpha_dot_derivatives`,
    /// `beta_dot_derivatives` on a setup at the point, the bodies about
    /// its reference point) as OPER's `ST` prints them with its `AD`
    /// switch on.
    fn alpha_dot_block(
        &self,
        case: usize,
        point: &volar_aero::OperatingPoint,
        dir: f64,
    ) -> Result<String, Stop> {
        let (a, b) = self.lag_derivatives(case, point)?;
        // With --lag-pairs the heading names the pairs' origin (T1331),
        // with --lag along the lag axis (T1315).
        Ok(if self.listings.lag_pairs.is_empty() {
            volar_aero::operx::alpha_dot_text_with(
                &a,
                &b,
                point.alpha,
                dir,
                self.listings.lag_along,
            )
        } else {
            volar_aero::operx::alpha_dot_text_named(&a, &b, point.alpha, dir)
        })
    }

    /// The alpha-dot and beta-dot derivatives at `point` (T1106, T1110).
    fn lag_derivatives(
        &self,
        case: usize,
        point: &volar_aero::OperatingPoint,
    ) -> Result<
        (
            volar_aero::lag::LagDerivatives,
            volar_aero::lag::LagDerivatives,
        ),
        Stop,
    > {
        let (file, mesh) = (self.file, self.mesh);
        let fail = |e: volar_aero::SolveError| {
            Stop::Error(format!(
                "can't get the alpha-dot derivatives of run case {case} of {}: {e}",
                self.name
            ))
        };
        let prep = volar_aero::Prepared::new(file, mesh, point.mach, point.xyz_ref, point.xyz_ref)
            .map_err(fail)?;
        let (a, b) = if !self.listings.lag_pairs.is_empty() {
            let pairs = volar_aero::operx::named_pairs(mesh, &self.listings.lag_pairs)
                .map_err(|e| Stop::Error(format!("--lag-pairs: {e} in {}", self.name)))?;
            (
                volar_aero::lag::alpha_dot_derivatives_with(
                    &prep,
                    file,
                    mesh,
                    point,
                    &self.deldes,
                    &pairs,
                )
                .map_err(fail)?,
                volar_aero::lag::beta_dot_derivatives_with(
                    &prep,
                    file,
                    mesh,
                    point,
                    &self.deldes,
                    &pairs,
                )
                .map_err(fail)?,
            )
        } else if self.listings.lag_along {
            (
                volar_aero::lag::alpha_dot_derivatives_along(
                    &prep,
                    file,
                    mesh,
                    point,
                    &self.deldes,
                )
                .map_err(fail)?,
                volar_aero::lag::beta_dot_derivatives_along(&prep, file, mesh, point, &self.deldes)
                    .map_err(fail)?,
            )
        } else {
            (
                volar_aero::lag::alpha_dot_derivatives(&prep, file, mesh, point, &self.deldes)
                    .map_err(fail)?,
                volar_aero::lag::beta_dot_derivatives(&prep, file, mesh, point, &self.deldes)
                    .map_err(fail)?,
            )
        };
        Ok((a, b))
    }

    /// `volar derivs --alpha-dot --json` (T1115): the block's twelve
    /// numbers (`volar_aero::operx::alpha_dot_columns`) under their names
    /// (`CLad` ... `Cnad`, `CLbd` ... `Cnbd`).
    fn alpha_dot_json(&self, s: &Solved) -> Result<Value, Stop> {
        let (a, b) = self.lag_derivatives(s.case, &s.point)?;
        let dir = AxisOptions::default().dir();
        let cols = volar_aero::operx::alpha_dot_columns(&a, &b, s.point.alpha, dir);
        let mut o = serde_json::Map::new();
        for (col, tail) in cols.iter().zip(["ad", "bd"]) {
            for (q, v) in ["CL", "CY", "CD", "Cl", "Cm", "Cn"].iter().zip(col) {
                o.insert(format!("{q}{tail}"), number(*v));
            }
        }
        Ok(Value::Object(o))
    }

    /// `--polars` (T1100): one warning naming the strips whose lookups
    /// went past a table's edge (none in `check --solve`).
    fn warn_clamps(&self, case: usize, clamps: &volar_aero::polar::StripClamps) {
        if !clamps.is_empty() && !self.listings.check_solve {
            eprintln!(
                "{}: warning: run case {case} of {}: {}",
                self.command(),
                self.name,
                clamp_note(clamps)
            );
        }
    }

    /// `--polars` (T1480): the smallest and largest of `reynolds` (each
    /// strip's) over the strips with a polar; `None` without `--polars`
    /// or when no strip has one.
    fn strip_re_range(&self, reynolds: &[f64]) -> Option<(f64, f64)> {
        let polars = self.polars.as_ref()?;
        let uncovered = crate::check::uncovered_strips(&polars.span, self.file);
        reynolds
            .iter()
            .enumerate()
            .filter(|(j, _)| !uncovered.contains(&(j + 1)))
            .map(|(_, &re)| re)
            .fold(None, |r: Option<(f64, f64)>, x| {
                Some(r.map_or((x, x), |(lo, hi)| (lo.min(x), hi.max(x))))
            })
    }

    /// `--polars --json` (T1484): run case `case`'s `re_range`, the
    /// [`Model::strip_re_range`] of its strips' Reynolds numbers as
    /// `[lo, hi]`, or null when no strip has a polar.
    fn re_range_json(&self, case: usize) -> Result<Value, Stop> {
        let Some(polars) = &self.polars else {
            return Ok(Value::Null);
        };
        let reynolds = self.strip_reynolds(case, polars.scales)?;
        Ok(re_range_value(self.strip_re_range(&reynolds)))
    }

    /// `--polars` (T1480): after a Reynolds number clamp, the smallest and
    /// largest Reynolds number of the strips with a polar (`reynolds`,
    /// each strip's), to choose the tables' runs by; text output only,
    /// as `volar polars` notes it (T1454).
    fn note_re_range(
        &self,
        case: usize,
        clamps: &volar_aero::polar::StripClamps,
        reynolds: &[f64],
    ) {
        let l = &self.listings;
        if l.check_solve
            || l.json
            || l.loads_json
            || l.grid.is_some()
            || !clamps.iter().any(|(_, k)| k.reynolds)
        {
            return;
        }
        let Some((lo, hi)) = self.strip_re_range(reynolds) else {
            return;
        };
        eprintln!(
            "{}: note: run case {case} of {}: re_range: Re {lo} to Re {hi} over the strips \
             with a polar",
            self.command(),
            self.name
        );
    }

    /// `--karman-tsien` (T1339): the polar tables are read with the
    /// Karman-Tsien rule.
    fn karman_tsien(&self) -> bool {
        self.polars.as_ref().is_some_and(|p| p.span.karman_tsien)
    }

    /// `--karman-tsien` (T1344): one warning naming the strips whose
    /// Korn critical Mach number the solve's Mach number passes
    /// ([`Model::critical_machs`] passed), where the rule no longer holds.
    fn warn_critical_mach(
        &self,
        case: usize,
        point: &volar_aero::OperatingPoint,
        solution: &volar_aero::Solution,
    ) -> Result<(), Stop> {
        let critical = self.critical_machs(case, point, solution)?;
        print_critical_lines(self.command(), case, self.name, point.mach, &critical);
        Ok(())
    }

    /// `--karman-tsien` (T1344): every strip's Korn critical Mach number
    /// (conventional kappa, or `--wave-drag`'s (T1363), the strip's cl from the spanloading, its
    /// thickness ratio and quarter-chord sweep); empty without the rule or
    /// in `check --solve`.
    fn critical_machs(
        &self,
        case: usize,
        point: &volar_aero::OperatingPoint,
        solution: &volar_aero::Solution,
    ) -> Result<Vec<f64>, Stop> {
        use volar_aero::compress::{
            KAPPA_CONVENTIONAL, strip_critical_machs, strip_thickness_ratios,
        };
        let Some(polars) = &self.polars else {
            return Ok(Vec::new());
        };
        if !polars.span.karman_tsien || self.listings.check_solve {
            return Ok(Vec::new());
        }
        let dir = self.path.parent().unwrap_or(Path::new(""));
        let t = strip_thickness_ratios(self.file, dir)
            .map_err(|e| Stop::Error(format!("run case {case} of {}: {e}", self.name)))?;
        let cl: Vec<f64> = volar_aero::outsurf::spanload_rows(self.mesh, solution, point.xyz_ref)
            .iter()
            .map(|r| r.cl)
            .collect();
        // T1363: `--wave-drag`'s kappa where it is given, so the strips
        // named are the ones the rule adds drag to.
        let kappa = polars
            .span
            .wave_drag
            .as_ref()
            .map_or(self.listings.kappa.unwrap_or(KAPPA_CONVENTIONAL), |w| {
                w.kappa
            });
        Ok(strip_critical_machs(self.mesh, &cl, &t, kappa))
    }

    /// `volar grid --karman-tsien` (T1346): one warning naming the strips
    /// past Korn's critical Mach at any of the grid's solved states, each
    /// state at its own Mach number; then (T1374) one naming the strips
    /// within `CRITICAL_BAND` below theirs at any state.
    fn warn_grid_critical_mach(
        &self,
        case: usize,
        points: &[volar_aero::OperatingPoint],
        results: &[Result<volar_aero::Solution, volar_aero::SolveError>],
    ) -> Result<(), Stop> {
        let (mut past, mut near): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
        for (p, r) in points.iter().zip(results) {
            if let Ok(solution) = r {
                let critical = self.critical_machs(case, p, solution)?;
                let (a, b) = critical_bands(&critical, p.mach);
                past.extend(a);
                // T1374: the strips within CRITICAL_BAND below theirs.
                near.extend(b);
            }
        }
        past.sort_unstable();
        past.dedup();
        near.sort_unstable();
        near.dedup();
        if !past.is_empty() {
            eprintln!(
                "{}: warning: run case {case} of {}: states of the grid pass Korn's critical Mach on {} (the Karman-Tsien rule no longer holds there)",
                self.command(),
                self.name,
                strip_runs(&past)
            );
        }
        if !near.is_empty() {
            eprintln!(
                "{}: warning: run case {case} of {}: states of the grid are within {CRITICAL_BAND} of Korn's critical Mach on {} (drag rise is near)",
                self.command(),
                self.name,
                strip_runs(&near)
            );
        }
        Ok(())
    }

    /// `--polars` (T1105): after a trim, the clamped lookups at the
    /// trimmed state (`solve_with_span_polars_clamps` there) as
    /// [`Model::warn_clamps`] names them, and returned (T1171); nothing
    /// without `--polars`.
    fn warn_trimmed_clamps(
        &self,
        case: usize,
        point: &volar_aero::OperatingPoint,
    ) -> Result<volar_aero::polar::StripClamps, Stop> {
        let Some(polars) = &self.polars else {
            return Ok(Vec::new());
        };
        let (file, mesh) = (self.file, self.mesh);
        let reynolds = self.strip_reynolds(case, polars.scales)?;
        let fail =
            |e: String| Stop::Error(format!("can't solve run case {case} of {}: {e}", self.name));
        let prep = volar_aero::Prepared::new(file, mesh, point.mach, point.xyz_ref, point.xyz_ref)
            .map_err(|e| fail(e.to_string()))?;
        let (solution, clamps) = volar_aero::polar::solve_with_span_polars_clamps(
            &prep,
            file,
            mesh,
            point,
            &self.deldes,
            Some(&polars.span),
            &reynolds,
        )
        .map_err(|e| fail(e.to_string()))?;
        self.warn_clamps(case, &clamps);
        self.note_re_range(case, &clamps, &reynolds);
        self.warn_critical_mach(case, point, &solution)?;
        Ok(clamps)
    }

    /// `--polars` (T1032): each strip's Reynolds number at run case
    /// `case`'s velocity, the viscosity at its density's ISA altitude,
    /// the velocity, density and chords turned into SI with `scales`
    /// first (T1125: `volar_aero::polar::strip_conditions_in_units`).
    fn strip_reynolds(
        &self,
        case: usize,
        scales: volar_aero::polar::UnitScales,
    ) -> Result<Vec<f64>, Stop> {
        let stop = |why: String| {
            Stop::Error(format!(
                "run case {case} of {}: --polars needs {why}",
                self.name
            ))
        };
        // Without a run file, RUNINI's velocity 0.
        let edited = self.edited_run(case);
        let parval = match edited.as_ref().unwrap_or(self.run) {
            RunFile::Read { tables, .. } => Some(tables.parval[case - 1]),
            _ => None,
        };
        let velocity = parval.map_or(0.0, |p| p[Parameter::Velocity as usize]);
        let parval = match parval {
            Some(p) if velocity.is_finite() && velocity > 0.0 => p,
            _ => {
                return Err(stop(format!(
                    "a positive velocity for the strips' Reynolds numbers (it is {velocity})"
                )));
            }
        };
        volar_aero::polar::strip_conditions_in_units(self.mesh, &parval, scales)
            .map(|c| c.reynolds)
            .map_err(|e| stop(format!("an ISA density: {e}")))
    }

    /// The run case's density and velocity, which scale the HM table's
    /// moments (RUNINI's 1 and 0 without a run file).
    fn density_velocity(&self, case: usize) -> (f64, f64) {
        let edited = self.edited_run(case);
        match edited.as_ref().unwrap_or(self.run) {
            RunFile::Read { tables, .. } => (
                tables.parval[case - 1][Parameter::Density as usize],
                tables.parval[case - 1][Parameter::Velocity as usize],
            ),
            _ => (1.0, 0.0),
        }
    }

    /// The case a `SolvedState` of run case `case` needs: the files as
    /// given, with the run cases as the overrides edit them.
    fn state_case(&self, case: usize) -> Case {
        Case {
            avl_path: self.path.to_path_buf(),
            avl: self.file.clone(),
            mass_path: volar_cli::mass_file::path_for(self.path),
            mass: None,
            run_path: self.run_path.clone(),
            run: self.edited_run(case).unwrap_or_else(|| self.run.clone()),
        }
    }

    /// With `--mrf FILE` (T734, T900), add the MRF files of `which` of
    /// `state` to what the file will hold.
    fn push_mrf(&self, state: &SolvedState, which: &[Listing]) -> Result<(), Stop> {
        if self.listings.mrf_file.is_some() {
            for w in which {
                let text = state
                    .mrf_with_designs(*w, &self.deldes)
                    .map_err(|e| Stop::Error(e.to_string()))?;
                self.mrf_text.borrow_mut().push_str(&text);
            }
        }
        Ok(())
    }

    /// `volar shear --json` (T737): one case's shear and bending-moment
    /// curves at full precision, each surface's stations from its root to
    /// its tip, with the VM listing's header numbers.
    fn shear_json(&self, s: &Solved) -> Value {
        let (file, mesh) = (self.file, self.mesh);
        let axes = AxisOptions::default();
        let refs = references(&file.header);
        let p = &s.point;
        let cnc: Vec<f64> = s.solution.strips.iter().map(|x| x.cnc).collect();
        let station = |x: &ShearStation| json!({"y": number(x.y), "shear": number(x.shear), "moment": number(x.moment)});
        let surfaces: Vec<Value> = mesh
            .surfaces
            .iter()
            .zip(shear_bending(mesh, &cnc, refs))
            .map(|(surface, c)| {
                let stations: Vec<Value> = std::iter::once(&c.root)
                    .chain(&c.strips)
                    .chain(std::iter::once(&c.tip))
                    .map(station)
                    .collect();
                json!({
                    "name": surface.name,
                    "y_min": number(c.y_min),
                    "y_max": number(c.y_max),
                    "stations": stations,
                })
            })
            .collect();
        json!({
            "case": s.case,
            "title": file.header.title,
            "Mach": number(p.mach),
            "alpha": number(p.alpha.to_degrees()),
            "beta": number(p.beta.to_degrees()),
            "CL": number(total_force_values(p, &s.solution, refs, axes).cl),
            "Sref": number(refs.sref),
            "Bref": number(refs.bref),
            "surfaces": surfaces,
        })
    }

    /// `volar hinge --json` (T736): one case's HM table at full
    /// precision; `moment` is null where AVL prints no moment column
    /// (density and velocity both 1).
    fn hinge_json(&self, s: &Solved) -> Value {
        let refs = references(&self.file.header);
        let (density, velocity) = self.density_velocity(s.case);
        let names = self.file.control_names();
        let hinges: Vec<Value> = hinge_rows(&names, &s.solution, &s.point)
            .iter()
            .map(|r| {
                json!({
                    "name": r.name,
                    "chinge": number(r.chinge),
                    "deflection": number(r.deflection),
                    "moment": hinge_moment_dimensional(r.chinge, refs, density, velocity)
                        .map_or(Value::Null, number),
                })
            })
            .collect();
        json!({
            "case": s.case,
            "Sref": number(refs.sref),
            "Cref": number(refs.cref),
            "density": number(density),
            "velocity": number(velocity),
            "hinges": hinges,
        })
    }

    /// The ST (or, for `Derivs::Mixed`, SM) derivatives of a solved case.
    fn stability_parts(
        &self,
        kind: Derivs,
        point: &OperatingPoint,
        solution: &Solution,
    ) -> BodyMomentDerivatives {
        let refs = references(&self.file.header);
        let dir = AxisOptions::default().dir();
        let t = &solution.totals;
        let fs = vinfab(point.alpha, point.beta);
        let rates = stability_rates(point.wrot, point.alpha, dir);
        let xref = point.xyz_ref[0];
        if kind == Derivs::Mixed {
            return body_moment_derivatives(t, &fs, &rates, dir, xref, refs);
        }
        let (controls, designs) = variable_derivatives(t, point.alpha, dir);
        BodyMomentDerivatives {
            forces: force_derivatives(t, &fs, &rates, refs),
            moments: moment_derivatives(t, &fs, &rates, point.alpha, dir, refs),
            controls,
            designs,
            summary: stability_summary(t, &fs, &rates, point.alpha, xref, refs),
        }
    }

    /// `volar derivs --json` (T735): one case's ST, SM or SB derivatives at
    /// full precision, keyed by AVL's names.
    fn derivs_json(&self, kind: Derivs, s: &Solved) -> Value {
        let file = self.file;
        let refs = references(&file.header);
        let dir = AxisOptions::default().dir();
        let named = |names: &[&str], rows: Vec<Vec<(String, f64)>>| -> Value {
            names
                .iter()
                .zip(rows)
                .map(|(n, row)| {
                    let mut o = serde_json::Map::new();
                    o.insert("name".into(), json!(n));
                    for (k, v) in row {
                        o.insert(k, number(v));
                    }
                    Value::Object(o)
                })
                .collect()
        };
        let (controls, designs) = (file.control_names(), file.design_names());
        if kind == Derivs::Body {
            let m = body_axis_derivatives(&s.solution.totals, dir, refs);
            let six = |c: &volar_aero::BodyAxisDeriv| {
                ["CX", "CY", "CZ", "Cl", "Cm", "Cn"]
                    .iter()
                    .map(|q| (*q).to_string())
                    .zip(c.rows())
                    .collect::<Vec<_>>()
            };
            let mut d = serde_json::Map::new();
            for (vars, cols) in [(["u", "v", "w"], &m.velocity), (["p", "q", "r"], &m.rate)] {
                for (var, c) in vars.iter().zip(cols) {
                    for (q, v) in six(c) {
                        d.insert(format!("{q}{var}"), number(v));
                    }
                }
            }
            return json!({
                "case": s.case,
                "listing": "SB",
                "derivatives": d,
                "controls": named(&controls, m.controls.iter().map(six).collect()),
                "designs": named(&designs, m.designs.iter().map(six).collect()),
            });
        }
        let p = self.stability_parts(kind, &s.point, &s.solution);
        let mut d = serde_json::Map::new();
        for (q, x) in [
            ("CL", &p.forces.cl),
            ("CY", &p.forces.cy),
            ("CD", &p.forces.cd),
            ("Cl", &p.moments.cl),
            ("Cm", &p.moments.cm),
            ("Cn", &p.moments.cn),
        ] {
            for (var, v) in [
                ("a", x.alpha),
                ("b", x.beta),
                ("p", x.p),
                ("q", x.q),
                ("r", x.r),
            ] {
                d.insert(format!("{q}{var}"), number(v));
            }
        }
        let eight = |c: &VariableDerivative, f: &FarFieldValues| {
            [
                ("CL", c.cl),
                ("CY", c.cy),
                ("CD", c.cd),
                ("Cl", c.roll),
                ("Cm", c.pitch),
                ("Cn", c.yaw),
                ("CDff", f.cd),
                ("e", f.spanef),
            ]
            .map(|(k, v)| (k.to_string(), v))
            .to_vec()
        };
        let ff = &s.solution.far_field;
        let opt = |v: Option<f64>| v.map_or(Value::Null, number);
        json!({
            "case": s.case,
            "listing": if kind == Derivs::Mixed { "SM" } else { "ST" },
            "derivatives": d,
            "controls": named(&controls, p.controls.iter().zip(&ff.d).map(|(c, f)| eight(c, f)).collect()),
            "designs": named(&designs, p.designs.iter().zip(&ff.g).map(|(c, f)| eight(c, f)).collect()),
            "neutral_point": opt(p.summary.neutral_point),
            "spiral": opt(p.summary.spiral),
        })
    }

    /// EXEC on run case `case` (from 1) with the overrides, from a fresh
    /// session's state (zero angles, rates and deflections), the bodies set
    /// up about the case's own reference point (T759, T396).
    fn exec_case(&self, case: usize) -> Result<Trimmed, Stop> {
        let (file, mesh) = (self.file, self.mesh);
        let edited = self.edited_run(case);
        let run = edited.as_ref().unwrap_or(self.run);
        let n = file.control_names().len();
        let mut c = case_constraints(run, &file.header, n, case - 1)
            .map_err(|e| Stop::Error(format!("{}: {e}", self.run_name())))?;
        if edited.is_none() {
            // AVL's default case (no run file): the overrides set the
            // values of the variables' own constraints.
            let o = self.overrides;
            if let Some(a) = o.alpha {
                c.conval[Constraint::Alpha.index() - 1] = a;
            }
            if let Some(cl) = o.cl {
                c.icon[Variable::Alpha as usize] = Constraint::Cl.index();
                c.conval[Constraint::Cl.index() - 1] = cl;
            }
            if let Some(b) = o.beta {
                c.conval[Constraint::Beta.index() - 1] = b;
            }
            if let Some(m) = o.mach {
                c.mach = m;
            }
            for &(i, deg) in &self.controls {
                c.conval[ICTOT + i] = deg;
            }
        }
        let start = Session::new().start(&c, n);
        let niter = self.listings.max_iterations.unwrap_or(TRIM_ITERATIONS);
        let r = match &self.polars {
            // T1101: EXEC with the section polars' drag and moments
            // (a direct case's one step for the JSON's `trim`).
            Some(polars) => {
                use volar_aero::polar::{polar_drag, polar_moment, strip_weights};
                let reynolds = self.strip_reynolds(case, polars.scales)?;
                // The lattice was built from the same strips, so its stop
                // came first.
                let weights = strip_weights(file)
                    .map_err(|e| Stop::Error(format!("{}: spanwise spacing: {e:?}", self.name)))?;
                let drag = polar_drag(&polars.span, &weights, &reynolds, start.mach);
                let moment = polar_moment(&polars.span, &weights, &reynolds, start.mach);
                let prep = volar_aero::Prepared::new(file, mesh, start.mach, c.xyz_ref, c.xyz_ref)
                    .map_err(|e| {
                        Stop::Error(format!("can't solve run case {case} of {}: {e}", self.name))
                    })?;
                volar_aero::exec::exec_with_polars(
                    &prep,
                    file,
                    mesh,
                    &c.icon,
                    &c.conval,
                    &start,
                    &self.deldes,
                    niter,
                    AxisOptions::default(),
                    volar_aero::TrimOptions::default(),
                    &drag,
                    &moment,
                )
            }
            None => exec(
                file,
                mesh,
                &c.icon,
                &c.conval,
                &start,
                &self.deldes,
                niter,
                AxisOptions::default(),
                c.xyz_ref,
            ),
        };
        r.map_err(|e| {
            Stop::TrimFailed(format!(
                "run case {case} of {}: {}",
                self.run_name(),
                e.to_string().trim_end()
            ))
        })
    }

    /// The `.run` file's name as messages print it.
    fn run_name(&self) -> String {
        self.run_path.display().to_string()
    }

    /// `volar solve --json` (T351): every case asked for as one object;
    /// cases whose trim fails are listed under `skipped` (exit code 1).
    fn print_json(&self, case: CaseArg) -> ExitCode {
        let cases: Vec<usize> = match case {
            CaseArg::One(k) => vec![k],
            CaseArg::List(ks) => ks,
            CaseArg::All => {
                let n = match self.run {
                    RunFile::Read { tables, .. } => tables.nrun,
                    _ => 1,
                };
                if n == 0 {
                    eprintln!(
                        "{}: {} holds no run cases",
                        self.command(),
                        self.run_path.display()
                    );
                    return ExitCode::FAILURE;
                }
                (1..=n).collect()
            }
        };
        let mut solved = Vec::new();
        let mut skipped = Vec::new();
        for k in cases {
            let solved_json = |s: &Solved| {
                // T1174: the listings' cases name the clamped strips too.
                // T1386: and the critical-Mach strips.
                let with_clamps = |mut v: Value| {
                    if self.polars.is_some() {
                        v["clamped"] = clamped_json(&s.clamps);
                        // T1484: the strips' Reynolds number range.
                        v["re_range"] = self.re_range_json(s.case)?;
                    }
                    self.add_critical_json(s, &mut v)?;
                    // T1415: and the wave drag's share of CD (T1412).
                    if let Some(cdw) = self.wave_drag_share(s.case, &s.point)? {
                        v["cdw"] = number(cdw);
                    }
                    Ok(v)
                };
                if self.listings.hinge {
                    with_clamps(self.hinge_json(s))
                } else if self.listings.shear {
                    with_clamps(self.shear_json(s))
                } else if let Some(kind) = self.listings.derivs {
                    let mut v = self.derivs_json(kind, s);
                    // T1115: the alpha-dot block's numbers.
                    if self.listings.alpha_dot {
                        v["alpha_dot"] = self.alpha_dot_json(s)?;
                    }
                    with_clamps(v)
                } else {
                    self.json(s)
                }
            };
            match self.solved(k) {
                Ok(s) => match solved_json(&s) {
                    Ok(v) => solved.push(v),
                    Err(Stop::TrimFailed(why) | Stop::Error(why)) => {
                        eprintln!("{}: {why}", self.command());
                        return ExitCode::FAILURE;
                    }
                },
                Err(Stop::TrimFailed(why)) => {
                    skipped.push(json!({"case": k, "message": why}));
                }
                Err(Stop::Error(msg)) => {
                    eprintln!("{}: {msg}", self.command());
                    return ExitCode::FAILURE;
                }
            }
        }
        let run = match self.run {
            RunFile::Read { .. } => Value::String(self.run_path.display().to_string()),
            _ => Value::Null,
        };
        let failed = !skipped.is_empty();
        let mut out = json!({
            "file": self.name,
            "run": run,
            "cases": solved,
            "skipped": skipped,
        });
        // T1101: the side file `--polars` read, as given.
        if let Some(p) = &self.listings.polars {
            out["polars"] = Value::String(p.display().to_string());
            out["swept"] = swept_json(p);
        }
        // T1350: the tables read with the Karman-Tsien rule.
        if self.karman_tsien() {
            out["karman_tsien"] = Value::Bool(true);
        }
        // T1355: Lock's wave drag's kappa.
        if let Some(k) = self.listings.wave_drag {
            out["wave_drag"] = number(k);
        }
        // T1336: the alpha-dot block's lag model, as `volar modes` names it.
        if self.listings.alpha_dot {
            if !self.listings.lag_pairs.is_empty() {
                out["lag"] = Value::String("pairs".into());
                out["lag_pairs"] = json!(self.listings.lag_pairs);
            } else if self.listings.lag_along {
                out["lag"] = Value::String("along".into());
            }
        }
        if !self.emit(&format!("{out}\n")) || failed {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        }
    }

    /// One solved case as JSON: the raw numbers the FT and FS listings
    /// print (and the C.P. as the MRF file writes it).
    fn json(&self, s: &Solved) -> Result<Value, Stop> {
        let (file, mesh) = (self.file, self.mesh);
        let axes = AxisOptions::default();
        let refs = references(&file.header);
        let p = &s.point;
        let v = &s.values;
        let controls: Vec<Value> = file
            .control_names()
            .iter()
            .zip(&p.delcon)
            .map(|(n, d)| json!({"name": n, "deflection": number(*d)}))
            .collect();
        let designs: Vec<Value> = file
            .design_names()
            .iter()
            .zip(&self.deldes)
            .map(|(n, d)| json!({"name": n, "deflection": number(*d)}))
            .collect();
        let surfaces: Vec<Value> = strip_force_blocks(mesh, &s.solution, p.xyz_ref, axes.dir())
            .iter()
            .map(|b| {
                let r = &b.surface;
                let strips: Vec<Value> = b
                    .strips
                    .iter()
                    .enumerate()
                    .map(|(jj, t)| {
                        let mut o = numbers(&[
                            ("Xle", t.le[0]),
                            ("Yle", t.le[1]),
                            ("Zle", t.le[2]),
                            ("chord", t.chord),
                            ("area", t.area),
                            ("c_cl", t.cnc),
                            ("ai", t.dwwake),
                            ("cl_norm", t.cl_perp),
                            ("cl", t.cl),
                            ("cd", t.cd),
                            ("cdv", t.cdv),
                            ("cm_c4", t.cm_c4),
                            ("cm_LE", t.cm_le),
                            ("xcp", t.xcp_raw()),
                        ]);
                        o["number"] = json!(b.first_strip + jj);
                        // T1690: each vortex's Delta Cp (FE's dCp), front
                        // to back, with --elements.
                        if self.listings.elements {
                            let st = &mesh.strips[b.first_strip - 1 + jj];
                            let range = st.first_vortex..st.first_vortex + st.n_vortices;
                            let dcp = &s.solution.dcp[range.clone()];
                            o["dcp"] = dcp.iter().map(|x| number(*x)).collect::<Vec<_>>().into();
                            // T1698: each vortex's chordwise place, the
                            // bound leg's midpoint (FE's X) from the leading
                            // edge over the chord.
                            o["x_c"] = mesh.vortices[range]
                                .iter()
                                .map(|v| {
                                    number((0.5 * (v.left.x + v.right.x) - st.le.x) / st.chord)
                                })
                                .collect::<Vec<_>>()
                                .into();
                        }
                        o
                    })
                    .collect();
                let mut o = numbers(&[
                    ("area", r.area),
                    ("mean_chord", r.mean_chord),
                    ("CL", r.cl),
                    ("CD", r.cd),
                    ("Cm", r.cm),
                    ("CY", r.cy),
                    ("CY_stability", r.cy_stability),
                    ("Cn", r.cn),
                    ("Cl", r.cl_roll),
                    ("CDv", r.cdv),
                    ("CL_surface", r.cl_local),
                    ("CD_surface", r.cd_local),
                ]);
                o["name"] = json!(r.name);
                o["chordwise"] = json!(b.n_chord);
                o["strips"] = Value::Array(strips);
                o
            })
            .collect();
        // T770: EXEC's steps (a direct case's one step from running EXEC
        // on it, as AVL does).
        let steps = if s.steps.is_empty() {
            self.exec_case(s.case)?.steps
        } else {
            s.steps.clone()
        };
        let trim: Vec<Value> = steps
            .iter()
            .map(|t| {
                let list = |v: &[f64]| v.iter().map(|x| number(*x)).collect::<Vec<_>>();
                json!({
                    "alpha": number(t.alpha),
                    "beta": number(t.beta),
                    "wrot": list(&[t.wrot.x, t.wrot.y, t.wrot.z]),
                    "deflections": list(&t.delcon),
                    "step": list(&t.step),
                    "residuals": list(&t.residuals),
                    "largest_residual": number(t.largest_residual),
                })
            })
            .collect();
        let mut case = json!({
            "case": s.case,
            "title": s.run_title.trim(),
            "configuration": file.header.title,
            "axes": if axes.standard_axes { "standard" } else { "geometry" },
            "reference": {
                "Sref": number(refs.sref),
                "Cref": number(refs.cref),
                "Bref": number(refs.bref),
                "xyz": p.xyz_ref.iter().map(|x| number(*x)).collect::<Vec<_>>(),
            },
            "counts": {
                "surfaces": mesh.surfaces.len(),
                "strips": mesh.strips.len(),
                "vortices": mesh.vortices.len(),
            },
            "state": numbers(&[
                ("alpha", v.alpha),
                ("beta", v.beta),
                ("Mach", v.mach),
                ("pb/2V", v.pb2v),
                ("qc/2V", v.qc2v),
                ("rb/2V", v.rb2v),
                ("p'b/2V", v.pb2v_s),
                ("r'b/2V", v.rb2v_s),
            ]),
            "controls": controls,
            "designs": designs,
            "totals": numbers(&[
                ("CX", v.cx),
                ("CY", v.cy),
                ("CZ", v.cz),
                ("Cl", v.cl_roll),
                ("Cm", v.cm),
                ("Cn", v.cn),
                ("Cl'", v.cl_roll_s),
                ("Cn'", v.cn_s),
                ("CL", v.cl),
                ("CD", v.cd),
                ("CDvis", v.cdv),
                ("CDind", v.cdi),
                ("CLff", v.clff),
                ("CDff", v.cdff),
                ("CYff", v.cyff),
                ("e", v.e),
            ]),
            "surfaces": surfaces,
            "trim": trim,
            // T940: VOLAR's own solver warnings (T995), as text.
            "warnings": s
                .solution
                .warnings
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
        });
        // T1171: with `--polars`, the strips whose lookups went past a
        // table's edge, by what was outside (the warning's strips).
        if self.polars.is_some() {
            case["clamped"] = clamped_json(&s.clamps);
            // T1484: the strips' Reynolds number range (as `volar polars
            // --json` has it, T1453).
            case["re_range"] = self.re_range_json(s.case)?;
        }
        self.add_critical_json(s, &mut case)?;
        // T1412: with --wave-drag, Lock's wave drag's share of CD (as T1371
        // gives grid rows).
        if let Some(cdw) = self.wave_drag_share(s.case, &s.point)? {
            case["cdw"] = number(cdw);
        }
        Ok(case)
    }

    /// `--polars --wave-drag` (T1412): the wave drag's share of CD at the
    /// solved state (`volar_aero::polar::wave_drag_share`, the solve's own
    /// lookups and projection) of run case `case` at `point`; `None`
    /// without the rule.
    fn wave_drag_share(&self, case: usize, point: &OperatingPoint) -> Result<Option<f64>, Stop> {
        let Some(polars) = &self.polars else {
            return Ok(None);
        };
        if polars.span.wave_drag.is_none() {
            return Ok(None);
        }
        let (file, mesh, p) = (self.file, self.mesh, point);
        let fail =
            |e: String| Stop::Error(format!("can't solve run case {case} of {}: {e}", self.name));
        let reynolds = self.strip_reynolds(case, polars.scales)?;
        let prep = volar_aero::Prepared::new(file, mesh, p.mach, p.xyz_ref, p.xyz_ref)
            .map_err(|e| fail(e.to_string()))?;
        volar_aero::polar::wave_drag_share(
            &prep,
            file,
            mesh,
            p,
            &self.deldes,
            Some(&polars.span),
            &reynolds,
        )
        .map(Some)
        .map_err(|e| fail(e.to_string()))
    }

    /// With `--karman-tsien`, a case's JSON gets the strips past Korn's
    /// critical Mach (T1347, the warning's strips) and those within
    /// [`CRITICAL_BAND`] below theirs (T1376, the second warning's
    /// strips). `volar solve` and, from T1386, the derivs, hinge and shear
    /// listings.
    fn add_critical_json(&self, s: &Solved, case: &mut Value) -> Result<(), Stop> {
        if self.karman_tsien() {
            let machs = self.critical_machs(s.case, &s.point, &s.solution)?;
            let (past, near) = critical_bands(&machs, s.point.mach);
            case["critical_mach_strips"] = json!(past);
            case["near_critical_strips"] = json!(near);
        }
        Ok(())
    }

    /// The run file with run case `case` (from 1) edited as a `.run`
    /// file's lines would set the overrides: each overridden variable
    /// constrained by its own value. `None` without a run file read (the
    /// default case then takes the overrides in
    /// [`Self::edited_default_point`]) or without overrides.
    fn edited_run(&self, case: usize) -> Option<RunFile> {
        let targets = self.targets();
        if targets.is_empty() {
            return None;
        }
        let RunFile::Read { tables, report } = self.run else {
            return None;
        };
        let mut tables = tables.clone();
        let r = references(&self.file.header);
        let refs = volar_io::run::flight::FlightReferences {
            sref: r.sref,
            cref: r.cref,
            bref: r.bref,
        };
        volar_cli::trim_edit::edit_case(&mut tables, case, &targets, refs, &self.mass);
        Some(RunFile::Read {
            tables,
            report: report.clone(),
        })
    }

    /// The overrides as [`volar_cli::trim_edit::TrimTargets`] (T1663: the
    /// edit `volar modes` shares).
    fn targets(&self) -> volar_cli::trim_edit::TrimTargets {
        let o = self.overrides;
        volar_cli::trim_edit::TrimTargets {
            alpha: o.alpha,
            cl: o.cl,
            beta: o.beta,
            rates: o.rates,
            controls: self.controls.clone(),
            moment_zero: self.moment_zero.clone(),
            velocity: o.velocity,
            mach: o.mach,
        }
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

    /// Run case `case` (from 1), solved afresh: the bodies set up about
    /// the case's own reference point (T098).
    fn solved(&self, case: usize) -> Result<Solved, Stop> {
        let (file, mesh) = (self.file, self.mesh);
        let edited = self.edited_run(case);
        let run = edited.as_ref().unwrap_or(self.run);
        let axes = AxisOptions::default();
        let control_names = file.control_names();
        let deldes = &self.deldes;
        let mut clamped = Vec::new();
        let (point, solution, steps) =
            match operating_point(run, &file.header, control_names.len(), case - 1, axes) {
                Ok(_) if self.listings.trim => {
                    // T738: AVL's X command runs EXEC on a direct case too.
                    let t = self.timed(TRIM_STAGE, || self.exec_case(case))?;
                    clamped = self.warn_trimmed_clamps(case, &t.point)?;
                    (t.point, t.solution, t.steps)
                }
                Ok(p) => {
                    let p = if edited.is_none() {
                        self.edited_default_point(p)
                    } else {
                        p
                    };
                    let cant = |e: volar_aero::SolveError| {
                        Stop::Error(format!("can't solve run case {case} of {}: {e}", self.name))
                    };
                    let solution = if let Some(polars) = &self.polars {
                        let reynolds = self.strip_reynolds(case, polars.scales)?;
                        let prep = self.timed(SETUP_STAGE, || {
                            volar_aero::Prepared::new(file, mesh, p.mach, p.xyz_ref, p.xyz_ref)
                        });
                        let prep = prep.map_err(cant)?;
                        let (solution, clamps) = self
                            .timed(SOLVE_STAGE, || {
                                volar_aero::polar::solve_with_span_polars_clamps(
                                    &prep,
                                    file,
                                    mesh,
                                    &p,
                                    deldes,
                                    Some(&polars.span),
                                    &reynolds,
                                )
                            })
                            .map_err(|e| {
                                Stop::Error(format!(
                                    "can't solve run case {case} of {}: {e}",
                                    self.name
                                ))
                            })?;
                        // T1100: which strips read past a table's edge.
                        self.warn_clamps(case, &clamps);
                        self.note_re_range(case, &clamps, &reynolds);
                        self.warn_critical_mach(case, &p, &solution)?;
                        clamped = clamps;
                        solution
                    } else if self.listings.timing {
                        // `solve`'s two halves, timed apart: the same calls.
                        let prep = self.timed(SETUP_STAGE, || {
                            volar_aero::Prepared::new(file, mesh, p.mach, p.xyz_ref, p.xyz_ref)
                        });
                        let prep = prep.map_err(cant)?;
                        self.timed(SOLVE_STAGE, || prep.solve(file, mesh, &p, deldes))
                            .map_err(cant)?
                    } else {
                        solve(file, mesh, &p, deldes).map_err(cant)?
                    };
                    (p, solution, Vec::new())
                }
                Err(volar_aero::DirectError::Trimmed { .. }) => {
                    // T759: EXEC's Newton loop from a fresh session's state
                    // (zero angles, rates and deflections), the bodies set
                    // up about the case's own reference point (T396).
                    let t = self.timed(TRIM_STAGE, || self.exec_case(case))?;
                    clamped = self.warn_trimmed_clamps(case, &t.point)?;
                    (t.point, t.solution, t.steps)
                }
                Err(e) => {
                    let source = match run {
                        RunFile::Read { .. } => self.run_name(),
                        _ => format!(
                            "{} (no run-case file read: AVL's one default case)",
                            self.name
                        ),
                    };
                    return Err(Stop::Error(format!("{source}: {e}")));
                }
            };
        // T1015: VOLAR's own solver warnings (a nearly singular influence
        // matrix, T995), which AVL does not give, on stderr so scripts
        // see them; stdout stays AVL's listing.
        for w in solution
            .warnings
            .iter()
            .filter(|_| !self.listings.check_solve)
        {
            eprintln!(
                "{}: warning: run case {case} of {}: {w}",
                self.command(),
                self.name
            );
        }
        let refs = references(&file.header);
        let values = total_force_values(&point, &solution, refs, axes);
        let run_title = match run {
            RunFile::Read { tables, .. } => tables.titles[case - 1]
                .clone()
                .unwrap_or_else(|| UNNAMED.trim_start().to_string()),
            _ => UNNAMED.to_string(),
        };
        Ok(Solved {
            case,
            point,
            solution,
            values,
            run_title,
            steps,
            clamps: clamped,
        })
    }

    /// `volar loads` (T994): every load of run case `case`'s solved state
    /// `point` (the bodies set up about its reference point, as the solve
    /// did), each force times `q`, as CSV.
    fn loads_csv(
        &self,
        case: usize,
        (point, solution): (&OperatingPoint, &volar_aero::Solution),
        q: f64,
        clamps: &volar_aero::polar::StripClamps,
    ) -> Result<String, Stop> {
        use volar_aero::loads::{Load, write_csv};
        let (file, mesh) = (self.file, self.mesh);
        let fail = |e: volar_aero::SolveError| {
            Stop::Error(format!(
                "can't compute the loads of run case {case} of {}: {e}",
                self.name
            ))
        };
        let prep = volar_aero::Prepared::new(file, mesh, point.mach, point.xyz_ref, point.xyz_ref)
            .map_err(fail)?;
        let times = |v: volar_geom::Vec3| volar_geom::Vec3::new(q * v.x, q * v.y, q * v.z);
        let loads = match &self.polars {
            // T1112: the viscous loads from the section polars' drag.
            Some(polars) => {
                let reynolds = self.strip_reynolds(case, polars.scales)?;
                polar_loads(
                    &prep,
                    file,
                    mesh,
                    point,
                    &self.deldes,
                    &polars.span,
                    &reynolds,
                    // T1271: `--resultant` sums the couples even when the
                    // CSV leaves them out.
                    self.listings.loads_couples || self.listings.loads_resultant,
                )
                .map_err(|e| {
                    Stop::Error(format!(
                        "can't compute the loads of run case {case} of {}: {e}",
                        self.name
                    ))
                })?
            }
            None => prep.loads(mesh, point, &self.deldes).map_err(fail)?,
        };
        let loads: Vec<Load> = loads
            .into_iter()
            .map(|l| match l {
                Load::Surface(mut e) => {
                    e.force = times(e.force);
                    Load::Surface(e)
                }
                Load::Viscous(mut v) => {
                    v.force = times(v.force);
                    Load::Viscous(v)
                }
                Load::Body(mut b) => {
                    b.force = times(b.force);
                    Load::Body(b)
                }
                Load::Couple(mut c) => {
                    c.moment = times(c.moment);
                    Load::Couple(c)
                }
            })
            .collect();
        let res = self
            .listings
            .loads_resultant
            .then(|| resultants(&loads, point.xyz_ref, self.polars.is_some()));
        // T1301: the total in coefficients, as the FT listing has them.
        let coefficients = res.as_ref().map(|r| {
            resultant_coefficients(
                r,
                q,
                references(&file.header),
                (point.cdref, vinfab(point.alpha, point.beta).v),
            )
        });
        if let (Some(r), Some(c)) = (&res, &coefficients) {
            eprint!("{}", resultant_text(case, r));
            eprint!("{}", coefficients_text(case, c));
        }
        let loads: Vec<Load> = if self.listings.loads_couples {
            loads
        } else {
            loads
                .into_iter()
                .filter(|l| !matches!(l, Load::Couple(_)))
                .collect()
        };
        let csv = write_csv(&loads);
        Ok(if self.listings.loads_json {
            // T1387: with --karman-tsien, the critical-Mach strips.
            let critical = if self.karman_tsien() {
                let machs = self.critical_machs(case, point, solution)?;
                Some(critical_bands(&machs, point.mach))
            } else {
                None
            };
            // T1417: with --wave-drag, its share of CD.
            let cdw = self.wave_drag_share(case, point)?;
            let res = res.as_deref().zip(coefficients);
            self.loads_json(case, q, &csv, clamps, res, (critical, cdw))
        } else {
            csv
        })
    }

    /// `volar loads --json` (T1210): the loads CSV `csv` of run case `case`
    /// as one JSON object: the file, run file, case and `q`, then one
    /// object per load in the CSV's order (`kind`, `surface_or_body`,
    /// `strip_or_segment`, `vortex` (null for the viscous and body loads),
    /// `point`, `force`), the numbers as the CSV has them (they read back
    /// to the same bits); `polars` names the side file with `--polars`.
    fn loads_json(
        &self,
        case: usize,
        q: f64,
        csv: &str,
        clamps: &volar_aero::polar::StripClamps,
        res: Option<(&[Resultant], [f64; 6])>,
        (critical, cdw): (Option<CriticalLists>, Option<f64>),
    ) -> String {
        let loads: Vec<Value> = csv
            .lines()
            .skip(1)
            .map(|line| {
                let f: Vec<&str> = line.split(',').collect();
                let int = |i: usize| -> Value {
                    if f[i].is_empty() {
                        Value::Null
                    } else {
                        json!(f[i].parse::<usize>().expect("the CSV's own index"))
                    }
                };
                let num = |i: usize| number(f[i].parse::<f64>().expect("the CSV's own number"));
                json!({
                    "kind": f[0],
                    "surface_or_body": int(1),
                    "strip_or_segment": int(2),
                    "vortex": int(3),
                    "point": [num(4), num(5), num(6)],
                    "force": [num(7), num(8), num(9)],
                })
            })
            .collect();
        let run = match self.run {
            RunFile::Read { .. } => json!(self.run_path.display().to_string()),
            _ => Value::Null,
        };
        let mut v = json!({
            "file": self.name,
            "run": run,
            "case": case,
            // T1219: every design variable with its value (`--design`).
            "designs": self
                .file
                .design_names()
                .into_iter()
                .zip(&self.deldes)
                .map(|(name, v)| (name.to_string(), number(*v)))
                .collect::<serde_json::Map<String, Value>>(),
            "q": number(q),
            "loads": loads,
        });
        if self.karman_tsien() {
            v["karman_tsien"] = Value::Bool(true);
        }
        // T1355: Lock's wave drag's kappa.
        if let Some(k) = self.listings.wave_drag {
            v["wave_drag"] = number(k);
        }
        // T1417: the wave drag's share of CD (T1412).
        if let Some(cdw) = cdw {
            v["cdw"] = number(cdw);
        }
        if let Some(p) = &self.listings.polars {
            v["polars"] = Value::String(p.display().to_string());
            v["swept"] = swept_json(p);
            // T1214: the strips whose polar lookups went past a table's
            // edges, as the listings' JSON names them (T1174).
            v["clamped"] = clamped_json(clamps);
        }
        if let Some((r, c)) = res {
            v["resultant"] = resultant_json(r);
            // T1503: the coefficients line's numbers.
            v["coefficients"] = Value::Object(
                COEFFICIENT_NAMES
                    .iter()
                    .zip(c)
                    .map(|(k, x)| ((*k).to_string(), number(x)))
                    .collect(),
            );
        }
        // T1387: the strips past Korn's critical Mach and near it, as
        // `volar solve --json` names them.
        if let Some((past, near)) = critical {
            v["critical_mach_strips"] = json!(past);
            v["near_critical_strips"] = json!(near);
        }
        format!("{v}\n")
    }

    /// `volar grid` (T950): every combination of `g`'s values set on run
    /// case `case`'s solved state `point` (`volar_aero::sweep::grid`),
    /// solved by `solve_grid` and written by `table_csv` (angles in the
    /// table in radians, as the library writes them). A state that fails
    /// to solve has its error in the table.
    fn grid_csv(&self, case: usize, point: &OperatingPoint, g: &Grid) -> Result<String, Stop> {
        use volar_aero::sweep::{
            SweepAxis, SweepVariable, grid, printed_moments, row, row_with_derivatives, solve_grid,
            table_csv,
        };
        let file = self.file;
        let control_names = file.control_names();
        let dtr = std::f64::consts::PI / 180.0;
        let axes: Vec<SweepAxis> = g
            .axes
            .iter()
            .map(|(name, values)| {
                let (variable, scale) = match name.as_str() {
                    "alpha" => (SweepVariable::Alpha, dtr),
                    "beta" => (SweepVariable::Beta, dtr),
                    "mach" => (SweepVariable::Mach, 1.0),
                    "xref" => (SweepVariable::Xref, 1.0),
                    "wx" => (SweepVariable::P, 1.0),
                    "wy" => (SweepVariable::Q, 1.0),
                    "wz" => (SweepVariable::R, 1.0),
                    c => (SweepVariable::Control(c.to_string()), 1.0),
                };
                SweepAxis {
                    variable,
                    values: values.iter().map(|v| v * scale).collect(),
                }
            })
            .collect();
        let (points, table_mach) = match &g.states {
            Some(table) => self.table_states(point, table)?,
            None => (
                grid(point, &axes, &control_names).map_err(|e| {
            let list = if control_names.is_empty() {
                "it has none".to_string()
            } else {
                format!("its controls: {}", control_names.join(", "))
            };
            Stop::Error(format!(
                "--vary: {e}; vary alpha, beta, wx, wy, wz, mach, xref or a control of {} ({list})",
                self.name
            ))
        })?,
                false,
            ),
        };
        let (results, setups, each) = match &self.polars {
            // T1104: each state with the section polars, as `solve --polars`.
            Some(polars) => {
                let reynolds = self.strip_reynolds(case, polars.scales)?;
                // T1371: the wave drag's share of CDvis, for the JSON rows.
                let cdw = g.json && polars.span.wave_drag.is_some();
                let (results, setups, clamps, each, shares) = self
                    .timed(GRID_STAGE, || {
                        polar_grid(
                            file,
                            self.mesh,
                            &points,
                            &self.deldes,
                            &polars.span,
                            &reynolds,
                            cdw,
                        )
                    })
                    .map_err(|e| {
                        Stop::Error(format!("can't solve run case {case} of {}: {e}", self.name))
                    })?;
                self.warn_clamps(case, &clamps);
                self.warn_grid_critical_mach(case, &points, &results)?;
                // T1370: each state's strips past Korn's critical Mach, and
                // (T1375) those in the band below theirs.
                let critical = points
                    .iter()
                    .zip(&results)
                    .map(|(p, r)| match r {
                        Ok(solution) => {
                            let machs = self.critical_machs(case, p, solution)?;
                            Ok(critical_bands(&machs, p.mach))
                        }
                        Err(_) => Ok((Vec::new(), Vec::new())),
                    })
                    .collect::<Result<Vec<_>, Stop>>()?;
                (results, setups, Some((each, critical, shares)))
            }
            None => {
                let (results, setups) = self.timed(GRID_STAGE, || {
                    solve_grid(file, self.mesh, &points, &self.deldes, g.fast)
                });
                (results, setups, None)
            }
        };
        if self.listings.timing {
            let plural = |n: usize| if n == 1 { "" } else { "s" };
            eprintln!(
                "volar grid: case {case}: {} state{}, {setups} factorized setup{}",
                points.len(),
                plural(points.len()),
                plural(setups)
            );
        }
        let failed = results.iter().filter(|r| r.is_err()).count();
        self.grid_failed.set((failed, results.len()));
        let refs = references(&file.header);
        // T1368: each row's Mach number when the grid varies it, or the
        // --states table carries it.
        let with_mach = g.axes.iter().any(|(name, _)| name == "mach") || table_mach;
        let rows: Vec<_> = points
            .iter()
            .zip(&results)
            .map(|(p, r)| {
                let mut row = if g.derivatives {
                    row_with_derivatives(p, r, refs, AxisOptions::default())
                } else {
                    row(p, r)
                };
                if with_mach {
                    row.mach = Some(p.mach);
                }
                // T2596: the moments as the FT listing prints them.
                if g.printed_moments {
                    row.printed_moments = r
                        .as_ref()
                        .ok()
                        .map(|s| printed_moments(p, s, refs, AxisOptions::default()));
                }
                row
            })
            .collect();
        let csv = table_csv(&rows)
            .map_err(|e| Stop::Error(format!("can't write the table of run case {case}: {e}")))?;
        // T1580: the CSV's columns and numbers, as `volar sweep --parquet`.
        if let Some(p) = &g.parquet {
            volar_aero::sweep::read_sweep_file_csv(&csv)
                .map_err(|e| e.to_string())
                .and_then(|table| volar_cli::sweep_parquet::to_parquet(&table))
                .and_then(|bytes| std::fs::write(p, bytes).map_err(|e| e.to_string()))
                .map_err(|e| Stop::Error(format!("can't write {}: {e}", p.display())))?;
        }
        if g.json {
            let re_range = self.re_range_json(case)?;
            return Ok(self.grid_json(case, &rows, g, each.as_ref(), re_range));
        }
        Ok(csv)
    }

    /// `volar grid --states TABLE` (T957): the states a sweep table lists
    /// (alpha, beta, the rotation rate and the deflections, and the Mach
    /// number where the table has a `mach` column, T1368), the rest
    /// (Mach number, reference point, CDo) as the case's state `point`;
    /// and whether the table has the column.
    fn table_states(
        &self,
        point: &OperatingPoint,
        table: &Path,
    ) -> Result<(Vec<OperatingPoint>, bool), Stop> {
        let name = table.display();
        let text =
            std::fs::read(table).map_err(|e| Stop::Error(format!("can't read {name}: {e}")))?;
        let rows = volar_aero::sweep::read_table_csv(&String::from_utf8_lossy(&text))
            .map_err(|e| Stop::Error(format!("{name}: {e}")))?;
        let with_mach = rows.first().is_some_and(|r| r.mach.is_some());
        let n = self.file.control_names().len();
        rows.iter()
            .enumerate()
            .map(|(k, r)| {
                if r.delcon.len() != n {
                    return Err(Stop::Error(format!(
                        "{name}: state {k} has {} control deflection{}, {} has {n} control{}",
                        r.delcon.len(),
                        if r.delcon.len() == 1 { "" } else { "s" },
                        self.name,
                        if n == 1 { "" } else { "s" }
                    )));
                }
                let mut p = point.clone();
                p.alpha = r.alpha;
                p.beta = r.beta;
                p.wrot = volar_geom::Vec3::new(r.wrot[0], r.wrot[1], r.wrot[2]);
                p.delcon.clone_from(&r.delcon);
                // T1368: the table's Mach number where it has the column.
                if let Some(m) = r.mach {
                    p.mach = m;
                }
                Ok(p)
            })
            .collect::<Result<Vec<_>, _>>()
            .map(|points| (points, with_mach))
    }

    /// `volar grid --json` (T952): the table's rows as one JSON object
    /// (docs/schema/grid.schema.json), the numbers as the CSV has them.
    fn grid_json(
        &self,
        case: usize,
        rows: &[volar_aero::sweep::SweepRow],
        g: &Grid,
        clamps: Option<&GridPolarExtras>,
        re_range: Value,
    ) -> String {
        use volar_aero::sweep::{DERIVATIVES, OUTPUTS, PRINTED_MOMENTS};
        let named = |names: &[&str], values: &[f64]| -> Value {
            names
                .iter()
                .zip(values)
                .map(|(n, v)| ((*n).to_string(), number(*v)))
                .collect::<serde_json::Map<_, _>>()
                .into()
        };
        let rows: Vec<Value> = rows
            .iter()
            .enumerate()
            .map(|(k, r)| {
                let mut row = json!({
                    "alpha": number(r.alpha),
                    "beta": number(r.beta),
                    "wrot": r.wrot.iter().map(|v| number(*v)).collect::<Vec<_>>(),
                    "delcon": r.delcon.iter().map(|v| number(*v)).collect::<Vec<_>>(),
                    "outputs": r.result.as_ref().map_or(Value::Null, |v| named(&OUTPUTS, v)),
                    "derivatives": r.derivatives.as_ref().map_or(Value::Null, |v| named(&DERIVATIVES, v)),
                    "error": r.result.as_ref().err().map_or(Value::Null, |e| json!(e)),
                });
                // T1368: the state's Mach number, with the CSV's column.
                if let Some(m) = r.mach {
                    row["mach"] = number(m);
                }
                // T2596: with `--printed-moments`, null for a failed state.
                if g.printed_moments {
                    row["printed_moments"] = r
                        .printed_moments
                        .as_ref()
                        .map_or(Value::Null, |v| named(&PRINTED_MOMENTS, v));
                }
                // T1172: with `--polars`, the state's clamped strips.
                if let Some((c, critical, shares)) = clamps {
                    row["clamped"] = clamped_json(&c[k]);
                    // T1370: the strips past Korn's critical Mach there
                    // (empty without --karman-tsien).
                    row["critical_mach_strips"] = json!(critical[k].0);
                    // T1375: the strips within CRITICAL_BAND below theirs.
                    row["near_critical_strips"] = json!(critical[k].1);
                    // T1371: with --wave-drag, Lock's wave drag's share of
                    // CDvis (the same lookups and projection as CD's).
                    if let Some(cdw) = shares[k] {
                        row["cdw"] = number(cdw);
                    }
                }
                row
            })
            .collect();
        let run = match self.run {
            RunFile::Read { .. } => json!(self.run_path.display().to_string()),
            _ => Value::Null,
        };
        let mut v = json!({
            "file": self.name,
            "run": run,
            "case": case,
            "controls": self.file.control_names(),
            "derivatives": g.derivatives,
            "rows": rows,
        });
        // T1113: the side file `--polars` read, as given.
        if let Some(p) = &self.listings.polars {
            v["polars"] = Value::String(p.display().to_string());
            v["swept"] = swept_json(p);
            // T1486: the strips' Reynolds number range, the same at every
            // row (the run case's velocity and density set it; no --vary
            // quantity moves it).
            v["re_range"] = re_range;
        }
        // T1350: the tables read with the Karman-Tsien rule.
        if self.karman_tsien() {
            v["karman_tsien"] = Value::Bool(true);
        }
        // T1355: Lock's wave drag's kappa.
        if let Some(k) = self.listings.wave_drag {
            v["wave_drag"] = number(k);
        }
        format!("{v}\n")
    }

    /// `volar loads --case all|LIST --output DIR` (T942): each run case's
    /// loads CSV as `DIR/NAME_case<k>.csv` (an existing file refused
    /// unless `--force`), each path listed on stdout; a case whose trim
    /// fails is named on stderr and skipped, exit code 1 at the end.
    fn loads_files(
        &self,
        case: CaseArg,
        run: &RunFile,
        fail: &dyn Fn(String) -> ExitCode,
    ) -> ExitCode {
        let dir = self.listings.output.as_deref().expect("checked by run");
        let q = self.listings.loads.expect("volar loads");
        let cases: Vec<usize> = match case {
            CaseArg::List(ks) => ks,
            _ => {
                let n = match run {
                    RunFile::Read { tables, .. } => tables.nrun,
                    _ => 1,
                };
                (1..=n).collect()
            }
        };
        if let Err(e) = std::fs::create_dir_all(dir) {
            return fail(format!("can't make {}: {e}", dir.display()));
        }
        let stem = self
            .path
            .file_stem()
            .map_or_else(|| "loads".into(), |s| s.to_string_lossy().into_owned());
        let mut skipped = 0;
        for &k in &cases {
            let s = match self.solved(k) {
                Ok(s) => s,
                Err(Stop::TrimFailed(why)) => {
                    eprintln!("volar loads: skipped {why}");
                    skipped += 1;
                    continue;
                }
                Err(Stop::Error(msg)) => return fail(msg),
            };
            let csv = match self.loads_csv(k, (&s.point, &s.solution), q, &s.clamps) {
                Ok(c) => c,
                Err(Stop::TrimFailed(msg) | Stop::Error(msg)) => return fail(msg),
            };
            let ext = if self.listings.loads_json {
                "json"
            } else {
                "csv"
            };
            let file = dir.join(format!("{stem}_case{k}.{ext}"));
            let written = if self.listings.force {
                std::fs::write(&file, csv.as_bytes())
            } else {
                std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&file)
                    .and_then(|mut f| f.write_all(csv.as_bytes()))
            };
            if let Err(e) = written {
                let why = if e.kind() == std::io::ErrorKind::AlreadyExists {
                    "it exists; add --force to replace it".to_string()
                } else {
                    e.to_string()
                };
                return fail(format!("can't write {}: {why}", file.display()));
            }
            println!("{}", file.display());
        }
        if skipped > 0 {
            let n = cases.len();
            return fail(format!(
                "{skipped} of {n} run case{} failed to trim and {} skipped",
                if n == 1 { "" } else { "s" },
                if skipped == 1 { "was" } else { "were" }
            ));
        }
        ExitCode::SUCCESS
    }

    /// `volar check --solve` (T941): every run case solved as `volar solve
    /// --case all` solves it; on stdout a line per failed trim or other
    /// error (`RUN: run case K: error: ...`) and per solver warning
    /// (`FILE: run case K: warning: ...`), then a summary line. Exit code 1
    /// when a case failed.
    fn check_cases(&self, run: &RunFile) -> ExitCode {
        let n = match run {
            RunFile::Read { tables, .. } => tables.nrun,
            _ => 1,
        };
        let run_name = self.run_name();
        let mut text = String::new();
        let (mut failed, mut warned) = (0, 0);
        for k in 1..=n {
            match self.solved(k) {
                Ok(s) => {
                    for w in &s.solution.warnings {
                        warned += 1;
                        text.push_str(&format!("{}: run case {k}: warning: {w}\n", self.name));
                    }
                    // T1487: a Reynolds number clamp gets the strips'
                    // range (T1480's note), not counted as a warning.
                    if let Some(p) = &self.polars
                        && s.clamps.iter().any(|(_, c)| c.reynolds)
                    {
                        let reynolds = match self.strip_reynolds(k, p.scales) {
                            Ok(r) => r,
                            Err(Stop::TrimFailed(msg) | Stop::Error(msg)) => {
                                failed += 1;
                                text.push_str(&format!(
                                    "{}: run case {k}: error: {msg}\n",
                                    self.name
                                ));
                                continue;
                            }
                        };
                        if let Some((lo, hi)) = self.strip_re_range(&reynolds) {
                            text.push_str(&format!(
                                "{}: run case {k}: note: re_range: Re {lo} to Re {hi} over the \
                                 strips with a polar\n",
                                self.name
                            ));
                        }
                    }
                }
                Err(Stop::TrimFailed(why)) => {
                    failed += 1;
                    let prefix = format!("run case {k} of {run_name}: ");
                    let msg = why.strip_prefix(&prefix).unwrap_or(&why);
                    text.push_str(&format!("{run_name}: run case {k}: error: {msg}\n"));
                }
                Err(Stop::Error(msg)) => {
                    failed += 1;
                    text.push_str(&format!("{}: run case {k}: error: {msg}\n", self.name));
                }
            }
        }
        let plural =
            |k: usize, one: &str, many: &str| format!("{k} {}", if k == 1 { one } else { many });
        // T1458: a side file with the `swept` line was solved swept.
        let swept = if self.polars.as_ref().is_some_and(|p| p.swept) {
            ", with simple sweep theory"
        } else {
            ""
        };
        text.push_str(&format!(
            "{}: solved {}{swept}, {} failed, {}\n",
            self.name,
            plural(n - failed, "run case", "run cases"),
            failed,
            plural(warned, "warning", "warnings")
        ));
        let _ = std::io::stdout().lock().write_all(text.as_bytes());
        if failed > 0 {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        }
    }

    /// `f()`, its time kept as stage `name` when `--timing` is on.
    fn timed<T>(&self, name: &'static str, f: impl FnOnce() -> T) -> T {
        let start = std::time::Instant::now();
        let out = f();
        if self.listings.timing {
            self.stages.borrow_mut().push((name, start.elapsed()));
        }
        out
    }

    /// [`Model::listing`], with `--timing`'s lines for the case on stderr
    /// once it is done (T355): each stage, the listings (the rest of the
    /// time) and the total, in milliseconds.
    fn timed_listing(&self, case: usize) -> Result<String, Stop> {
        if !self.listings.timing {
            return self.listing(case);
        }
        self.stages.borrow_mut().clear();
        let start = std::time::Instant::now();
        let out = self.listing(case);
        let total = start.elapsed();
        let stages = std::mem::take(&mut *self.stages.borrow_mut());
        let solved: std::time::Duration = stages.iter().map(|(_, d)| *d).sum();
        let command = self.command();
        let ms = |d: std::time::Duration| d.as_secs_f64() * 1e3;
        let mut text = String::new();
        for (name, d) in &stages {
            text.push_str(&format!(
                "{command}: case {case}: {name} {:.3} ms\n",
                ms(*d)
            ));
        }
        if out.is_ok() {
            text.push_str(&format!(
                "{command}: case {case}: {LISTING_STAGE} {:.3} ms\n",
                ms(total.saturating_sub(solved))
            ));
        }
        text.push_str(&format!(
            "{command}: case {case}: total {:.3} ms\n",
            ms(total)
        ));
        let _ = std::io::stderr().lock().write_all(text.as_bytes());
        out
    }

    /// The text `volar solve` prints for run case `case`: FT, then the
    /// listings asked for.
    fn listing(&self, case: usize) -> Result<String, Stop> {
        let (file, mesh) = (self.file, self.mesh);
        let Solved {
            point,
            solution,
            values,
            run_title,
            steps,
            clamps,
            ..
        } = self.solved(case)?;
        if let Some(q) = self.listings.loads {
            return self.loads_csv(case, (&point, &solution), q, &clamps);
        }
        if let Some(g) = &self.listings.grid {
            return self.grid_csv(case, &point, g);
        }
        let axes = AxisOptions::default();
        let control_names = file.control_names();
        let refs = references(&file.header);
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
        let designs: Vec<(&str, f64)> = file
            .design_names()
            .iter()
            .copied()
            .zip(self.deldes.iter().copied())
            .collect();
        let l = &self.listings;
        if l.hinge {
            // AVL's HM prints the table alone; `--mrf FILE` (T900) also
            // keeps its MRF file.
            if l.mrf_file.is_some() {
                let state_case = self.state_case(case);
                let state = SolvedState {
                    case: &state_case,
                    mesh,
                    point: &point,
                    solution: &solution,
                    run_case: case - 1,
                    axes,
                };
                self.push_mrf(&state, &[Listing::Hm])?;
            }
            let (density, velocity) = self.density_velocity(case);
            let rows = hinge_rows(&control_names, &solution, &point);
            return Ok(hinge_table(refs, &rows, density, velocity));
        }
        // T758: EXEC's iteration listing first, as AVL prints it before
        // the totals (FORMAT 1902 and 1905); none for a direct case.
        let mut out = String::new();
        if l.trace && !steps.is_empty() {
            out += &String::from_utf8_lossy(&trim_listing(&file.control_name_bytes(), &steps));
        }
        out += &total_forces_text(&head, &values, &controls, &designs);
        let (dir, xyz_ref) = (axes.dir(), point.xyz_ref);
        if let Some(folder) = &l.mrf {
            let t = &solution.totals;
            let fs = vinfab(point.alpha, point.beta);
            let rates = stability_rates(point.wrot, point.alpha, dir);
            let design_names = file.design_names();
            let planes = image_planes(&file.header);
            let tot = |id: &str| total_forces_mrf(id, &head, planes, &values, &controls, &designs);
            let (dc, dg) = variable_derivatives(t, point.alpha, dir);
            let st = tot("DERMATS")
                + &stability_derivatives_mrf(
                    &force_derivatives(t, &fs, &rates, refs),
                    &moment_derivatives(t, &fs, &rates, point.alpha, dir, refs),
                    &columns(&control_names, &dc, &solution.far_field.d),
                    &columns(&design_names, &dg, &solution.far_field.g),
                    &stability_summary(t, &fs, &rates, point.alpha, xyz_ref[0], refs),
                );
            let m = body_moment_derivatives(t, &fs, &rates, dir, xyz_ref[0], refs);
            let sm = tot("DERMATM")
                + &body_moment_derivatives_mrf(
                    &m.forces,
                    &m.moments,
                    &columns(&control_names, &m.controls, &solution.far_field.d),
                    &columns(&design_names, &m.designs, &solution.far_field.g),
                    &m.summary,
                );
            let sb = tot("DERMATB")
                + &body_axis_derivatives_mrf(
                    &body_axis_derivatives(t, dir, refs),
                    &control_names,
                    &design_names,
                );
            let fn_ = surface_forces_mrf(
                refs,
                xyz_ref,
                axes,
                &surface_force_rows(mesh, &solution, dir),
            );
            let fs_ = strip_forces_mrf(
                refs,
                xyz_ref,
                axes,
                &strip_force_blocks(mesh, &solution, xyz_ref, dir),
            );
            std::fs::create_dir_all(folder).map_err(|e| {
                Stop::Error(format!("can't make the folder {}: {e}", folder.display()))
            })?;
            for (kind, text) in [
                ("ft", tot("TOT")),
                ("st", st),
                ("sb", sb),
                ("sm", sm),
                ("fn", fn_),
                ("fs", fs_),
            ] {
                let path = folder.join(format!("{kind}-{case}.txt"));
                std::fs::write(&path, text)
                    .map_err(|e| Stop::Error(format!("can't write {}: {e}", path.display())))?;
            }
        }
        if !l.listing.is_empty() {
            let state_case = self.state_case(case);
            let state = SolvedState {
                case: &state_case,
                mesh,
                point: &point,
                solution: &solution,
                run_case: case - 1,
                axes,
            };
            self.push_mrf(&state, &l.listing)?;
            return Ok(l
                .listing
                .iter()
                .map(|w| state.text_with_designs(*w, &self.deldes))
                .collect());
        }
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
        if let (Some(kind), Some(_)) = (l.derivs, &l.mrf_file) {
            // `volar derivs --mrf FILE` (T901): the printed listing's MRF.
            let state_case = self.state_case(case);
            let state = SolvedState {
                case: &state_case,
                mesh,
                point: &point,
                solution: &solution,
                run_case: case - 1,
                axes,
            };
            let which = match kind {
                Derivs::Stability => Listing::St,
                Derivs::Body => Listing::Sb,
                Derivs::Mixed => Listing::Sm,
            };
            self.push_mrf(&state, &[which])?;
        }
        match l.derivs {
            Some(Derivs::Body) => {
                out += &body_axis_derivatives_text(
                    &body_axis_derivatives(&solution.totals, dir, refs),
                    &control_names,
                    &file.design_names(),
                );
            }
            Some(kind) => {
                let d = self.stability_parts(kind, &point, &solution);
                let design_names = file.design_names();
                let text = if kind == Derivs::Mixed {
                    body_moment_derivatives_text
                } else {
                    stability_derivatives_text
                };
                out += &text(
                    &d.forces,
                    &d.moments,
                    &columns(&control_names, &d.controls, &solution.far_field.d),
                    &columns(&design_names, &d.designs, &solution.far_field.g),
                    &d.summary,
                );
                if l.alpha_dot {
                    out += &self.alpha_dot_block(case, &point, dir)?;
                }
            }
            None => {}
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

#[cfg(test)]
mod tests {
    use super::{CRITICAL_BAND, clamp_note, critical_bands};

    /// T1045: a strip is past when the Mach number is above its critical
    /// Mach, in the band when it is above `mcr - 0.05` and at most `mcr`,
    /// and in neither below; the edges exactly.
    #[test]
    fn critical_bands_split_at_their_edges() {
        let m = 0.6;
        let critical = [
            0.5,
            m,
            m + CRITICAL_BAND * 0.5,
            m + CRITICAL_BAND,
            0.9,
            f64::from_bits(m.to_bits() - 1),
        ];
        let (past, near) = critical_bands(&critical, m);
        assert_eq!(past, [1, 6]);
        // mcr - 0.05 < m holds for 0.6 and 0.625; for 0.65, 0.65 - 0.05
        // rounds to the value it is compared with.
        let edge = (m + CRITICAL_BAND) - CRITICAL_BAND;
        let mut want = vec![2, 3];
        if m > edge {
            want.push(4);
        }
        assert_eq!(near, want);
        assert_eq!(critical_bands(&[], m), (vec![], vec![]));
    }
    use volar_aero::polar::Clamped;

    #[test]
    fn clamp_notes_name_runs_of_strips_by_kind() {
        let c = |cl, reynolds, mach| Clamped { cl, reynolds, mach };
        let clamps = vec![
            (0, c(true, false, false)),
            (1, c(true, true, false)),
            (2, c(true, false, false)),
            (4, c(false, true, false)),
            (6, c(false, true, true)),
            (7, c(false, true, false)),
        ];
        assert_eq!(
            clamp_note(&clamps),
            "section polars read past their tables' edges (lift coefficient on strips 1-3; \
             Reynolds number on strips 2, 5, 7-8; Mach number on strip 7)"
        );
        assert_eq!(
            clamp_note(&vec![(9, c(false, false, true))]),
            "section polars read past their tables' edges (Mach number on strip 10)"
        );
    }
}
