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
/// `force`. The summary follows on stderr unless `no_summary`. Exit code 1 when
/// the sweep is refused or the CSV can't be written; rows that fail are
/// in the CSV and the summary, not an error.
pub fn run(
    path: &Path,
    fast: Option<bool>,
    progress: bool,
    (output, force): (Option<&Path>, bool),
    no_summary: bool,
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
    if let Some(t) = &target
        && !force
        && std::fs::symlink_metadata(t).is_ok()
    {
        return fail(format!("{} exists; add --force to replace it", t.display()));
    }
    let mut report = |done: usize, total: usize| {
        if progress {
            eprintln!("ravl sweep: {done} of {total} points");
        }
    };
    let text = match run_sweep_file_with(path, AxisOptions::default(), fast, &mut report) {
        Ok(t) => t,
        Err(e) => return fail(e.to_string()),
    };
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

/// The summary lines: the point counts (and the file written), then each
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
