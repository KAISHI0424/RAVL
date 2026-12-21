//! `ravl sweep FILE.toml` (T801, plan B5c): run a sweep file with
//! `ravl_aero::sweep::run_sweep_file_with` and write its CSV, with
//! progress and a summary on stderr. A RAVL addition.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ravl_aero::exec::AxisOptions;
use ravl_aero::sweep::{SweepSummary, run_sweep_file_with, sweep_summary};

/// Runs `path`. `fast` forces the solve path (`None`: the file's `fast`
/// key); `progress` prints `ravl sweep: N of M points` on stderr after
/// each batch; the CSV goes to `output`, else to the sweep file's `csv`
/// (beside it), else to stdout; an existing file is refused unless
/// `force`. With `parquet` the same table is also written as a Parquet
/// file (T800, [`ravl_cli::sweep_parquet`]), refused like the CSV when it
/// exists. The summary follows on stderr unless `no_summary`. Exit code 1
/// when the sweep is refused or an output can't be written; rows that fail
/// are in the outputs and the summary, not an error.
pub fn run(
    path: &Path,
    fast: Option<bool>,
    progress: bool,
    (output, parquet, force): (Option<&Path>, Option<&Path>, bool),
    no_summary: bool,
    rerun: Option<&Path>,
) -> ExitCode {
    let fail = |msg: String| {
        eprintln!("ravl sweep: {msg}");
        ExitCode::FAILURE
    };
    // The csv key (beside the sweep file) when no --output is given.
    let target: Option<PathBuf> = match output {
        Some(o) => Some(o.to_path_buf()),
        None => std::fs::read(path)
            .ok()
            .and_then(|b| ravl_io::sweep::parse_sweep(&String::from_utf8_lossy(&b)).ok())
            .and_then(|s| s.csv)
            .map(|c| path.parent().unwrap_or(Path::new("")).join(c)),
    };
    for t in target.as_deref().into_iter().chain(parquet) {
        if !force && std::fs::symlink_metadata(t).is_ok() {
            return fail(format!("{} exists; add --force to replace it", t.display()));
        }
    }
    let mut report = |done: usize, total: usize| {
        if progress {
            eprintln!("ravl sweep: {done} of {total} points");
        }
    };
    let text = match rerun {
        // T1787: only the failed rows of a CSV, merged back into it.
        Some(csv) => match rerun_failed(path, csv, fast, &mut report) {
            Ok(t) => t,
            Err(e) => return fail(e),
        },
        None => match run_sweep_file_with(path, AxisOptions::default(), fast, &mut report) {
            Ok(t) => t,
            Err(e) => return fail(e.to_string()),
        },
    };
    if let Some(p) = parquet {
        let bytes = ravl_aero::sweep::read_sweep_file_csv(&text)
            .map_err(|e| format!("the CSV does not read back: {e}"))
            .and_then(|table| ravl_cli::sweep_parquet::to_parquet(&table));
        match bytes {
            Ok(b) => {
                if let Err(e) = std::fs::write(p, b) {
                    return fail(format!("can't write {}: {e}", p.display()));
                }
            }
            Err(e) => return fail(e),
        }
    }
    let written = match &target {
        Some(t) => {
            if let Err(e) = std::fs::write(t, text.as_bytes()) {
                return fail(format!("can't write {}: {e}", t.display()));
            }
            Some(t)
        }
        None => {
            if let Err(e) = std::io::stdout().lock().write_all(text.as_bytes()) {
                return fail(format!("can't write the output: {e}"));
            }
            None
        }
    };
    if !no_summary {
        match sweep_summary(&text) {
            Ok(s) => eprint!("{}", summary_text(&s, written.map(PathBuf::as_path))),
            Err(e) => return fail(format!("the CSV does not read back: {e}")),
        }
    }
    ExitCode::SUCCESS
}

