//! `ravl modes FILE.avl [--case N|all]` (task T847): the eigenvalues of
//! each run case's dynamics, as AVL's eigenvalue file (`eig.txt`, the MODE
//! menu's `W` command) holds them.
//!
//! The run cases are trimmed as AVL's session does before it writes that
//! file: OPER's `X` for every case in order, then MODE's `N` (EXEC with 10
//! iterations per case), each case starting from the state the previous
//! one left. SYSMAT takes the trimmed solution, the run case's parameters,
//! the mass file's `Lunit` and the apparent mass; its eigenvalues are
//! printed per run case, sorted by real part (and the positive imaginary
//! part of a pair first), since the order of an eigenvalue solver is its
//! own.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use ravl_aero::references;
use ravl_cli::cli::{CaseArg, Levels};
use ravl_cli::dynamics::{LagModel, Loaded, Outcome, session_systems_model};
use ravl_dyn::eigen::{Mode, eigenmodes};
use ravl_dyn::listing::{mode_summary, mode_summary_with_conditions};
use ravl_dyn::names::mode_infos;
use ravl_dyn::sysmat::ip;
use ravl_dyn::sysmat::je;
use ravl_dyn::{Eigenvalue, eig_file, eigenvalues};
use ravl_geom::mesh::Mesh;
use ravl_io::case::{RunFile, companion_path};

use crate::check::{error_text, warning_lines};
use crate::solve::{number, run_file};

/// Loads the configuration at `path` for `ravl <command>` (modes,
/// response): its warnings (unless `quiet`) and errors on stderr, the
/// run cases from the `.run` file beside it (which must hold some), the
/// lattice and `UNITL`. `Err` with the exit code after printing why.
pub(crate) fn load(path: &Path, quiet: bool, command: &str) -> Result<Loaded, ExitCode> {
    load_with_run(path, None, quiet, command)
}

/// [`load`] with the run cases read from `run` instead of the `.run` file
/// beside the configuration, when given (`ravl polars --run`, T1170).
pub(crate) fn load_with_run(
    path: &Path,
    run: Option<&Path>,
    quiet: bool,
    command: &str,
) -> Result<Loaded, ExitCode> {
    let name = path.display().to_string();
    let run_path = run.map_or_else(|| companion_path(path, "run"), Path::to_path_buf);
    let fail = |msg: String| {
        eprintln!("ravl {command}: {msg}");
        ExitCode::FAILURE
    };
    let bytes = std::fs::read(path).map_err(|e| fail(format!("can't read {name}: {e}")))?;
    let dir = path.parent().unwrap_or(Path::new(""));
    let latin1 = ravl_io::text::decode(&bytes).latin1;
    let file = match ravl_geom::input::load_avl_bytes(&bytes, dir) {
        Ok(f) => f,
        Err(e) => {
            let _ = std::io::stderr()
                .lock()
                .write_all(&error_text(&name, &bytes, latin1, &e));
            return Err(ExitCode::FAILURE);
        }
    };
    if !quiet {
        let _ = std::io::stderr()
            .lock()
            .write_all(&warning_lines(&name, &file, latin1));
    }
    // `--run FILE`: that file must exist (as `ravl solve --run`, T903).
    if let Some(p) = run
        && let Err(e) = std::fs::read(p)
    {
        return Err(fail(format!("can't read {}: {e}", p.display())));
    }
    let run = match run_file(&run_path, &file.control_name_bytes(), quiet) {
        Ok(r) => r,
        Err(msg) => {
            eprintln!("{msg}");
            return Err(ExitCode::FAILURE);
        }
    };
    let run_name = run_path.display().to_string();
    let RunFile::Read { tables, .. } = &run else {
        return Err(fail(format!(
            "{run_name}: can't be read; the eigenvalues need its run cases (mass, \
             inertia, velocity)"
        )));
    };
    if tables.nrun == 0 {
        return Err(fail(format!("{run_name} holds no run cases")));
    }
    let mesh = Mesh::from_avl(&file, dir, latin1)
        .map_err(|e| fail(format!("can't build the vortex lattice of {name}: {e}")))?;
    Ok(Loaded {
        file,
        mesh,
        run,
        run_name,
        unitl: Loaded::unitl_for(path),
    })
}

