//! `volar locus FILE.avl` (task T882): the root locus of a run case (a
//! VOLAR addition): the eigenvalues of SYSMAT's system about the case
//! trimmed as AVL's session does (as `volar modes` builds it) over a sweep
//! of the flight speed (at the case's density or in level flight) or of
//! the mass, as `volar_dyn::locus::locus_table` writes them.

use std::path::Path;
use std::process::ExitCode;

use volar_cli::cli::{CaseArg, Sweep};
use volar_cli::dynamics::{LagModel, Outcome, session_systems_model};
use volar_dyn::lagterms::with_rate_terms;
use volar_dyn::locus::{
    inputs_locus_with, level_speed_inputs, locus_table, mass_inputs, sweep_inputs,
};
use volar_dyn::sysmat::ip;
use volar_dyn::sysmat::{appmat, sysmat};
use volar_io::case::RunFile;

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

/// Runs `volar locus`: the table on stdout, warnings and errors on stderr.
/// Exit code 1 when the files can't be read, the run case doesn't exist
/// or gets no system, or a row of the sweep gets no eigenvalues.
///
/// With `approximate` (task T949) each row's system is APPMAT's (Etkin's
/// approximate expressions, the MODE menu's `C`; the residuals SYSMAT
/// gives at the case kept) instead of SYSMAT's. With `rate_terms` (task
/// T1109) each row's system also has the alpha-dot and beta-dot terms of
/// the case's trimmed state (`volar_dyn::lagterms::with_rate_terms` with
/// that row's inputs).
pub fn run(
    path: &Path,
    case: usize,
    swept: Swept,
    (approximate, rate_terms, lag): (bool, bool, &LagModel),
    (polars, karman_tsien, wave_drag, kappa): (Option<&Path>, bool, Option<f64>, Option<f64>),
    (quiet, json, output): (bool, bool, Option<(&Path, bool)>),
) -> ExitCode {
    let fail = |msg: String| {
        eprintln!("volar locus: {msg}");
        ExitCode::FAILURE
    };
    // T1523: an existing --output file is refused before any work.
    if let Some(msg) = crate::solve::refuse_existing(output) {
        return fail(msg);
    }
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
        && let Err(e) = volar_cli::dynamics::named_pairs(&loaded.mesh, names)
    {
        return fail(format!("--lag-pairs: {e} in {}", path.display()));
    }
    // T1117: with --polars the case is trimmed with the section polars
    // from a fresh session, as `volar modes --polars` does; the rows are
    // SYSMAT's at that state with each row's speed or mass.
    let outcomes = match polars {
        Some(side) => match crate::solve::read_polars_kt(side, &loaded.file, path, karman_tsien)
            .and_then(|p| {
                crate::solve::with_wave_drag(p, &loaded.file, &loaded.mesh, path, wave_drag)
            }) {
            Ok(p) => {
                // T1511: the polars that roll and yaw a symmetric airplane.
                if !quiet {
                    crate::solve::warn_symmetry_plane("volar locus", side, &p.span, &loaded.file);
                }
                let o = volar_cli::dynamics::polar_systems(&loaded, &[case], (&p.span, p.scales));
                // T1384: the trimmed cases' critical Mach lines.
                if let Ok(o) = &o
                    && let Err(msg) = crate::solve::warn_dynamics_critical(
                        "volar locus",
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
    let (inputs, r, terms, (clamped, re_range, re_range_at), (critical, cdw)) =
        match outcomes.into_iter().next() {
            Some((_, Outcome::System(cs))) => {
                // T1393: with --karman-tsien, the strips past Korn's critical
                // Mach and near it at the trimmed state, for `--json`.
                let critical = if json && karman_tsien {
                    let kappa = wave_drag
                        .unwrap_or(kappa.unwrap_or(volar_aero::compress::KAPPA_CONVENTIONAL));
                    match crate::solve::case_critical_lists(
                        (&loaded.file, &loaded.mesh, path),
                        &cs,
                        kappa,
                    ) {
                        Ok(c) => c,
                        Err(msg) => return fail(msg),
                    }
                } else {
                    None
                };
                (
                    cs.inputs,
                    cs.system.r,
                    cs.rate_terms,
                    (cs.clamped, cs.re_range, cs.re_range_at),
                    (critical, cs.cdw),
                )
            }
            Some((_, Outcome::Skipped(lines))) => {
                for l in &lines {
                    eprintln!("volar locus: {l}");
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
        let build = |p: &volar_dyn::sysmat::SysInputs| {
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
        Err(volar_dyn::locus::LocusError::Refused(value, _)) if let Some(e) = singular.get() => {
            return fail(format!(
                "run case {case} of {}: {label} {value}: no rate terms: {e}",
                loaded.run_name
            ));
        }
        Err(e) => return fail(format!("run case {case} of {}: {e}", loaded.run_name)),
    };
    let text = if json {
        let mut v = locus_json(label, &rows);
        v["file"] = serde_json::Value::String(path.display().to_string());
        v["run"] = serde_json::Value::String(loaded.run_name.clone());
        v["case"] = serde_json::json!(case);
        if let Some(p) = polars {
            v["polars"] = serde_json::Value::String(p.display().to_string());
            v["swept"] = crate::solve::swept_json(p);
            if let Some(c) = &clamped {
                v["clamped"] = crate::solve::clamped_json(c);
                // T1485: the trimmed case's Reynolds number range.
                v["re_range"] = crate::solve::re_range_value(re_range);
                v["re_range_at"] = volar_cli::strip_polars::StripTables::ends_json(re_range_at);
            }
        }
        if karman_tsien {
            v["karman_tsien"] = serde_json::Value::Bool(true);
        }
        if let Some((past, near)) = critical {
            v["critical_mach_strips"] = serde_json::json!(past);
            v["near_critical_strips"] = serde_json::json!(near);
        }
        // T1419: with --wave-drag, its share of CD at the trimmed case.
        if let Some(cdw) = cdw {
            v["cdw"] = crate::solve::number(cdw);
        }
        if let Some(k) = wave_drag {
            v["wave_drag"] = crate::solve::number(k);
        }
        format!("{v}\n")
    } else {
        // T1481: with swept polars, the sweep named in a comment line
        // before the table's own (T1461's line).
        let header = match polars {
            Some(p) if crate::solve::swept_json(p) == serde_json::Value::Bool(true) => {
                format!("# {}", crate::solve::swept_header(p))
            }
            _ => String::new(),
        };
        header + &locus_table(label, &rows)
    };
    // T1522: or into the --output file.
    match crate::solve::emit(&text, output) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) if msg.is_empty() => ExitCode::FAILURE,
        Err(msg) => fail(msg),
    }
}

/// `volar locus --json` (T1392): the rows `locus_table` prints, at full
/// precision: `parameter` (velocity or mass), `columns` (the parameter,
/// then `re1`, `im1`, ... as the table's header names them) and
/// `series`, each column's values by name (null where the table prints
/// `-`, a mode with no eigenvalue in that row: a complex pair split or
/// the value was dropped).
#[must_use]
pub fn locus_json(parameter: &str, rows: &[volar_dyn::locus::LocusRow]) -> serde_json::Value {
    use serde_json::Value;
    let width = rows.first().map_or(0, |r| r.eigenvalues.len());
    let mut columns = vec![parameter.to_string()];
    for c in 1..=width {
        columns.push(format!("re{c}"));
        columns.push(format!("im{c}"));
    }
    let mut series: Vec<Vec<Value>> = vec![Vec::new(); columns.len()];
    for r in rows {
        series[0].push(crate::solve::number(r.value));
        for (c, e) in r.eigenvalues.iter().enumerate() {
            let (re, im) = match e {
                Some(e) => (crate::solve::number(e.re), crate::solve::number(e.im)),
                None => (Value::Null, Value::Null),
            };
            series[1 + 2 * c].push(re);
            series[2 + 2 * c].push(im);
        }
    }
    serde_json::json!({
        "parameter": parameter,
        "columns": columns,
        "series": columns
            .iter()
            .cloned()
            .zip(series.into_iter().map(Value::Array))
            .collect::<serde_json::Map<String, Value>>(),
    })
}