/// `ravl sweep FILE --rerun-failed CSV` (T1787): the CSV's text with its
/// failed rows' lines replaced by a new solve of those points
/// ([`ravl_aero::sweep::run_sweep_file_points`]), every other line as in
/// the file. The CSV must be one the sweep file writes: its parameter
/// columns are the file's parameter paths, its rows its points in order
/// (bit for bit), and the new rows' header equals its header.
fn rerun_failed(
    path: &Path,
    csv: &Path,
    fast: Option<bool>,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<String, String> {
    let text = std::fs::read(csv)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .map_err(|e| format!("can't read {}: {e}", csv.display()))?;
    let table = ravl_aero::sweep::read_sweep_file_csv(&text)
        .map_err(|e| format!("{}: {e}", csv.display()))?;
    let (sweep, ..) = ravl_aero::sweep::checked_sweep_file(path).map_err(|e| e.to_string())?;
    let paths: Vec<&str> = sweep.parameters.iter().map(|p| p.path.as_str()).collect();
    if table.parameters != paths {
        return Err(format!(
            "{}: its parameter columns ({}) are not the sweep file's ({})",
            csv.display(),
            table.parameters.join(", "),
            paths.join(", ")
        ));
    }
    let points = sweep.points();
    if table.rows.len() != points.len() {
        return Err(format!(
            "{}: {} rows, but the sweep file has {} points",
            csv.display(),
            table.rows.len(),
            points.len()
        ));
    }
    let same = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits());
    if let Some(k) = (0..points.len()).find(|&k| !same(&table.rows[k].values, &points[k])) {
        return Err(format!(
            "{}: row {} is not the sweep file's point {}",
            csv.display(),
            k + 1,
            k + 1
        ));
    }
    let failed: Vec<usize> = (0..points.len())
        .filter(|&k| table.rows[k].result.is_err())
        .collect();
    if failed.is_empty() {
        return Ok(text);
    }
    let chosen: Vec<Vec<f64>> = failed.iter().map(|&k| points[k].clone()).collect();
    let new = ravl_aero::sweep::run_sweep_file_points(
        path,
        AxisOptions::default(),
        fast,
        &chosen,
        progress,
    )
    .map_err(|e| e.to_string())?;
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_string).collect();
    let mut fresh = new.split_inclusive('\n');
    let (old_head, new_head) = (lines[0].trim_end(), fresh.next().unwrap_or("").trim_end());
    if old_head != new_head {
        return Err(format!(
            "{}: its header is not the one the sweep file writes now",
            csv.display()
        ));
    }
    for (&k, line) in failed.iter().zip(fresh) {
        // Keep the file's own line end.
        let end = if lines[k + 1].ends_with("\r\n") {
            "\r\n"
        } else if lines[k + 1].ends_with('\n') {
            "\n"
        } else {
            ""
        };
        lines[k + 1] = format!("{}{end}", line.trim_end_matches(['\r', '\n']));
    }
    Ok(lines.concat())
}

/// `ravl sweep --dry-run FILE` (T1767): the checks `ravl sweep` makes
/// before solving ([`ravl_aero::sweep::checked_sweep_file`]), then the
/// points on stdout as CSV (a header of the parameter paths, one row per
/// point, values as Rust prints them) and the files on stderr: `ravl
/// sweep: N points; model M, mass X, run R` (a companion that does not
/// exist: `none`). Nothing is loaded or solved. Exit code 1 when a check
/// fails, with `ravl sweep`'s message. With `json` (T1769) stdout holds
/// one JSON object instead (`parameters`, `points`, `model`, `mass`,
/// `run`; `null` for a companion that does not exist) and stderr nothing.
pub fn dry_run(path: &Path, json: bool) -> ExitCode {
    let (sweep, model, mass, run) = match ravl_aero::sweep::checked_sweep_file(path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("ravl sweep: {e}");
            return ExitCode::FAILURE;
        }
    };
    let exists = |p: &Path| std::fs::read(p).is_ok();
    if json {
        let file = |p: &Path| p.display().to_string();
        let v = serde_json::json!({
            "parameters": sweep.parameters.iter().map(|p| p.path.as_str()).collect::<Vec<_>>(),
            "points": sweep.points(),
            "model": file(&model),
            "mass": exists(&mass).then(|| file(&mass)),
            "run": exists(&run).then(|| file(&run)),
        });
        println!("{v}");
        return ExitCode::SUCCESS;
    }
    let mut out = String::new();
    let header: Vec<&str> = sweep.parameters.iter().map(|p| p.path.as_str()).collect();
    out.push_str(&header.join(","));
    out.push('\n');
    let points = sweep.points();
    for p in &points {
        let row: Vec<String> = p.iter().map(|v| format!("{v}")).collect();
        out.push_str(&row.join(","));
        out.push('\n');
    }
    if let Err(e) = std::io::stdout().lock().write_all(out.as_bytes()) {
        eprintln!("ravl sweep: can't write the output: {e}");
        return ExitCode::FAILURE;
    }
    let shown = |p: &Path| {
        if exists(p) {
            p.display().to_string()
        } else {
            "none".to_string()
        }
    };
    let n = points.len();
    eprintln!(
        "ravl sweep: {n} point{}; model {}, mass {}, run {}",
        if n == 1 { "" } else { "s" },
        model.display(),
        shown(&mass),
        shown(&run)
    );
    ExitCode::SUCCESS
}

