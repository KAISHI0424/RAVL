//! `volar response FILE.avl` (task T881): the time history of a run case's
//! linear dynamics (SYSMAT's system about the case trimmed as AVL's
//! session does, as `volar modes` builds it) after a control step or
//! doublet, or a step gust, from rest, as CSV (`volar_dyn::response`).

use std::path::Path;
use std::process::ExitCode;

use volar_cli::dynamics::{LagModel, Outcome, session_systems_model};
use volar_dyn::response::{
    doublet_response, gust_response, response_csv, response_csv_degrees, step_response,
};
use volar_io::case::RunFile;

use crate::modes::{load, wanted_cases};

/// What disturbs the aircraft.
#[derive(Debug, Clone)]
pub enum Input {
    /// A control deflected by `step` at `t = 0` and held, or as a doublet
    /// (`step` for `half` seconds, then `-step` for `half`, then zero).
    Control {
        /// The control's name in the `.avl` file.
        name: String,
        /// The deflection, in the control's units (degrees for AVL's
        /// controls).
        step: f64,
        /// A doublet's half period, seconds.
        doublet: Option<f64>,
    },
    /// A step gust along a body axis (0 = u, 1 = v, 2 = w) of `step`
    /// velocity units.
    Gust {
        /// The axis.
        axis: usize,
        /// The air's velocity.
        step: f64,
    },
}

/// The time points: `0, dt, 2 dt, ...` up to `end` (rounded to a whole
/// number of steps).
#[must_use]
pub fn times(end: f64, dt: f64) -> Vec<f64> {
    // Both are checked positive and finite by the argument parser.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (end / dt).round() as usize;
    #[allow(clippy::cast_precision_loss)]
    (0..=n).map(|k| k as f64 * dt).collect()
}

