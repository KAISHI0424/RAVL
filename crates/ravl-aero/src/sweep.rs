//! Sweep output (improvement plan B5): one CSV row per state of a batch
//! ([`crate::Prepared::solve_batch`]), the inputs then the totals and the
//! Trefftz-plane values, with a reader. RAVL's own format; AVL has none.

use crate::exec::{OperatingPoint, Solution, SolveError};

/// The output columns after the inputs, in order: the totals' CL, CD, CY
/// (stability axes), Cl, Cm, Cn (body axes, `CMTOT`) and the Trefftz
/// plane's CLff, CDff, CYff and span efficiency.
pub const OUTPUTS: [&str; 10] = [
    "CL", "CD", "CY", "Cl", "Cm", "Cn", "CLff", "CDff", "CYff", "e",
];

/// One row of a sweep table.
#[derive(Debug, Clone, PartialEq)]
pub struct SweepRow {
    /// Angle of attack, radians.
    pub alpha: f64,
    /// Sideslip, radians.
    pub beta: f64,
    /// The rotation rate in geometry axes (`WROT`).
    pub wrot: [f64; 3],
    /// The control deflections, degrees.
    pub delcon: Vec<f64>,
    /// [`OUTPUTS`]' values, or the solve's error text (commas written as
    /// semicolons, line breaks as blanks).
    pub result: Result<[f64; 10], String>,
}

/// The header of a table with `n_controls` controls: `alpha,beta,wx,wy,wz`,
/// `d1` to `dN`, [`OUTPUTS`], `error`.
#[must_use]
pub fn header(n_controls: usize) -> String {
    let mut cols: Vec<String> = ["alpha", "beta", "wx", "wy", "wz"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    cols.extend((1..=n_controls).map(|k| format!("d{k}")));
    cols.extend(OUTPUTS.iter().map(|s| (*s).to_string()));
    cols.push("error".to_string());
    cols.join(",")
}

/// The row of one solved (or failed) state.
#[must_use]
pub fn row(point: &OperatingPoint, solution: &Result<Solution, SolveError>) -> SweepRow {
    SweepRow {
        alpha: point.alpha,
        beta: point.beta,
        wrot: [point.wrot.x, point.wrot.y, point.wrot.z],
        delcon: point.delcon.clone(),
        result: match solution {
            Ok(s) => {
                let (t, ff) = (&s.totals.loads, &s.far_field.value);
                Ok([
                    t.cl, t.cd, t.cy, t.cm.x, t.cm.y, t.cm.z, ff.cl, ff.cd, ff.cy, ff.spanef,
                ])
            }
            Err(e) => Err(e.to_string().replace(',', ";").replace(['\n', '\r'], " ")),
        },
    }
}

/// Why a sweep table cannot be written or read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableError {
    /// The states have different numbers of controls (a row, from 0).
    Controls { row: usize },
    /// The first line is not a sweep header.
    Header,
    /// Line `line` (from 1) does not fit the header.
    Line { line: usize },
}

impl std::fmt::Display for TableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Controls { row } => {
                write!(f, "state {row} has another number of controls than state 0")
            }
            Self::Header => write!(f, "the first line is not a sweep table header"),
            Self::Line { line } => write!(f, "line {line} does not fit the header"),
        }
    }
}

impl std::error::Error for TableError {}

/// `rows` as CSV: [`header`], then one line per row, numbers in Rust's
/// shortest form that reads back to the same bits; a failed state leaves
/// the output columns empty and fills `error`. Lines end with `\n`.
///
/// # Errors
/// [`TableError::Controls`] when the rows hold different numbers of
/// controls.
pub fn table_csv(rows: &[SweepRow]) -> Result<String, TableError> {
    use std::fmt::Write;
    let nc = rows.first().map_or(0, |r| r.delcon.len());
    if let Some(row) = rows.iter().position(|r| r.delcon.len() != nc) {
        return Err(TableError::Controls { row });
    }
    let mut out = header(nc);
    out.push('\n');
    for r in rows {
        let mut fields: Vec<String> = [r.alpha, r.beta, r.wrot[0], r.wrot[1], r.wrot[2]]
            .iter()
            .chain(&r.delcon)
            .map(|x| format!("{x:?}"))
            .collect();
        match &r.result {
            Ok(v) => {
                fields.extend(v.iter().map(|x| format!("{x:?}")));
                fields.push(String::new());
            }
            Err(e) => {
                fields.extend(std::iter::repeat_n(String::new(), OUTPUTS.len()));
                fields.push(e.clone());
            }
        }
        let _ = writeln!(out, "{}", fields.join(","));
    }
    Ok(out)
}

/// Reads [`table_csv`]'s text back.
///
/// # Errors
/// [`TableError::Header`] for a first line that is no sweep header,
/// [`TableError::Line`] for a line that does not fit it.
pub fn read_table_csv(text: &str) -> Result<Vec<SweepRow>, TableError> {
    let mut lines = text.lines();
    let first = lines.next().ok_or(TableError::Header)?;
    let ncols = first.split(',').count();
    let nc = ncols
        .checked_sub(5 + OUTPUTS.len() + 1)
        .ok_or(TableError::Header)?;
    if first != header(nc) {
        return Err(TableError::Header);
    }
    let mut out = Vec::new();
    for (k, line) in lines.enumerate() {
        let bad = || TableError::Line { line: k + 2 };
        let f: Vec<&str> = line.split(',').collect();
        if f.len() != ncols {
            return Err(bad());
        }
        let num = |s: &str| s.parse::<f64>().map_err(|_| bad());
        let inputs: Vec<f64> = f[..5 + nc]
            .iter()
            .map(|s| num(s))
            .collect::<Result<_, _>>()?;
        let outs = &f[5 + nc..5 + nc + OUTPUTS.len()];
        let error = f[ncols - 1];
        let result = if error.is_empty() {
            let v: Vec<f64> = outs.iter().map(|s| num(s)).collect::<Result<_, _>>()?;
            Ok(v.try_into().map_err(|_| bad())?)
        } else {
            if outs.iter().any(|s| !s.is_empty()) {
                return Err(bad());
            }
            Err(error.to_string())
        };
        out.push(SweepRow {
            alpha: inputs[0],
            beta: inputs[1],
            wrot: [inputs[2], inputs[3], inputs[4]],
            delcon: inputs[5..].to_vec(),
            result,
        });
    }
    Ok(out)
}
