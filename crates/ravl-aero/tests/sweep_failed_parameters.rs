//! T1802: `sweep::failed_parameters` gives the failed points of a sweep's
//! CSV as `[[parameter]]` tables (the editor's "Copy as parameters"): for
//! the sweepfile sweep with rows 2 and 5 failed, exactly those points in
//! row order; `""` without a failed row; the same refusals as
//! `rerun_failed_csv` for a CSV that is not this sweep's.

use ravl_aero::exec::AxisOptions;
use ravl_aero::sweep::{RerunError, failed_parameters, run_sweep_file};
use std::path::{Path, PathBuf};

fn folder() -> PathBuf {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/sweepfile");
    let d = std::env::temp_dir().join(format!(
        "ravl-sweep-failed-parameters-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in ["sub.avl", "sub.dat", "sub.run", "sweep.toml"] {
        std::fs::copy(data.join(f), d.join(f)).unwrap();
    }
    d
}

/// `csv` with rows `rows` (from 1) failed: parameters kept, outputs blank,
/// the error column set.
fn broken(csv: &str, rows: &[usize]) -> String {
    let lines: Vec<&str> = csv.lines().collect();
    let width = lines[0].split(',').count();
    let mut out: Vec<String> = lines.iter().map(|l| (*l).to_string()).collect();
    for &r in rows {
        let cells: Vec<&str> = lines[r].split(',').collect();
        out[r] = format!(
            "{},{},{}singular",
            cells[0],
            cells[1],
            ",".repeat(width - 3)
        );
    }
    out.join("\n") + "\n"
}

#[test]
fn the_failed_points_as_parameter_tables() {
    let dir = folder();
    let path = dir.join("sweep.toml");
    let fresh = run_sweep_file(&path, AxisOptions::default(), None).unwrap();
    let rows: Vec<Vec<&str>> = fresh
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect())
        .collect();
    assert_eq!(rows.len(), 6);
    let got = failed_parameters(&path, &broken(&fresh, &[2, 5])).unwrap();
    let want = format!(
        "[[parameter]]\npath = \"alpha\"\nvalues = [{}, {}]\n\n[[parameter]]\npath = \"rudder\"\nvalues = [{}, {}]\n",
        rows[1][0], rows[4][0], rows[1][1], rows[4][1]
    );
    assert_eq!(got, want);
    // The factorial order of tests/data/sweepfile/sweep.toml (alpha outer).
    assert_eq!(
        got,
        "[[parameter]]\npath = \"alpha\"\nvalues = [-2, 4]\n\n[[parameter]]\npath = \"rudder\"\nvalues = [3, 0]\n"
    );
    // Nothing failed: nothing to paste.
    assert_eq!(failed_parameters(&path, &fresh).unwrap(), "");
    // Not this sweep's CSV.
    let other = fresh.replacen("rudder", "elevator", 1);
    assert!(matches!(
        failed_parameters(&path, &other),
        Err(RerunError::Mismatch(_))
    ));
    assert!(matches!(
        failed_parameters(&path, "nothing\n"),
        Err(RerunError::Csv(_))
    ));
    let _ = std::fs::remove_dir_all(&dir);
}
