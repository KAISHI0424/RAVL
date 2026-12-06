//! Outputs of the Fortran probe programs (`tools/probes/`), which call single AVL
//! routines and print their results with 17 significant digits.

use std::fs;
use std::path::PathBuf;

use crate::{DataError, workspace_root};

/// Folder with the committed probe outputs, `tests/data/probes/`.
pub fn probes_dir() -> PathBuf {
    workspace_root().join("tests").join("data").join("probes")
}

/// The rows of probe output `<name>.txt`: one `Vec` of numbers per line, with `#`
/// comment lines skipped. Integers (such as array sizes) come back as `f64` too.
///
/// The probes print 17 significant digits, so every value is the exact `f64` the
/// Fortran computed.
pub fn probe_rows(name: &str) -> Result<Vec<Vec<f64>>, DataError> {
    let path = probes_dir().join(format!("{name}.txt"));
    let text =
        fs::read_to_string(&path).map_err(|e| DataError(format!("{}: {e}", path.display())))?;
    parse_probe(&text).map_err(|e| DataError(format!("{}: {e}", path.display())))
}

/// The raw text of probe output `<name>.txt`, for probes whose Fortran routines
/// also print messages (such as SINVRT's "inversion failed").
pub fn probe_text(name: &str) -> Result<String, DataError> {
    let path = probes_dir().join(format!("{name}.txt"));
    fs::read_to_string(&path).map_err(|e| DataError(format!("{}: {e}", path.display())))
}

/// Parse probe output text (see [`probe_rows`]).
pub fn parse_probe(text: &str) -> Result<Vec<Vec<f64>>, String> {
    let mut rows = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let row = line
            .split_whitespace()
            .map(|t| {
                t.parse::<f64>()
                    .map_err(|_| format!("line {}: '{t}' is not a number", i + 1))
            })
            .collect::<Result<Vec<f64>, String>>()?;
        rows.push(row);
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rows_and_skips_comments() {
        let text = "# header\n   2  2.5000000000000000E-001 -1.0E+000\n\n# more\n3 0.0\n";
        assert_eq!(
            parse_probe(text).unwrap(),
            [vec![2.0, 0.25, -1.0], vec![3.0, 0.0]]
        );
    }

    #[test]
    fn seventeen_digits_give_the_exact_double() {
        // 0.1 printed by gfortran's ES25.16E3 reads back to the same f64.
        let rows = parse_probe("1.0000000000000001E-001\n").unwrap();
        assert_eq!(rows[0][0].to_bits(), 0.1f64.to_bits());
    }

    #[test]
    fn bad_numbers_are_errors() {
        let err = parse_probe("1.0 x\n").unwrap_err();
        assert!(err.contains("line 1") && err.contains("'x'"), "{err}");
    }

    #[test]
    fn missing_probe_is_an_error() {
        assert!(probe_rows("no-such-probe").is_err());
    }

    /// The SPACER probe covers every N and PSPACE it was written for, and its
    /// in-range rows look like spacings: start at 0, end at 1, never decrease.
    #[test]
    fn spacer_probe_is_complete_and_sane() {
        let rows = probe_rows("spacer").unwrap();
        assert_eq!(rows.len(), 6 * 21);
        for row in &rows {
            let n = row[0] as usize;
            let p = row[1];
            assert_eq!(row.len(), n + 2, "N = {n}, PSPACE = {p}");
            let x = &row[2..];
            assert_eq!(x[0], 0.0);
            if p.abs() <= 3.0 {
                assert!((x[n - 1] - 1.0).abs() < 1e-9, "N = {n}, PSPACE = {p}");
                assert!(x.windows(2).all(|w| w[1] >= w[0]), "N = {n}, PSPACE = {p}");
            }
        }
    }
}