/// Runs `volar response`: the CSV on stdout, warnings and errors on
/// stderr. Exit code 1 when the files can't be read, the run case doesn't
/// exist or gets no system (its trim fails, it is ill-posed, or its mass,
/// speed or inertia is zero), or the control doesn't exist.
///
/// With `approximate` (task T947) the system is APPMAT's (Etkin's
/// approximate expressions, the MODE menu's `C`) instead of SYSMAT's;
/// with `rate_terms` (task T1109) it has the alpha-dot and beta-dot terms
/// (`dynamics::session_systems_model`; with `LagModel::Along`, task
/// T1317, the rate terms' lags along the freestream, with
/// `LagModel::Named`, task T1333, from the named surface pairs).
pub fn run(
    path: &Path,
    case: usize,
    input: &Input,
    (end, dt): (f64, f64),
    (degrees, approximate, rate_terms, lag): (bool, bool, bool, &LagModel),
    (polars, karman_tsien, wave_drag, kappa): (Option<&Path>, bool, Option<f64>, Option<f64>),
    (quiet, json, output): (bool, bool, Option<(&Path, bool)>),
) -> ExitCode {
    let name = path.display().to_string();
    let fail = |msg: String| {
        eprintln!("volar response: {msg}");
        ExitCode::FAILURE
    };
    // T1523: an existing --output file is refused before any work.
    if let Some(msg) = crate::solve::refuse_existing(output) {
        return fail(msg);
    }
    let loaded = match load(path, quiet, "response") {
        Ok(l) => l,
        Err(code) => return code,
    };
    let n = match &loaded.run {
        RunFile::Read { tables, .. } => tables.nrun,
        _ => 0,
    };
    if let Err(msg) = wanted_cases(volar_cli::cli::CaseArg::One(case), n, &loaded.run_name) {
        return fail(msg);
    }
    let controls = loaded.file.control_names();
    let control = match input {
        Input::Control { name: wanted, .. } => match controls.iter().position(|c| c == wanted) {
            Some(i) => Some(i),
            None => {
                let list = if controls.is_empty() {
                    "it has none".to_string()
                } else {
                    format!("its controls: {}", controls.join(", "))
                };
                return fail(format!("{name} has no control named {wanted:?} ({list})"));
            }
        },
        Input::Gust { .. } => None,
    };
    if let LagModel::Named(names) = lag
        && let Err(e) = volar_cli::dynamics::named_pairs(&loaded.mesh, names)
    {
        return fail(format!("--lag-pairs: {e} in {}", path.display()));
    }
    // T1117: with --polars the case is trimmed with the section polars
    // from a fresh session, as `volar modes --polars` does.
    let outcomes = match polars {
        Some(side) => match crate::solve::read_polars_kt(side, &loaded.file, path, karman_tsien)
            .and_then(|p| {
                crate::solve::with_wave_drag(p, &loaded.file, &loaded.mesh, path, wave_drag)
            }) {
            Ok(p) => {
                // T1511: the polars that roll and yaw a symmetric airplane.
                if !quiet {
                    crate::solve::warn_symmetry_plane(
                        "volar response",
                        side,
                        &p.span,
                        &loaded.file,
                    );
                }
                let o = volar_cli::dynamics::polar_systems(&loaded, &[case], (&p.span, p.scales));
                // T1384: the trimmed cases' critical Mach lines.
                if let Ok(o) = &o
                    && let Err(msg) = crate::solve::warn_dynamics_critical(
                        "volar response",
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
        None => session_systems_model(&loaded, &[case], approximate, rate_terms, lag),
    };
    let outcomes = match outcomes {
        Ok(o) => o,
        Err(msg) => return fail(msg),
    };
    let (system, (clamped, re_range, re_range_at), (critical, cdw)) =
        match outcomes.into_iter().next() {
            Some((_, Outcome::System(cs))) => {
                // T1391: with --karman-tsien, the strips past Korn's critical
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
                    cs.system,
                    (cs.clamped, cs.re_range, cs.re_range_at),
                    (critical, cs.cdw),
                )
            }
            Some((_, Outcome::Skipped(lines))) => {
                for l in &lines {
                    eprintln!("volar response: {l}");
                }
                return ExitCode::FAILURE;
            }
            None => return fail(format!("run case {case} got no system")),
        };
    let t = times(end, dt);
    let states = match (input, control) {
        (Input::Control { step, doublet, .. }, Some(i)) => {
            let mut u = vec![0.0; system.b[0].len()];
            u[i] = *step;
            match doublet {
                Some(half) => doublet_response(&system.a, &system.b, &u, *half, &t),
                None => step_response(&system.a, &system.b, &u, &t),
            }
        }
        (Input::Gust { axis, step }, _) => {
            let mut g = [0.0; 3];
            g[*axis] = *step;
            gust_response(&system.a, g, &t)
        }
        (Input::Control { .. }, None) => unreachable!("the control was found above"),
    };
    let csv = if degrees {
        response_csv_degrees(&t, &states)
    } else {
        response_csv(&t, &states)
    };
    let out = if json {
        let mut v = response_json(&csv);
        v["file"] = serde_json::Value::String(name);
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
        csv
    };
    // T1522: or into the --output file.
    match crate::solve::emit(&out, output) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) if msg.is_empty() => ExitCode::FAILURE,
        Err(msg) => fail(msg),
    }
}

/// `volar response --json` (T1296): the CSV `csv` (as `response_csv` or
/// `response_csv_degrees` wrote it) as `columns`, the header's names in
/// order, and `series`, each column's values by name, read back from the
/// CSV's own text (so they are the CSV's numbers bit for bit).
#[must_use]
pub fn response_json(csv: &str) -> serde_json::Value {
    let mut lines = csv.lines();
    let names: Vec<&str> = lines.next().unwrap_or("").split(',').collect();
    let mut series: Vec<Vec<serde_json::Value>> = vec![Vec::new(); names.len()];
    for line in lines {
        for (col, cell) in series.iter_mut().zip(line.split(',')) {
            let x: f64 = cell.parse().expect("the CSV's own number");
            col.push(crate::solve::number(x));
        }
    }
    serde_json::json!({
        "columns": names,
        "series": names
            .iter()
            .zip(series)
            .map(|(n, c)| ((*n).to_string(), serde_json::Value::Array(c)))
            .collect::<serde_json::Map<String, serde_json::Value>>(),
    })
}
