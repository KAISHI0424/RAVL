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
    (json, quiet): (bool, bool),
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
    // T1169: the strips whose lookups went past a table's edge at each
    // alpha, as `solve --polars` notes them (the same solves: the session
    // is not swept, so every strip's Mach number is the run case's, and
    // no design deflections, as `strip_polars_csv_for` solves).
    let clamps = ravl_aero::polar::solve_batch_with_polars_clamps(
        &prep,
        file,
        mesh,
        &points,
        &[],
        Some(&session.polars),
        &session.conditions.reynolds,
    );
    for (a, r) in alphas.iter().zip(&clamps) {
        if let Ok((_, c)) = r
            && !c.is_empty()
        {
            eprintln!(
                "ravl polars: warning: run case {case} of {} at alpha {a}: {}",
                path.display(),
                crate::solve::clamp_note(c)
            );
        }
    }
    let text = if json {
        let mut t = polars_json(&csv, alphas, (path, &loaded.run_name, &side), case).to_string();
        t.push('\n');
        t
    } else {
        csv
    };
    let csv = text;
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
            .map_err(|e| format!("can't write the output: {e}")),
    };
    match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => fail(msg),
    }
}

/// The sweep's CSV as `ravl polars --json` gives it (T1166,
/// docs/schema/polars.schema.json): one object per alpha, in the order
/// given, its `alpha` the value given, with every strip's numbers as the
/// CSV has them (they read back to the same bits); a strip without a
/// section table has null `table_cd` and `table_cm`.
fn polars_json(
    csv: &str,
    given: &[f64],
    (path, run, side): (&Path, &str, &Path),
    case: usize,
) -> serde_json::Value {
    use crate::solve::number;
    use serde_json::{Map, Value, json};
    let n_alpha = given.len();
    let mut alphas: Vec<Vec<Value>> = vec![Vec::new(); n_alpha];
    for (k, line) in csv.lines().skip(1).enumerate() {
        let f: Vec<&str> = line.split(',').collect();
        let num = |i: usize| -> Value {
            if f[i].is_empty() {
                Value::Null
            } else {
                number(f[i].parse::<f64>().expect("the CSV's own number"))
            }
        };
        let mut strip = Map::new();
        strip.insert(
            "strip".into(),
            json!(f[0].parse::<usize>().expect("the CSV's strip")),
        );
        for (i, key) in [
            (1, "re"),
            (2, "mach"),
            (4, "cl"),
            (5, "cd"),
            (6, "cm"),
            (7, "table_cd"),
            (8, "table_cm"),
        ] {
            strip.insert(key.into(), num(i));
        }
        alphas[k % n_alpha].push(Value::Object(strip));
    }
    json!({
        "file": path.display().to_string(),
        "run": run,
        "case": case,
        "polars": side.display().to_string(),
        "alphas": given
            .iter()
            .zip(alphas)
            .map(|(&a, strips)| json!({"alpha": number(a), "strips": strips}))
            .collect::<Vec<_>>(),
    })
}
