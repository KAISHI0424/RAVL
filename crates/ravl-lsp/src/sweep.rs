//! Sweep files in the editor (T1614, first part of the sweep editor
//! T813): the parser's error as a diagnostic and the parsed file as the
//! form the extension's sweep editor shows (`ravl/sweep`, schema in
//! `docs/vscode-model.md`).

use lsp_types::{Diagnostic, DiagnosticSeverity};
use ravl_io::sweep::{Sampling, SweepFile, Values, parse_sweep};
use serde_json::{Value, json};

use crate::diagnostics;

/// The request that answers the form of an open sweep file.
pub const METHOD: &str = "ravl/sweep";

/// The run-case names a sweep parameter may set (`ravl_aero::sweep::
/// RUN_CASE_NAMES`; a test checks they are equal).
pub const RUN_CASE_NAMES: [&str; 7] = ["alpha", "beta", "pb2V", "qc2V", "rb2V", "Mach", "CDo"];

/// The paths a parameter of the sweep at `path` may name (T1751), in the
/// order `ravl sweep` binds them: the run-case names, then (when the model
/// beside the sweep file reads and parses) its control and design names
/// and its model paths (`ravl_io::avl::model_paths`).
fn parameter_paths(s: &SweepFile, path: Option<&std::path::Path>) -> Vec<String> {
    let mut out: Vec<String> = RUN_CASE_NAMES.iter().map(|n| (*n).to_string()).collect();
    let Some(dir) = path.map(|p| p.parent().unwrap_or(std::path::Path::new(""))) else {
        return out;
    };
    let model = dir.join(&s.model);
    let Ok(bytes) = std::fs::read(&model) else {
        return out;
    };
    let folder = model.parent().unwrap_or(std::path::Path::new(""));
    let Ok(avl) = ravl_io::avl::parse_avl_bytes_in_checking(&bytes, folder, |_| Ok(())) else {
        return out;
    };
    for n in avl.control_names().into_iter().chain(avl.design_names()) {
        if !out.iter().any(|o| o == n) {
            out.push(n.to_string());
        }
    }
    for p in ravl_io::avl::model_paths(&avl) {
        // `Mach` is a run-case name and a header value: listed once.
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// The `[output]` column names `ravl sweep` knows (T1753): its outputs and
/// derivatives (`ravl_aero::sweep::OUTPUTS`, `DERIVATIVES`), then the mode
/// columns (`MODE_COLUMNS`: each mode's `re`, `im`, `zeta`, `wn`); a test
/// checks they are the CLI's.
pub fn column_names() -> Vec<String> {
    const OUTPUTS: [&str; 16] = [
        "CL", "CD", "CY", "Cl", "Cm", "Cn", "CLff", "CDff", "CYff", "e", "CLa", "CYb", "Clp",
        "Cmq", "Cnr", "Cma",
    ];
    const MODES: [&str; 5] = ["short_period", "phugoid", "dutch_roll", "roll", "spiral"];
    const QUANTITIES: [&str; 4] = ["re", "im", "zeta", "wn"];
    let mut out: Vec<String> = OUTPUTS.iter().map(|c| (*c).to_string()).collect();
    for m in MODES {
        out.extend(QUANTITIES.iter().map(|q| format!("{m}.{q}")));
    }
    out
}

/// The request that answers the first points of an open sweep file (T1748).
pub const POINTS_METHOD: &str = "ravl/sweepPoints";

/// How many points `ravl/sweepPoints` gives at most.
pub const PREVIEW_POINTS: usize = 20;

/// The largest sweep whose points `ravl/sweepPoints` builds (they are all
/// built to take the first ones, as `ravl sweep` builds them).
pub const PREVIEW_BUILD_MAX: usize = 100_000;

/// The `ravl/sweepPoints` answer for a sweep file's text (T1748): `null`
/// when it does not parse; else `{"parameters": [path...], "total": n,
/// "points": [[value...]...]}` with the first [`PREVIEW_POINTS`] of
/// `SweepFile::points` (one value per parameter, in file order), `total`
/// its point count (`null` when too large to count) and `points` `null`
/// when the sweep has more than [`PREVIEW_BUILD_MAX`] points.
pub fn sweep_points(text: &str) -> Value {
    let Ok(s) = parse_sweep(text) else {
        return Value::Null;
    };
    let total = s.point_count();
    let points = match total {
        Some(n) if n <= PREVIEW_BUILD_MAX => {
            let mut p = s.points();
            p.truncate(PREVIEW_POINTS);
            json!(p)
        }
        _ => Value::Null,
    };
    let parameters: Vec<&str> = s.parameters.iter().map(|p| p.path.as_str()).collect();
    json!({"parameters": parameters, "total": total, "points": points})
}

/// The diagnostics of a sweep file's text: [`parse_sweep`]'s error, from
/// the start of its line to the line's end (none when the file parses).
pub fn sweep_diagnostics(text: &str) -> Vec<Diagnostic> {
    sweep_diagnostics_at(text, None)
}

/// [`sweep_diagnostics`] of the sweep file at `path` (T1739): when it
/// parses, also each model, mass or run key whose file (beside the sweep
/// file) does not read, on that key's line, with the message `ravl sweep`
/// gives ("mass file DIR/x.mass: No such file or directory (os error 2)").
pub fn sweep_diagnostics_at(text: &str, path: Option<&std::path::Path>) -> Vec<Diagnostic> {
    match parse_sweep(text) {
        Ok(s) => file_errors(&s, path)
            .into_iter()
            .filter_map(|(_, line, message)| {
                Some(diagnostics::line_diagnostic(
                    text,
                    line,
                    DiagnosticSeverity::ERROR,
                    &message?,
                ))
            })
            .collect(),
        Err(e) => vec![diagnostics::line_diagnostic(
            text,
            e.line,
            DiagnosticSeverity::ERROR,
            &e.message,
        )],
    }
}

/// T1739, T1740: the model, mass and run keys of `s` (the sweep file at
/// `path`) as `(key, line, error)`: the message `ravl sweep` gives when
/// the file the key names (beside the sweep file) does not read, else
/// `None`; `None` for every key without a path or without the key.
fn file_errors(
    s: &SweepFile,
    path: Option<&std::path::Path>,
) -> Vec<(&'static str, usize, Option<String>)> {
    let dir = path.map(|p| p.parent().unwrap_or(std::path::Path::new("")));
    [
        ("model", Some(&s.model), s.model_line),
        ("mass", s.mass.as_ref(), s.mass_line),
        ("run", s.run.as_ref(), s.run_line),
    ]
    .into_iter()
    .map(|(what, name, line)| {
        let message = dir.zip(name).and_then(|(dir, name)| {
            let p = dir.join(name);
            let e = std::fs::read(&p).err()?;
            Some(format!("{what} file {}: {e}", p.display()))
        });
        (what, line, message)
    })
    .collect()
}

/// The `ravl/sweep` answer for a sweep file's text: `{"schema": 1,
/// "error": null, "sweep": {...}, "files": {...}}` when it parses,
/// `{"schema": 1, "error": {"line", "message"}, "sweep": null}` when not.
/// `files` (T1740) has a `model`, `mass` and `run` key each: `null` here
/// (no path), see [`sweep_form_at`]. `points` (T1746) is the number of
/// points the sweep runs (`SweepFile::point_count`, the count `ravl sweep`
/// checks against `max_points`), `null` when it does not fit a `usize`.
/// `paths` (T1751) lists the names a parameter may set: here only the
/// run-case names (no model to read), see [`sweep_form_at`]. `columns`
/// (T1753) lists the `[output]` column names ([`column_names`]).
pub fn sweep_form(text: &str) -> Value {
    sweep_form_at(text, None)
}

/// [`sweep_form`] of the sweep file at `path` (T1740): `files` gives each
/// model, mass or run key's error when its file does not read (the
/// diagnostic's message), else `null`; `paths` (T1751) also has the
/// model's control, design and model paths when the model reads.
pub fn sweep_form_at(text: &str, path: Option<&std::path::Path>) -> Value {
    match parse_sweep(text) {
        Ok(s) => {
            let files: serde_json::Map<String, Value> = file_errors(&s, path)
                .into_iter()
                .map(|(what, _, m)| (what.to_string(), json!(m)))
                .collect();
            json!({
                "schema": 1,
                "error": null,
                "sweep": form(&s),
                "files": files,
                "points": s.point_count(),
                "paths": parameter_paths(&s, path),
                "columns": column_names(),
            })
        }
        Err(e) => json!({
            "schema": 1,
            "error": {"line": e.line, "message": e.message},
            "sweep": null,
        }),
    }
}

fn form(s: &SweepFile) -> Value {
    let sampling = match s.sampling {
        Sampling::Factorial => json!({"kind": "factorial"}),
        Sampling::Zip => json!({"kind": "zip"}),
        // The seed as text: a u64 does not fit a JavaScript number.
        Sampling::Lhs { samples, seed } => {
            json!({"kind": "lhs", "samples": samples, "seed": seed.to_string()})
        }
    };
    let parameters: Vec<Value> = s
        .parameters
        .iter()
        .map(|p| {
            let values = match &p.values {
                Values::List(v) => json!({"kind": "list", "values": v}),
                Values::Count { start, stop, count } => {
                    json!({"kind": "count", "start": start, "stop": stop, "count": count})
                }
                Values::Step { start, stop, step } => {
                    json!({"kind": "step", "start": start, "stop": stop, "step": step})
                }
                Values::Bounds { start, stop } => {
                    json!({"kind": "bounds", "start": start, "stop": stop})
                }
            };
            json!({"path": p.path, "line": p.line, "values": values})
        })
        .collect();
    let derived: Vec<Value> = s
        .derived
        .iter()
        .map(|d| json!({"path": d.path, "expr": d.text, "line": d.line}))
        .collect();
    let lines = |names: &[String], lines: &[usize]| -> Vec<Value> {
        names
            .iter()
            .zip(lines)
            .map(|(n, l)| json!({"name": n, "line": l}))
            .collect()
    };
    json!({
        "model": s.model,
        "mass": s.mass,
        "run": s.run,
        "case": s.case,
        "sampling": sampling,
        "parameters": parameters,
        "derived": derived,
        "columns": lines(&s.columns, &s.column_lines),
        "sensitivities": lines(&s.sensitivities, &s.sensitivity_lines),
        "csv": s.csv,
        "max_points": s.max_points,
        "fast": s.fast,
    })
}
