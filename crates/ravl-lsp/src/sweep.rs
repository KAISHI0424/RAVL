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
        Ok(s) => {
            let Some(dir) = path.map(|p| p.parent().unwrap_or(std::path::Path::new(""))) else {
                return Vec::new();
            };
            [
                ("model", Some(&s.model), s.model_line),
                ("mass", s.mass.as_ref(), s.mass_line),
                ("run", s.run.as_ref(), s.run_line),
            ]
            .into_iter()
            .filter_map(|(what, name, line)| {
                let p = dir.join(name?);
                let e = std::fs::read(&p).err()?;
                Some(diagnostics::line_diagnostic(
                    text,
                    line,
                    DiagnosticSeverity::ERROR,
                    &format!("{what} file {}: {e}", p.display()),
                ))
            })
            .collect()
        }
        Err(e) => vec![diagnostics::line_diagnostic(
            text,
            e.line,
            DiagnosticSeverity::ERROR,
            &e.message,
        )],
    }
}

/// The `ravl/sweep` answer for a sweep file's text: `{"schema": 1,
/// "error": null, "sweep": {...}}` when it parses, `{"schema": 1,
/// "error": {"line", "message"}, "sweep": null}` when not.
pub fn sweep_form(text: &str) -> Value {
    match parse_sweep(text) {
        Ok(s) => json!({"schema": 1, "error": null, "sweep": form(&s)}),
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
