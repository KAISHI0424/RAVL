//! The table of `volar sweep FILE --sensitivities PATH,...` (T1558) and its
//! JSON (T2604), shared by the program and the Python module's
//! `volar.sensitivities` (T2616).

use std::path::Path;

use serde_json::{Map, Value, json};
use volar_aero::exec::AxisOptions;
use volar_aero::geomsens::TrimmedSensitivity;
use volar_aero::sweep::{
    RunSweepError, base_sensitivities, pick_sensitivity_columns, sort_sensitivities,
};

/// Which part of the table is wanted.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// `--tol`: the error bounds' tolerance.
    pub tol: Option<f64>,
    /// `--columns` (T2609): only these outputs; every one when empty.
    pub columns: Vec<String>,
    /// `--sort` (T2613): the strongest path by this output first.
    pub sort: Option<String>,
    /// `--top` (T2613): only so many of the sorted rows.
    pub top: Option<usize>,
}

/// The table, one row per path.
#[derive(Debug, Clone)]
pub struct Table {
    /// The outputs' names.
    pub columns: Vec<String>,
    /// The rows, their derivatives and bounds in the columns' order.
    pub rows: Vec<TrimmedSensitivity>,
    /// How many of the paths asked for failed, and how many there were
    /// (`top` leaves rows out, not these counts).
    pub failed: usize,
    pub total: usize,
}

/// What was refused, each with its message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The sweep file or its model.
    Sweep(String),
    /// A path, or the tolerance.
    Paths(String),
    /// [`Options::sort`].
    Sort(String),
    /// [`Options::columns`].
    Columns(String),
}

/// The sensitivities of the sweep file at `path`'s base run case to the
/// model paths `paths` ([`base_sensitivities`]). A wrong column name is
/// refused before any solve.
///
/// # Errors
/// [`Refused`].
pub fn table(path: &Path, paths: &[String], o: &Options) -> Result<Table, Refused> {
    let axes = AxisOptions::default();
    // Sorted by a column that need not be printed.
    let arrange = |columns: Vec<String>, rows| {
        let rows = match &o.sort {
            Some(by) => sort_sensitivities(&columns, rows, by, o.top)
                .map_err(|e| Refused::Sort(e.to_string()))?,
            None => rows,
        };
        if o.columns.is_empty() {
            return Ok((columns, rows));
        }
        pick_sensitivity_columns(&columns, rows, &o.columns)
            .map_err(|e| Refused::Columns(e.to_string()))
    };
    // Without paths only the columns.
    if (o.sort.is_some() || !o.columns.is_empty())
        && let Ok((columns, rows)) = base_sensitivities(path, &[], o.tol, axes)
    {
        arrange(columns, rows)?;
    }
    let (columns, rows) = base_sensitivities(path, paths, o.tol, axes).map_err(|e| match e {
        RunSweepError::Sensitivity(_) => Refused::Paths(e.to_string()),
        e => Refused::Sweep(e.to_string()),
    })?;
    let total = rows.len();
    let failed = rows.iter().filter(|r| r.derivatives.is_err()).count();
    let (columns, rows) = arrange(columns, rows)?;
    Ok(Table {
        columns,
        rows,
        failed,
        total,
    })
}

/// `table` as one JSON object (docs/schema/sweep-sensitivities.schema.json);
/// `path` is the sweep file it came from.
#[must_use]
pub fn table_json(path: &Path, table: &Table) -> Value {
    let case = volar_aero::sweep::checked_sweep_file(path).map_or(1, |c| c.0.case.unwrap_or(1));
    // By column name; NaN is null.
    let by_name = |v: &[f64]| -> Map<String, Value> {
        let pairs = table.columns.iter().zip(v);
        pairs.map(|(c, x)| (c.clone(), json!(x))).collect()
    };
    let paths: Vec<Value> = table
        .rows
        .iter()
        .map(|r| {
            let d = r.derivatives.as_ref().ok();
            json!({
                "path": r.path,
                "value": r.value,
                "step": r.step,
                "derivatives": d.map(|d| by_name(d)),
                "bounds": d.map(|_| by_name(&r.error)),
                "relative_error": d.map(|_| r.relative_error),
                "error": r.derivatives.as_ref().err(),
            })
        })
        .collect();
    json!({"case": case, "columns": table.columns, "paths": paths})
}