/// Edits the `wanted` run cases (from 1) of `loaded` for `targets`, as
/// `ravl trim` edits its case (T1663), or the message for an unknown
/// control.
fn edit_for_targets(
    loaded: &mut Loaded,
    path: &Path,
    wanted: &[usize],
    targets: &Targets,
) -> Result<(), String> {
    let name = path.display().to_string();
    let control_names = loaded.file.control_names();
    let moment_zero =
        crate::solve::resolve_zero_moments(&targets.zero_moments, &[], &control_names, &name)?;
    let t = ravl_cli::trim_edit::TrimTargets {
        cl: targets.cl,
        velocity: targets.velocity,
        moment_zero,
        ..Default::default()
    };
    if t.is_empty() {
        return Ok(());
    }
    // The mass file's values for --velocity, as `ravl trim` reads them.
    let mass_file = ravl_io::mass::read_mass_file(&ravl_cli::mass_file::path_for(path)).ok();
    let mass = ravl_io::run::mass::MassValues::from_file(mass_file.as_ref());
    let r = references(&loaded.file.header);
    let refs = ravl_io::run::flight::FlightReferences {
        sref: r.sref,
        cref: r.cref,
        bref: r.bref,
    };
    if let RunFile::Read { tables, .. } = &mut loaded.run {
        for &case in wanted {
            ravl_cli::trim_edit::edit_case(tables, case, &t, refs, &mass);
        }
    }
    Ok(())
}

/// The run cases `case` names (from 1), or the message when one is past
/// the file's `n`.
pub(crate) fn wanted_cases(case: CaseArg, n: usize, run_name: &str) -> Result<Vec<usize>, String> {
    let wanted: Vec<usize> = match case {
        CaseArg::All => (1..=n).collect(),
        CaseArg::One(k) => vec![k],
        CaseArg::List(ks) => ks,
    };
    match wanted.iter().find(|&&k| k > n) {
        Some(k) => Err(format!(
            "{run_name} has {n} run case{}, not {k}",
            if n == 1 { "" } else { "s" }
        )),
        None => Ok(wanted),
    }
}

/// Runs `ravl modes`: the eigenvalue file on stdout, warnings and errors
/// on stderr. Exit code 1 when the files can't be read or are refused,
/// when the run case doesn't exist, or when any run case asked for gets
/// no eigenvalues (its trim fails, it is ill-posed, or its mass or
/// inertia is zero).
///
/// With `json` (task T912) the eigenvalues are one JSON object on stdout
/// instead (see `docs/cli-json.md`), and a run case that gets none is
/// listed under `skipped` with the reason instead of on stderr.
///
/// With `eig` (task T913) the eigenvalue file is also written there, as
/// the MODE menu's `W` command writes it; with `locus` (T1291) the roots
/// its root-locus plot draws, as CSV (`locus_csv`).
///
/// With `quiet` (task T916) the `.avl` and `.run` files' warnings are left
/// out.
///
/// `ravl modes --polars --table` (T1299): the line under a case's table
/// naming the side file and how many strips' polar lookups were clamped
/// at the case's trimmed state (the JSON's `clamped`, T1274).
fn polars_footer(side: &Path, clamped: Option<&ravl_aero::polar::StripClamps>) -> String {
    let n = clamped.map_or(0, |c| c.len());
    let strips = if n == 1 { "strip" } else { "strips" };
    format!(
        "   polars: {}, {n} {strips} clamped at the trimmed state\n",
        side.display()
    )
}

/// A file written beside the output: its path and whether --force
/// replaces an existing one.
type Written<'a> = Option<(&'a Path, bool)>;