/// `ravl sweep --summary CSV` (T1307, T1309): the summary of a CSV a
/// sweep wrote, read with `read_sweep_file_csv`, on stdout: the lines
/// [`summary_text`] gives, or with `json` the `SweepSummary` as one JSON
/// object (rows from 1, `null` for a column without values). Exit code 1
/// when the file can't be read or is not a sweep CSV.
pub fn summary(csv: &Path, json: bool) -> ExitCode {
    let fail = |msg: String| {
        eprintln!("ravl sweep: {msg}");
        ExitCode::FAILURE
    };
    let text = match std::fs::read(csv) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => return fail(format!("can't read {}: {e}", csv.display())),
    };
    let s = match sweep_summary(&text) {
        Ok(s) => s,
        Err(e) => return fail(format!("{}: {e}", csv.display())),
    };
    let out = if json {
        match serde_json::to_string(&s) {
            Ok(j) => j + "\n",
            Err(e) => return fail(format!("can't write the JSON: {e}")),
        }
    } else {
        summary_text(&s, None)
    };
    if let Err(e) = std::io::stdout().lock().write_all(out.as_bytes()) {
        return fail(format!("can't write the output: {e}"));
    }
    ExitCode::SUCCESS
}

/// `ravl sweep --summary CSV --failed` (T1785): the CSV's header line and
/// its failed rows' lines on stdout, each as in the file (line ends
/// included). Exit code 1 as for [`summary`].
pub fn failed_rows(csv: &Path) -> ExitCode {
    let fail = |msg: String| {
        eprintln!("ravl sweep: {msg}");
        ExitCode::FAILURE
    };
    let text = match std::fs::read(csv) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => return fail(format!("can't read {}: {e}", csv.display())),
    };
    let s = match sweep_summary(&text) {
        Ok(s) => s,
        Err(e) => return fail(format!("{}: {e}", csv.display())),
    };
    // Line k of the file (from 0) is row k (from 1; the header is 0).
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut out = String::new();
    out.push_str(lines.first().copied().unwrap_or(""));
    for &r in &s.failed_rows {
        out.push_str(lines.get(r).copied().unwrap_or(""));
    }
    if let Err(e) = std::io::stdout().lock().write_all(out.as_bytes()) {
        return fail(format!("can't write the output: {e}"));
    }
    ExitCode::SUCCESS
}

/// The summary lines: the point counts (and the file written), the failed
/// rows when any failed (T1784), then each
/// output column's least and greatest value with its row (from 1), as
/// `ravl sweep` prints them on stderr.
pub fn summary_text(s: &SweepSummary, written: Option<&Path>) -> String {
    let total = s.solved + s.failed;
    let mut out = format!(
        "ravl sweep: {total} point{}: {} solved, {} failed",
        if total == 1 { "" } else { "s" },
        s.solved,
        s.failed
    );
    if let Some(w) = written {
        out.push_str(&format!("; wrote {}", w.display()));
    }
    out.push('\n');
    // T1775/T1784: which rows failed (the first ten).
    if !s.failed_rows.is_empty() {
        let shown: Vec<String> = s
            .failed_rows
            .iter()
            .take(10)
            .map(|r| r.to_string())
            .collect();
        let more = s.failed_rows.len().saturating_sub(10);
        out.push_str(&format!("  failed rows: {}", shown.join(", ")));
        if more > 0 {
            out.push_str(&format!(" and {more} more"));
        }
        out.push('\n');
    }
    let width = s.columns.iter().map(|c| c.name.len()).max().unwrap_or(0);
    for c in &s.columns {
        let line = match (c.least, c.greatest) {
            (Some((lo, i)), Some((hi, j))) => {
                format!("{lo} (row {i}) to {hi} (row {j})")
            }
            _ => "no values".to_string(),
        };
        out.push_str(&format!("  {:width$}  {line}\n", c.name));
    }
    out
}
