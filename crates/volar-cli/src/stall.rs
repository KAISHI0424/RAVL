//! `volar stall FILE.avl --alpha 0:20:21` (T2712, a VOLAR addition): the lift
//! curve past stall, every strip decambered onto its section polar
//! (`volar_cli::stall_table`).

use std::path::Path;
use std::process::ExitCode;

use serde_json::Value;
use volar_aero::Prepared;
use volar_aero::compress::KAPPA_CONVENTIONAL;
use volar_io::case::{Case, RunFile, companion_path};
use volar_io::run::tables::Parameter;

use volar_cli::cli::CaseArg;
use volar_cli::critical::{add_lists_json, critical_notes, thickness_ratios};
use volar_cli::modes_json::number;
use volar_cli::names::no_control;
use volar_cli::stall_table::stall_table;

use crate::modes::{load_with_run, wanted_cases};
use crate::polars::design_values;
use crate::solve::{emit, refuse_existing, warn_symmetry_plane};

/// What `volar stall` sweeps.
pub struct State<'a> {
    /// `--case`, from 1.
    pub case: usize,
    /// `--alpha`, degrees, in the order given.
    pub alphas: &'a [f64],
    /// `--mach`.
    pub mach: Option<f64>,
    /// `--beta`, degrees.
    pub beta: Option<f64>,
    /// `--control NAME=DEG`.
    pub controls: &'a [(String, f64)],
    /// `--design NAME=VAL` (T2724): design variables (DELDES) set on every
    /// state and in the trim.
    pub designs: &'a [(String, f64)],
    /// `--trim-with-polars` (T3006): the trim's drag is the polars'.
    pub trim_with_polars: bool,
    /// `--karman-tsien` (T2734): the polars were measured at Mach 0.
    pub karman_tsien: bool,
    /// `--kappa`: the technology factor of the critical Mach check then.
    pub kappa: Option<f64>,
    /// `--damping` (T3010): the roll damping and the controls' rolling
    /// moments at every angle.
    pub damping: bool,
}

/// Runs `volar stall`: the table (or JSON) on stdout or into `output`, the
/// largest lift and the start of stall on stderr; `quiet` leaves out the
/// files' warnings. Exit code 1 when the files can't be read, the polars don't fit, or a state
/// does not solve (its row then has the message).
pub fn run(
    path: &Path,
    (run, given): (Option<&Path>, Option<&Path>),
    state: &State<'_>,
    (output, force): (Option<&Path>, bool),
    (json, quiet): (bool, bool),
) -> ExitCode {
    match table(path, (run, given), state, (output, force), (json, quiet)) {
        Ok(code) => code,
        Err(Some(msg)) => {
            eprintln!("volar stall: {msg}");
            ExitCode::FAILURE
        }
        Err(None) => ExitCode::FAILURE,
    }
}