/// With `table` (task T116) each case's modes print as a table for people
/// instead (`ravl_dyn::listing::mode_summary`: name, eigenvalue, natural
/// frequency, damping ratio, period, time to half or double), the cases
/// separated by a blank line.
///
/// With `approximate` (task T1057) every output takes each case's system
/// by Etkin's approximate expressions instead (the MODE menu's `C`
/// command after `N`: `APPMAT` at the trimmed state).
///
/// With `rate_terms` (task T1107) each system has the alpha-dot and
/// beta-dot terms (the `O` menu's `RT` switch); the JSON says so with
/// `"rate_terms": true`. With `LagModel::Along` (task T1316) the rate
/// terms' lags are along the freestream; the JSON then also says
/// `"lag": "along"`. With `LagModel::Named` (task T1332) they come from
/// the named surface pairs; the JSON says `"lag": "pairs"` and lists
/// them under `lag_pairs`.
/// `ravl trim`'s targets that `ravl modes` takes (T1663): each wanted
/// run case is edited for them, as `ravl trim` edits it, before its
/// system is built.
pub struct Targets {
    /// Alpha trimmed to this lift coefficient.
    pub cl: Option<f64>,
    /// Level flight at this velocity.
    pub velocity: Option<f64>,
    /// `--cm-zero`, `--roll-zero` and `--yaw-zero` (constraint, control,
    /// option).
    pub zero_moments: Vec<(ravl_io::run::tables::Constraint, String, &'static str)>,
}

#[allow(clippy::too_many_arguments)]
pub fn run(
    path: &Path,
    (case, run_path): (CaseArg, Option<&Path>),
    (json, table, eispack, conditions, (levels, mass_sens)): (
        bool,
        bool,
        bool,
        bool,
        (Option<Levels>, bool),
    ),
    [eig, locus]: [Written<'_>; 2],
    quiet: bool,
    (approximate, rate_terms, lag): (bool, bool, &LagModel),
    (polars, karman_tsien, wave_drag, kappa): (Option<&Path>, bool, Option<f64>, Option<f64>),
    targets: &Targets,
    output: Option<(&Path, bool)>,
) -> ExitCode {
    let name = path.display().to_string();
    let fail = |msg: String| {
        eprintln!("ravl modes: {msg}");
        ExitCode::FAILURE
    };
    // T1523: an existing --output file is refused before any work; T1524:
    // so is an existing --eig file (AVL's W command asks first).
    // T1291: and an existing --locus file.
    if let Some(msg) = crate::solve::refuse_existing(output)
        .or_else(|| crate::solve::refuse_existing(eig))
        .or_else(|| crate::solve::refuse_existing(locus))
    {
        return fail(msg);
    }
    let eig = eig.map(|(p, _)| p);
    let locus = locus.map(|(p, _)| p);
    // T1639: `--run FILE` reads the run cases from that file.
    let mut loaded = match load_with_run(path, run_path, quiet, "modes") {
        Ok(l) => l,
        Err(code) => return code,
    };
    let run_name = loaded.run_name.clone();
    let n = match &loaded.run {
        RunFile::Read { tables, .. } => tables.nrun,
        _ => 0,
    };
    let wanted = match wanted_cases(case, n, &run_name) {
        Ok(w) => w,
        Err(msg) => return fail(msg),
    };
    // T1663: the wanted cases edited for ravl trim's targets.
    if let Err(msg) = edit_for_targets(&mut loaded, path, &wanted, targets) {
        return fail(msg);
    }
    if let LagModel::Named(names) = lag
        && let Err(e) = ravl_cli::dynamics::named_pairs(&loaded.mesh, names)
    {
        return fail(format!("--lag-pairs: {e} in {name}"));
    }
    // T1116: each case trimmed with the section polars from a fresh
    // session, as `ravl trim --polars` trims it.
    let outcomes = match polars {
        Some(side) => match crate::solve::read_polars_kt(side, &loaded.file, path, karman_tsien)
            .and_then(|p| {
                crate::solve::with_wave_drag(p, &loaded.file, &loaded.mesh, path, wave_drag)
            }) {
            Ok(p) => {
                // T1510: the polars that roll and yaw a symmetric airplane,
                // once per run (as `ravl solve`, T1509).
                if !quiet {
                    crate::solve::warn_symmetry_plane("ravl modes", side, &p.span, &loaded.file);
                }
                let o = ravl_cli::dynamics::polar_systems(&loaded, &wanted, (&p.span, p.scales));
                // T1384: the trimmed cases' critical Mach lines.
                if let Ok(o) = &o
                    && let Err(msg) = crate::solve::warn_dynamics_critical(
                        "ravl modes",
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
        None => session_systems_model(&loaded, &wanted, approximate, rate_terms, lag),
    };
    let outcomes = match outcomes {
        Ok(o) => o,
        Err(msg) => return fail(msg),
    };
    let refs = references(&loaded.file.header);
    let mut runs: Vec<(usize, Vec<Eigenvalue>)> = Vec::new();
    // The state of each case in `runs` (alpha and beta in degrees, the
    // velocity and mass parameters), for `--json`.
    let mut states: Vec<serde_json::Value> = Vec::new();
    // Each case's modes with their unit-norm eigenvectors (T857), for
    // `--json`.
    let mut vectors: Vec<serde_json::Value> = Vec::new();
    // With --polars (T1274), each case's clamped strips (and, T1485, its re_range) at its trimmed
    // state, for `--json`.
    let mut clamps: Vec<Option<(serde_json::Value, serde_json::Value)>> = Vec::new();
    // With --polars --karman-tsien (T1385), each case's strips past Korn's
    // critical Mach and near it, for `--json`.
    let mut critical: Vec<Option<(Vec<usize>, Vec<usize>)>> = Vec::new();
    // With --wave-drag (T1418), each case's wave drag share of CD.
    let mut cdws: Vec<Option<f64>> = Vec::new();
    let kappa_used = wave_drag.unwrap_or(kappa.unwrap_or(ravl_aero::compress::KAPPA_CONVENTIONAL));
    // Each case's mode table (T116), for `--table`.
    let mut tables: Vec<String> = Vec::new();
    // Why a case asked for got no eigenvalues: its stderr lines (after
    // `ravl modes: `), in order.
    let mut skipped: Vec<(usize, Vec<String>)> = Vec::new();
    for (k, outcome) in outcomes {
        let cs = match outcome {
            Outcome::System(cs) => cs,
            Outcome::Skipped(lines) => {
                skipped.push((k, lines));
                continue;
            }
        };
        match eigenvalues(&cs.system.a, cs.parval[ip::VEE], refs.bref, loaded.unitl) {
            Ok(mut values) => {
                // T1302: --order eispack keeps EISPACK RG's order.
                if eispack {
                    values = rg_ordered(&cs.system.a, values, |v| (v.re, v.im));
                } else {
                    values.sort_by(order);
                }
                if json || table {
                    match eigenmodes(&cs.system.a, cs.parval[ip::VEE], refs.bref, loaded.unitl) {
                        Ok(mut modes) => {
                            if eispack {
                                modes =
                                    rg_ordered(&cs.system.a, modes, |m| (m.value.re, m.value.im));
                            } else {
                                modes.sort_by(|a, b| order(&a.value, &b.value));
                            }
                            // T1191: each eigenvalue's condition number.
                            let kappas = if conditions {
                                match ravl_dyn::eigen::condition_numbers(&cs.system.a, &modes) {
                                    Ok(c) => Some(c),
                                    Err(e) => {
                                        skipped.push((
                                            k,
                                            vec![format!("run case {k} of {run_name}: {}", e.0)],
                                        ));
                                        continue;
                                    }
                                }
                            } else {
                                None
                            };
                            if table {
                                let infos = mode_infos(&modes, cs.parval[ip::VEE]);
                                let title = run_title(&loaded.run, k);
                                let mut t = match &kappas {
                                    Some(c) => {
                                        mode_summary_with_conditions(k, &title, &modes, &infos, c)
                                    }
                                    None => mode_summary(k, &title, &modes, &infos),
                                };
                                // T1903: a note when no mode is named spiral or
                                // phugoid (the motions couple, as in a banked turn).
                                let missing: Vec<&str> = [
                                    (ravl_dyn::ModeName::Phugoid, "phugoid"),
                                    (ravl_dyn::ModeName::Spiral, "spiral"),
                                ]
                                .into_iter()
                                .filter(|(n, _)| infos.iter().all(|i| i.name != *n))
                                .map(|(_, s)| s)
                                .collect();
                                if !missing.is_empty() {
                                    t.push_str(&format!(
                                        "   no mode named {} (see docs/dynamics.md, \"Names in a banked turn\")\n",
                                        missing.join(" or ")
                                    ));
                                }
                                // T1613: the modes' handling-qualities levels.
                                if let Some(l) = levels {
                                    t.push_str(&levels_text(&modes, &infos, &cs.inputs, l));
                                }
                                // T1299: with --polars, a footer naming the side
                                // file and the strips clamped at the trimmed state.
                                if let Some(side) = polars {
                                    t.push_str(&polars_footer(side, cs.clamped.as_ref()));
                                }
                                tables.push(t);
                            } else {
                                let mut v = modes_json(&modes, cs.parval[ip::VEE]);
                                if let (Some(c), Some(list)) = (&kappas, v.as_array_mut()) {
                                    for (m, kappa) in list.iter_mut().zip(c) {
                                        m["condition"] = number(*kappa);
                                    }
                                }
                                // T1906: each mode's eigenvalue change per
                                // unit of each mass property.
                                if let (true, Some(list)) = (mass_sens, v.as_array_mut()) {
                                    let table =
                                        ravl_dyn::eigen::left_modes(&cs.system.a, &modes)
                                            .map_err(|e| e.0)
                                            .and_then(|left| {
                                                ravl_dyn::eigen::mass_sensitivities(
                                                    &cs.inputs, &modes, &left,
                                                )
                                                .map_err(|missing| {
                                                    let lines: Vec<&str> = missing
                                                        .iter()
                                                        .map(|m| m.message().trim())
                                                        .collect();
                                                    lines.join(" ")
                                                })
                                            });
                                    match table {
                                        Ok(table) => {
                                            for (j, m) in list.iter_mut().enumerate() {
                                                let mut o = serde_json::Map::new();
                                                for (p, row) in &table {
                                                    o.insert(
                                                        mass_key(*p).to_string(),
                                                        serde_json::json!({"re": number(row[j].re), "im": number(row[j].im)}),
                                                    );
                                                }
                                                m["mass_sensitivities"] =
                                                    serde_json::Value::Object(o);
                                            }
                                        }
                                        Err(e) => {
                                            skipped.push((
                                                k,
                                                vec![format!("run case {k} of {run_name}: {e}")],
                                            ));
                                            continue;
                                        }
                                    }
                                }
                                // T1613: each mode's level (and the short
                                // period's CAP, n/alpha and pair level).
                                if let (Some(l), Some(list)) = (levels, v.as_array_mut()) {
                                    let infos = mode_infos(&modes, cs.parval[ip::VEE]);
                                    let hq = Hq::of(&cs.inputs, l);
                                    for (m, info) in list.iter_mut().zip(&infos) {
                                        hq.add_json(m, info);
                                    }
                                }
                                vectors.push(v);
                            }
                        }
                        Err(e) => {
                            skipped.push((k, vec![format!("run case {k} of {run_name}: {}", e.0)]));
                            continue;
                        }
                    }
                }
                runs.push((k, values));
                // T1485: with the trimmed case's Reynolds number range.
                clamps.push(cs.clamped.as_ref().map(|c| {
                    (
                        crate::solve::clamped_json(c),
                        crate::solve::re_range_value(cs.re_range),
                    )
                }));
                cdws.push(cs.cdw);
                critical.push(if karman_tsien {
                    match crate::solve::case_critical_lists(
                        (&loaded.file, &loaded.mesh, path),
                        &cs,
                        kappa_used,
                    ) {
                        Ok(c) => c,
                        Err(msg) => return fail(msg),
                    }
                } else {
                    None
                });
                states.push(serde_json::json!({
                    "alpha": number(cs.alpha),
                    "beta": number(cs.beta),
                    "velocity": number(cs.parval[ip::VEE]),
                    "mass": number(cs.parval[ip::MASS]),
                }));
            }
            Err(e) => {
                skipped.push((k, vec![format!("run case {k} of {run_name}: {}", e.0)]));
            }
        }
    }
    let failed = !skipped.is_empty();
    let eig_text = eig_file(&loaded.file.header.title, &runs);
    if let Some(eig) = eig
        && let Err(e) = std::fs::write(eig, &eig_text)
    {
        return fail(format!("can't write {}: {e}", eig.display()));
    }
    if let Some(locus) = locus
        && let Err(e) = std::fs::write(locus, locus_csv(&runs))
    {
        return fail(format!("can't write {}: {e}", locus.display()));
    }
    let out = if json {
        let cases: Vec<serde_json::Value> = runs
            .iter()
            .zip(states)
            .zip(vectors)
            .zip(clamps)
            .zip(critical)
            .zip(cdws)
            .map(
                |((((((k, values), state), modes), clamped), critical), cdw)| {
                    let eig: Vec<serde_json::Value> = values
                        .iter()
                        .map(|e| serde_json::json!({"re": number(e.re), "im": number(e.im)}))
                        .collect();
                    let mut c = serde_json::json!(
                        {"case": k, "state": state, "eigenvalues": eig, "modes": modes}
                    );
                    if let Some((clamped, re_range)) = clamped {
                        c["clamped"] = clamped;
                        c["re_range"] = re_range;
                    }
                    // T1385: with --karman-tsien, the strips past Korn's
                    // critical Mach and near it.
                    if let Some((past, near)) = critical {
                        c["critical_mach_strips"] = serde_json::json!(past);
                        c["near_critical_strips"] = serde_json::json!(near);
                    }
                    // T1418: with --wave-drag, its share of CD.
                    if let Some(cdw) = cdw {
                        c["cdw"] = number(cdw);
                    }
                    c
                },
            )
            .collect();
        let skipped: Vec<serde_json::Value> = skipped
            .iter()
            .map(|(k, lines)| serde_json::json!({"case": k, "message": lines[0]}))
            .collect();
        let mut v = serde_json::json!({
            "file": name,
            "run": run_name,
            "cases": cases,
            "skipped": skipped,
            "system": if approximate { "approximate" } else { "full" },
        });
        if rate_terms {
            v["rate_terms"] = serde_json::Value::Bool(true);
        }
        // T1914: the category and class the levels are for, as the option names them.
        if let Some((cat, class)) = levels {
            use ravl_dyn::hq::{AircraftClass as K, Category as C};
            let cat = match cat {
                C::A => "A",
                C::B => "B",
                C::C => "C",
            };
            let class = match class {
                K::I => "I",
                K::IIL => "IIL",
                K::IIC => "IIC",
                K::III => "III",
                K::IV => "IV",
            };
            v["levels"] = serde_json::json!({"category": cat, "class": class});
        }
        match lag {
            LagModel::X => {}
            LagModel::Along => v["lag"] = serde_json::Value::String("along".into()),
            LagModel::Named(names) => {
                v["lag"] = serde_json::Value::String("pairs".into());
                v["lag_pairs"] = serde_json::json!(names);
            }
        }
        if let Some(p) = polars {
            v["polars"] = serde_json::Value::String(p.display().to_string());
            v["swept"] = crate::solve::swept_json(p);
        }
        // T1350: the tables read with the Karman-Tsien rule.
        if karman_tsien {
            v["karman_tsien"] = serde_json::Value::Bool(true);
        }
        // T1355: Lock's wave drag's kappa.
        if let Some(k) = wave_drag {
            v["wave_drag"] = crate::solve::number(k);
        }
        format!("{v}\n")
    } else if table {
        for (_, lines) in &skipped {
            for l in lines {
                eprintln!("ravl modes: {l}");
            }
        }
        tables.join("\n")
    } else {
        for (_, lines) in &skipped {
            for l in lines {
                eprintln!("ravl modes: {l}");
            }
        }
        eig_text
    };
    // T1481: text solved with swept polars names the sweep first, as the
    // listings of T1461 do.
    let out = match polars {
        Some(p) if !json && crate::solve::swept_json(p) == serde_json::Value::Bool(true) => {
            crate::solve::swept_header(p) + &out
        }
        _ => out,
    };
    // T1522: or into the --output file.
    match crate::solve::emit(&out, output) {
        Ok(()) if !failed => ExitCode::SUCCESS,
        Ok(()) => ExitCode::FAILURE,
        Err(msg) if msg.is_empty() => ExitCode::FAILURE,
        Err(msg) => fail(msg),
    }
}

/// The order `ravl modes` prints eigenvalues in: by real part, then the
/// positive imaginary part first.
/// `--locus`'s CSV (T1291): `case,sigma,omega`, then one row per
/// eigenvalue that the MODE menu's root-locus plot draws (PLROOT draws
/// those with an imaginary part of at least -1e-4), case by case in the
/// order given; numbers as Rust's shortest round-trip text.
// The roots AVL 3.52 plsubs.f PLROOT draws (the plot itself is not ported).
fn locus_csv(runs: &[(usize, Vec<Eigenvalue>)]) -> String {
    let mut s = String::from("case,sigma,omega\n");
    for (k, values) in runs {
        for v in values.iter().filter(|v| v.im >= -1.0e-4) {
            s.push_str(&format!("{k},{},{}\n", v.re, v.im));
        }
    }
    s
}

fn order(a: &Eigenvalue, b: &Eigenvalue) -> std::cmp::Ordering {
    a.re.total_cmp(&b.re).then(b.im.total_cmp(&a.im))
}

/// `items` (eigenvalues or modes of the system matrix `a`) in EISPACK
/// RG's order, as AVL's MODE menu lists them (T1302, through
/// `ravl_dyn::eispack::rg_order`, as `eigenmodes_rg_order` orders
/// modes); unchanged when RG does not converge.
fn rg_ordered<T>(
    a: &[[f64; ravl_dyn::NSYS]; ravl_dyn::NSYS],
    items: Vec<T>,
    value: impl Fn(&T) -> (f64, f64),
) -> Vec<T> {
    let rows: Vec<Vec<f64>> = a.iter().map(|r| r.to_vec()).collect();
    let values: Vec<(f64, f64)> = items.iter().map(&value).collect();
    let Some(order) = ravl_dyn::eispack::rg_order(&rows, &values) else {
        return items;
    };
    let mut slots: Vec<Option<T>> = items.into_iter().map(Some).collect();
    order
        .into_iter()
        .map(|j| slots[j].take().expect("each item once"))
        .collect()
}

/// The state names of an eigenvector, in AVL's state order, as MODE's
/// listing (`EIGLST`) labels them.
pub(crate) const STATE_NAMES: [(&str, usize); 12] = [
    ("u", je::U),
    ("w", je::W),
    ("q", je::Q),
    ("the", je::TH),
    ("v", je::V),
    ("p", je::P),
    ("r", je::R),
    ("phi", je::PH),
    ("x", je::X),
    ("y", je::Y),
    ("z", je::Z),
    ("psi", je::PS),
];

/// `--json`'s `modes` of a case (T857): each mode's eigenvalue and
/// unit-norm eigenvector (`ravl_dyn::eigen::eigenmodes`), in the order of
/// the eigenvalues, with its name and time scales (T742:
/// `ravl_dyn::names::mode_infos` at the speed `vee`; `null` where a mode
/// has none).
fn modes_json(modes: &[Mode], vee: f64) -> serde_json::Value {
    let infos = mode_infos(modes, vee);
    let opt = |v: Option<f64>| v.map_or(serde_json::Value::Null, number);
    modes
        .iter()
        .zip(&infos)
        .map(|(m, info)| {
            let vector: Vec<serde_json::Value> = STATE_NAMES
                .iter()
                .map(|(name, j)| {
                    let c = m.vector[*j];
                    serde_json::json!({"state": name, "re": number(c.re), "im": number(c.im)})
                })
                .collect();
            serde_json::json!({
                "re": number(m.value.re),
                "im": number(m.value.im),
                "vector": vector,
                "name": serde_json::to_value(info.name).expect("a mode name serializes"),
                "natural_frequency": number(info.natural_frequency),
                "damping_ratio": number(info.damping_ratio),
                "period": opt(info.period),
                "time_to_half": opt(info.time_to_half),
                "time_to_double": opt(info.time_to_double),
            })
        })
        .collect()
}

/// The JSON key of a mass property (`--mass-sensitivities`, T1906).
fn mass_key(p: ravl_dyn::eigen::MassParameter) -> &'static str {
    use ravl_dyn::eigen::MassParameter as P;
    match p {
        P::Mass => "mass",
        P::Ixx => "ixx",
        P::Iyy => "iyy",
        P::Izz => "izz",
        P::Ixy => "ixy",
        P::Iyz => "iyz",
        P::Izx => "izx",
    }
}

/// What `--levels` (T1613) rates the modes with: the category and class,
/// and the level-flight load factor per angle of attack of the case's
/// system (`ravl_dyn::hq::lift_and_slope`).
struct Hq {
    levels: Levels,
    n_alpha: f64,
}

impl Hq {
    fn of(inputs: &ravl_dyn::sysmat::SysInputs, levels: Levels) -> Self {
        let (cl, cl_a) = ravl_dyn::hq::lift_and_slope(inputs);
        Self {
            levels,
            n_alpha: ravl_dyn::hq::load_factor_per_alpha(cl, cl_a),
        }
    }

    /// The mode's MIL-F-8785C level.
    fn level(&self, info: &ravl_dyn::names::ModeInfo) -> ravl_dyn::hq::Level {
        ravl_dyn::hq::mode_level(info, self.levels.0, self.levels.1)
    }

    /// The short period's control anticipation parameter and pair level.
    fn short_period(&self, info: &ravl_dyn::names::ModeInfo) -> (f64, ravl_dyn::hq::Level) {
        let w = info.natural_frequency;
        (
            ravl_dyn::hq::control_anticipation(w, self.n_alpha),
            ravl_dyn::hq::short_period_pair_level(
                info.damping_ratio,
                w,
                self.n_alpha,
                self.levels.0,
                self.levels.1,
            ),
        )
    }

    /// Adds `level` to a mode's JSON, and for the short period `cap`,
    /// `n_alpha` and `pair_level`.
    fn add_json(&self, m: &mut serde_json::Value, info: &ravl_dyn::names::ModeInfo) {
        let level = |l| serde_json::to_value(l).expect("a level serializes");
        m["level"] = level(self.level(info));
        // T1993: the requirement the level was judged by.
        m["requirement"] = serde_json::Value::String(ravl_dyn::hq::requirement(info.name).into());
        if info.name == ravl_dyn::ModeName::ShortPeriod {
            let (cap, pair) = self.short_period(info);
            m["cap"] = number(cap);
            m["n_alpha"] = number(self.n_alpha);
            m["pair_level"] = level(pair);
        }
    }
}

/// The level text `--table --levels` adds under a case's table (T1613):
/// the category and class, then one line per named mode (a conjugate pair
/// once, in the table's order) with its level, the short period's also
/// with its CAP, n/alpha and pair level.
fn levels_text(
    modes: &[Mode],
    infos: &[ravl_dyn::names::ModeInfo],
    inputs: &ravl_dyn::sysmat::SysInputs,
    levels: Levels,
) -> String {
    let hq = Hq::of(inputs, levels);
    let class = serde_json::to_value(levels.1).expect("a class serializes");
    let mut out = format!(
        "   MIL-F-8785C levels, category {:?}, class {}:\n",
        levels.0,
        class.as_str().unwrap_or("?")
    );
    for (m, info) in modes.iter().zip(infos) {
        if m.value.im < 0.0 {
            continue;
        }
        let name = info.name.label();
        // T2236: with what the level means, in the sweep summary's words.
        let level = level_words(hq.level(info));
        // T1990: the requirement the level was judged by, at the end.
        let req = ravl_dyn::hq::requirement(info.name);
        if info.name == ravl_dyn::ModeName::ShortPeriod {
            let (cap, pair) = hq.short_period(info);
            out.push_str(&format!(
                "   {name:<14}  level {level}; CAP {cap:.4e} (rad/s)^2/g, n/alpha {:.4e} g/rad, pair level {} (level by {req})\n",
                hq.n_alpha,
                level_words(pair)
            ));
        } else {
            out.push_str(&format!("   {name:<14}  level {level} (by {req})\n"));
        }
    }
    out
}

/// T2236: a level and its meaning, `2 (acceptable)` or `worse (worse than
/// Level 3)`, with [`ravl_aero::sweep::LEVEL_WORDS`].
fn level_words(l: ravl_dyn::hq::Level) -> String {
    use ravl_dyn::hq::Level;
    let k = match l {
        Level::One => 0,
        Level::Two => 1,
        Level::Three => 2,
        Level::Worse => 3,
    };
    format!("{} ({})", level_text(l), ravl_aero::sweep::LEVEL_WORDS[k])
}

/// A level as the table writes it: `1`, `2`, `3` or `worse`.
fn level_text(l: ravl_dyn::hq::Level) -> &'static str {
    use ravl_dyn::hq::Level;
    match l {
        Level::One => "1",
        Level::Two => "2",
        Level::Three => "3",
        Level::Worse => "worse",
    }
}

/// Run case `k`'s (from 1) title, trimmed, or `-unnamed-`.
fn run_title(run: &RunFile, k: usize) -> String {
    match run {
        RunFile::Read { tables, .. } => tables
            .titles
            .get(k - 1)
            .cloned()
            .flatten()
            .map_or_else(|| "-unnamed-".to_string(), |t| t.trim().to_string()),
        _ => "-unnamed-".to_string(),
    }
}

/// `ravl modes --animate DIR` (task T1014): the frames of every mode of
/// the one run case in `case` (`ravl_aero::mode_animation`: trimmed from a
/// fresh session with MODE's 10 iterations, frames at the MODE menu's
/// default `T` settings), each written as
/// `ravl_dyn::animation::frames_csv` into `DIR/NAME_mode<k>.csv` (k from
/// 1, in the eigenmodes' order), `DIR` made if missing; stdout lists each
/// file and its mode's name (`mode_infos`).
///
/// `times` (task T943) are the movie's frame step and length, the MODE
/// menu's `T` values `DTMOVIE` and `TMOVIE`; settings that give no frames
/// are refused before any work with `FrameError`'s text.
pub fn animate(
    path: &Path,
    (case, run_path): (CaseArg, Option<&Path>),
    dir: &Path,
    quiet: bool,
    (dt_frame, movie_time): (f64, f64),
) -> ExitCode {
    let fail = |msg: String| {
        eprintln!("ravl modes: {msg}");
        ExitCode::FAILURE
    };
    let mut session = ravl_dyn::modemenu::ModeSession::default();
    session.time.settings.dt_frame = dt_frame;
    session.time.settings.movie_time = movie_time;
    if let Err(e) = ravl_dyn::modetime::movie_frames(&session.time.settings) {
        return fail(format!(
            "--dt-frame {dt_frame}, --movie-time {movie_time}: {e}"
        ));
    }
    let loaded = match load_with_run(path, run_path, quiet, "modes") {
        Ok(l) => l,
        Err(code) => return code,
    };
    let run_name = loaded.run_name.clone();
    let n = match &loaded.run {
        RunFile::Read { tables, .. } => tables.nrun,
        _ => 0,
    };
    let wanted = match wanted_cases(case, n, &run_name) {
        Ok(w) => w,
        Err(msg) => return fail(msg),
    };
    let [k] = wanted[..] else {
        return fail(format!(
            "--animate writes the modes of one run case: give --case N ({run_name} has {n} run case{})",
            if n == 1 { "" } else { "s" }
        ));
    };
    let anim = match ravl_aero::mode_animation(
        &mut ravl_aero::Session::new(),
        &loaded.file,
        &loaded.mesh,
        &loaded.run,
        k - 1,
        loaded.unitl,
        &session,
    ) {
        Ok(a) => a,
        Err(e) => {
            return fail(format!(
                "run case {k} of {run_name}: {}",
                e.to_string().trim_end()
            ));
        }
    };
    if let Err(e) = std::fs::create_dir_all(dir) {
        return fail(format!("can't make {}: {e}", dir.display()));
    }
    let stem = path
        .file_stem()
        .map_or_else(|| "modes".into(), |s| s.to_string_lossy().into_owned());
    let mut listing = String::new();
    for (m, (frames, info)) in anim.frames.iter().zip(&anim.infos).enumerate() {
        let file = dir.join(format!("{stem}_mode{}.csv", m + 1));
        if let Err(e) = std::fs::write(&file, ravl_dyn::animation::frames_csv(frames)) {
            return fail(format!("can't write {}: {e}", file.display()));
        }
        listing.push_str(&format!("{}  {}\n", file.display(), info.name.label()));
    }
    let _ = std::io::stdout().lock().write_all(listing.as_bytes());
    ExitCode::SUCCESS
}
