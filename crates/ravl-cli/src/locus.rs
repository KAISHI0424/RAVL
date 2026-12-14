//! `ravl locus FILE.avl` (task T882): the root locus of a run case (a
//! RAVL addition): the eigenvalues of SYSMAT's system about the case
//! trimmed as AVL's session does (as `ravl modes` builds it) over a sweep
//! of the flight speed (at the case's density or in level flight) or of
//! the mass, as `ravl_dyn::locus::locus_table` writes them.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use ravl_cli::cli::{CaseArg, Sweep};
use ravl_cli::dynamics::{LagModel, Outcome, session_systems_model};
use ravl_dyn::lagterms::with_rate_terms;
use ravl_dyn::locus::{
    inputs_locus_with, level_speed_inputs, locus_table, mass_inputs, sweep_inputs,
};
use ravl_dyn::sysmat::ip;
use ravl_dyn::sysmat::{appmat, sysmat};
use ravl_io::case::RunFile;

use crate::modes::{load, wanted_cases};

/// What the locus sweeps.
#[derive(Debug, Clone, Copy)]
pub enum Swept {
    /// The flight speed at the case's density.
    Speed(Sweep),
    /// The flight speed in level flight.
    LevelSpeed(Sweep),
    /// The mass, with the inertias scaled.
    Mass(Sweep),
}

/// Runs `ravl locus`: the table on stdout, warnings and errors on stderr.
/// Exit code 1 when the files can't be read, the run case doesn't exist
/// or gets no system, or a row of the sweep gets no eigenvalues.
///
/// With `approximate` (task T949) each row's system is APPMAT's (Etkin's
/// approximate expressions, the MODE menu's `C`; the residuals SYSMAT
/// gives at the case kept) instead of SYSMAT's. With `rate_terms` (task
/// T1109) each row's system also has the alpha-dot and beta-dot terms of
/// the case's trimmed state (`ravl_dyn::lagterms::with_rate_terms` with
/// that row's inputs).
pub fn run(
    path: &Path,
    case: usize,
    swept: Swept,
    (approximate, rate_terms, lag): (bool, bool, &LagModel),
    (polars, karman_tsien, wave_drag, kappa): (Option<&Path>, bool, Option<f64>, Option<f64>),
    quiet: bool,
) -> ExitCode {
    let fail = |msg: String| {
        eprintln!("ravl locus: {msg}");
        ExitCode::FAILURE
    };
    let loaded = match load(path, quiet, "locus") {
        Ok(l) => l,
        Err(code) => return code,
    };
    let n = match &loaded.run {
        RunFile::Read { tables, .. } => tables.nrun,
        _ => 0,
    };
    if let Err(msg) = wanted_cases(CaseArg::One(case), n, &loaded.run_name) {
        return fail(msg);
    }
    if let LagModel::Named(names) = lag
        && let Err(e) = ravl_cli::dynamics::named_pairs(&loaded.mesh, names)
    {
        return fail(format!("--lag-pairs: {e} in {}", path.display()));
    }
    // T1117: with --polars the case is trimmed with the section polars
    // from a fresh session, as `ravl modes --polars` does; the rows are
    // SYSMAT's at that state with each row's speed or mass.
    let outcomes = match polars {
        Some(side) => match crate::solve::read_polars_kt(side, &loaded.file, path, karman_tsien)
            .and_then(|p| {
                crate::solve::with_wave_drag(p, &loaded.file, &loaded.mesh, path, wave_drag)
            }) {
            Ok(p) => {
                let o = ravl_cli::dynamics::polar_systems(&loaded, &[case], (&p.span, p.scales));
                // T1384: the trimmed cases' critical Mach lines.
                if let Ok(o) = &o
                    && let Err(msg) = crate::solve::warn_dynamics_critical(
                        "ravl locus",
                        (&loaded.file, &loaded.mesh, path),
                        o,
                        &p,
                        kappa,
                    )
                {
                    return fail(msg);
                }
                o
            }
            Err(msg) => return fail(msg),
        },
        None => session_systems_model(&loaded, &[case], false, rate_terms, lag),
    };
    let outcomes = match outcomes {
        Ok(o) => o,
        Err(msg) => return fail(msg),
    };
    let (inputs, r, terms) = match outcomes.into_iter().next() {
        Some((_, Outcome::System(cs))) => (cs.inputs, cs.system.r, cs.rate_terms),
        Some((_, Outcome::Skipped(lines))) => {
            for l in &lines {
                eprintln!("ravl locus: {l}");
            }
            return ExitCode::FAILURE;
        }
        None => return fail(format!("run case {case} got no system")),
    };
    let (label, rows) = match swept {
        Swept::Speed(s) => ("velocity", Ok(sweep_inputs(&inputs, ip::VEE, &s.values()))),
        Swept::LevelSpeed(s) => ("velocity", level_speed_inputs(&inputs, &s.values())),
        Swept::Mass(s) => ("mass", Ok(mass_inputs(&inputs, &s.values()))),
    };
    let singular = std::cell::Cell::new(None);
    let rows = rows.and_then(|rows| {
        let build = |p: &ravl_dyn::sysmat::SysInputs| {
            let system = if approximate { appmat(p, r) } else { sysmat(p) }?;
            match &terms {
                // T1109: the trimmed state's rate terms with this row's
                // speed, density and mass.
                Some(t) => with_rate_terms(&system, p, t).map_err(|e| {
                    singular.set(Some(e));
                    Vec::new()
                }),
                None => Ok(system),
            }
        };
        inputs_locus_with(&rows, build)
    });
    let rows = match rows {
        Ok(r) => r,
        Err(ravl_dyn::locus::LocusError::Refused(value, _)) if let Some(e) = singular.get() => {
            return fail(format!(
                "run case {case} of {}: {label} {value}: no rate terms: {e}",
                loaded.run_name
            ));
        }
        Err(e) => return fail(format!("run case {case} of {}: {e}", loaded.run_name)),
    };
    let text = locus_table(label, &rows);
    if std::io::stdout().lock().write_all(text.as_bytes()).is_err() {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