/// [`run`] with the message of a refusal (`None` when it is printed).
fn table(
    path: &Path,
    (run, given): (Option<&Path>, Option<&Path>),
    state: &State<'_>,
    (output, force): (Option<&Path>, bool),
    (json, quiet): (bool, bool),
) -> Result<ExitCode, Option<String>> {
    let output = output.map(|o| (o, force));
    if let Some(message) = refuse_existing(output) {
        return Err(Some(message));
    }
    let side = given.map_or_else(|| companion_path(path, "polars"), Path::to_path_buf);
    if given.is_none() && !side.is_file() {
        return Err(Some(format!(
            "{} has no side file {} beside it",
            path.display(),
            side.display()
        )));
    }
    let mut loaded = load_with_run(path, run, quiet, "stall").map_err(|_| None)?;
    let n = match &loaded.run {
        RunFile::Read { tables, .. } => tables.nrun,
        _ => 0,
    };
    let k = wanted_cases(CaseArg::One(state.case), n, &loaded.run_name)?[0];
    let names = loaded.file.control_names();
    let mut deflections = Vec::new();
    for (wanted, deg) in state.controls {
        let Some(i) = names.iter().position(|c| c == wanted) else {
            let why = no_control(&path.display().to_string(), wanted, &names);
            return Err(Some(format!("--control {wanted}={deg}: {why}")));
        };
        deflections.push((i, *deg));
    }
    let deldes = design_values(&loaded.file, path, state.designs)?;
    // `--mach` as the run case's line would set it, for the trim too.
    if let (Some(m), RunFile::Read { tables, .. }) = (state.mach, &mut loaded.run) {
        for case in 0..tables.nrun {
            tables.parval[case][Parameter::Mach as usize] = m;
        }
    }
    let mass_path = volar_cli::mass_file::path_for(path);
    let case = Case {
        avl_path: path.to_path_buf(),
        avl: loaded.file,
        mass: volar_io::mass::read_mass_file(&mass_path).ok(),
        mass_path,
        run_path: run.map_or_else(|| companion_path(path, "run"), Path::to_path_buf),
        run: loaded.run,
    };
    let (file, mesh) = (&case.avl, &loaded.mesh);
    let mut polars = volar_cli::strip_polars::read_polars_with_flaps(&side, file, path)?;
    polars.span.karman_tsien = state.karman_tsien;
    let session =
        volar_cli::strip_polars::session(&case, mesh, k, &loaded.run_name, Some(&polars))?;
    if !quiet {
        warn_symmetry_plane("volar stall", &side, &session.polars, file);
    }
    // T3007: with the side file's `swept` line (a swept session keeps its
    // cosines out of `session.polars`).
    let polars = polars.with_mesh(mesh);
    let mut point = volar_cli::strip_polars::stall_state(
        &case,
        mesh,
        k,
        &loaded.run_name,
        &deldes,
        state.trim_with_polars.then_some((&polars, &session)),
    )?;
    if let Some(b) = state.beta {
        point.beta = b.to_radians();
    }
    for (i, deg) in deflections {
        point.delcon[i] = deg;
    }
    let in_case = |e: String| format!("run case {k} of {}: {e}", path.display());
    let prep = Prepared::new(file, mesh, point.mach, point.xyz_ref, point.xyz_ref)
        .map_err(|e| in_case(e.to_string()))?
        .twisted(&deldes);
    let reynolds = &session.conditions.reynolds;
    let radians: Vec<f64> = state.alphas.iter().map(|a| a.to_radians()).collect();
    let table = stall_table(
        &prep,
        (file, mesh),
        (&polars.span, &polars.flaps),
        reynolds,
        &point,
        &radians,
        state.damping,
    )
    .map_err(in_case)?;
    // T2734: the critical Mach numbers at the largest lift.
    let critical = if state.karman_tsien {
        let t = thickness_ratios(file, path).map_err(in_case)?;
        table.criticals_at_clmax(mesh, &t, state.kappa.unwrap_or(KAPPA_CONVENTIONAL))
    } else {
        Vec::new()
    };
    let text = if json {
        let mut v = table.json(mesh, state.alphas);
        v["file"] = Value::String(path.display().to_string());
        v["run"] = Value::String(loaded.run_name.clone());
        v["case"] = k.into();
        v["polars"] = Value::String(side.display().to_string());
        v["swept"] = polars.swept.into();
        v["Mach"] = number(point.mach);
        v["beta"] = number(point.beta.to_degrees());
        let designs = file.design_names().into_iter().zip(&deldes);
        v["designs"] = designs
            .map(|(name, x)| (name.to_string(), number(*x)))
            .collect::<serde_json::Map<_, _>>()
            .into();
        if state.trim_with_polars {
            v["trim_with_polars"] = Value::Bool(true);
        }
        if state.karman_tsien {
            v["karman_tsien"] = Value::Bool(true);
            add_lists_json(&mut v, &critical, point.mach);
        }
        format!("{v}\n")
    } else {
        table.csv(state.alphas)
    };
    emit(&text, output)?;
    if let Some(note) = table.clamp_note() {
        eprintln!("volar stall: warning: {note}");
    }
    if let Some(note) = table.roll_note() {
        eprintln!("volar stall: warning: {note}");
    }
    let machs: Vec<f64> = critical.iter().map(|r| r.mach).collect();
    for note in critical_notes(&machs, point.mach) {
        eprintln!("volar stall: warning: at the largest CL, {note}");
    }
    for line in table.summary(mesh) {
        eprintln!("volar stall: {line}");
    }
    Ok(match table.failed() {
        0 => ExitCode::SUCCESS,
        failed => {
            let total = state.alphas.len();
            eprintln!("volar stall: {failed} of {total} states did not solve");
            ExitCode::FAILURE
        }
    })
}
