//! T824: a size guard on the generated reference dumps. Every
//! `reference/outputs/*/solver.txt` and `geom.txt` stays under 8 MB, and
//! their summed sizes are pinned, so a dump change that grows the
//! repository fails here and has to be looked at (and the pins updated in
//! the same pull request).
//!
//! Sizes count bytes without carriage returns, so a checkout that turns
//! line ends into CRLF (Windows) gives the same numbers.

use std::path::{Path, PathBuf};

/// The largest a single dump may be, in bytes (LF line ends).
const LIMIT: u64 = 8 * 1024 * 1024;

/// The summed sizes (bytes, LF line ends) and counts of the dumps.
const PINNED_SOLVER: (usize, u64) = (50, 78_274_123);
const PINNED_GEOM: (usize, u64) = (55, 19_784_949);

/// The size of a text file without its carriage returns.
fn lf_size(path: &Path) -> u64 {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    bytes.iter().filter(|&&b| b != b'\r').count() as u64
}

/// The file's size, or an error naming it when it passes [`LIMIT`].
fn checked_size(path: &Path) -> Result<u64, String> {
    let n = lf_size(path);
    if n >= LIMIT {
        Err(format!(
            "{}: {n} bytes, the limit is {LIMIT}",
            path.display()
        ))
    } else {
        Ok(n)
    }
}

/// Every `reference/outputs/<case>/<name>` that exists, sorted.
fn dumps(name: &str) -> Vec<PathBuf> {
    let dir = volar_testdata::outputs_dir();
    let mut out: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path().join(name))
        .filter(|p| p.is_file())
        .collect();
    out.sort();
    out
}

fn total(name: &str) -> (usize, u64) {
    let files = dumps(name);
    let mut sum = 0;
    for f in &files {
        sum += checked_size(f).unwrap_or_else(|e| panic!("{e}"));
    }
    (files.len(), sum)
}

#[test]
fn solver_dumps_stay_small_and_their_size_is_pinned() {
    assert_eq!(total("solver.txt"), PINNED_SOLVER);
}

#[test]
fn geometry_dumps_stay_small_and_their_size_is_pinned() {
    assert_eq!(total("geom.txt"), PINNED_GEOM);
}

#[test]
fn a_file_over_the_limit_is_refused_and_crlf_does_not_count() {
    let dir = std::env::temp_dir().join(format!("volar-sizes-{}", volar_testdata::test_id()));
    std::fs::create_dir_all(&dir).unwrap();
    // A copy of the largest solver dump padded past the limit.
    let largest = dumps("solver.txt")
        .into_iter()
        .max_by_key(|p| lf_size(p))
        .unwrap();
    let mut bytes = std::fs::read(&largest).unwrap();
    let base = lf_size(&largest);
    assert!(base < LIMIT);
    bytes.resize(bytes.len() + (LIMIT - base) as usize, b'#');
    let padded = dir.join("padded.txt");
    std::fs::write(&padded, &bytes).unwrap();
    assert_eq!(
        checked_size(&padded),
        Err(format!(
            "{}: {LIMIT} bytes, the limit is {LIMIT}",
            padded.display()
        ))
    );
    // One byte less passes.
    bytes.pop();
    std::fs::write(&padded, &bytes).unwrap();
    assert_eq!(checked_size(&padded), Ok(LIMIT - 1));
    // CRLF line ends count as LF.
    let crlf = dir.join("crlf.txt");
    std::fs::write(&crlf, b"a\r\nbc\r\n").unwrap();
    assert_eq!(lf_size(&crlf), 5);
    std::fs::remove_dir_all(&dir).unwrap();
}
