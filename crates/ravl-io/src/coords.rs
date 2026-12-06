//! Reader for airfoil and body coordinate files (`AFILE`, `BFILE`).
//!
//! Reads files exactly as AVL's `READBL` does (with one element), so RAVL sees the
//! same points:
//!
//! - If the first line contains any character other than `0-9 - + . , E D e d` and
//!   blanks, it is the name; otherwise the file has no name line.
//! - After a name, a line with 4 numbers is an (ignored) grid-domain line.
//! - Coordinates are read as x, y pairs with Fortran list-directed rules: a pair
//!   may span lines, blank lines are skipped, and text after the pair on its line
//!   is ignored.
//! - An `x = 999.0` line ends the element.
//! - Points in clockwise order (negative area) are reversed to counter-clockwise.
//!
//! Lednicer-format files (a line with the upper and lower point counts after the
//! name) are not understood by AVL: it reads the counts as a point. RAVL reads them
//! the same way, so results still match AVL, and reports the format in
//! [`CoordinateFile::format`] so callers can warn.

use crate::lexer::{LexError, fortran_number};

/// AVL's limit on points per airfoil or body file (`IBX`); AVL stops on bigger files.
pub const AVL_MAX_POINTS: usize = 300;

/// How the file is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordFormat {
    /// Coordinates only, no name line.
    Plain,
    /// A name line, then coordinates in one loop (Selig format).
    Selig,
    /// A name line, then upper/lower point counts (Lednicer format). AVL misreads these.
    Lednicer,
}

/// The contents of a coordinate file, as AVL uses them.
#[derive(Debug, Clone, PartialEq)]
pub struct CoordinateFile {
    /// The name line, if any (trailing blanks removed).
    pub name: Option<String>,
    /// x, y points in counter-clockwise order (as AVL leaves them).
    pub points: Vec<[f64; 2]>,
    /// Detected layout.
    pub format: CoordFormat,
    /// `true` if the points were given clockwise and have been reversed.
    pub reversed: bool,
}

impl CoordinateFile {
    /// `true` if AVL would refuse this file for having too many points.
    pub fn exceeds_avl_limit(&self) -> bool {
        self.points.len() > AVL_MAX_POINTS
    }
}

const NUMERIC_CHARS: &str = "0123456789-+.,EDed ";

/// Read a coordinate file's text.
// Ported from AVL 3.52 airutil.f: READBL (one element)
pub fn read_coordinates(text: &str) -> Result<CoordinateFile, LexError> {
    let lines: Vec<&str> = text.lines().collect();
    let err = |line: usize, message: String| LexError {
        line,
        column: 1,
        message,
    };
    let Some(first) = lines.first() else {
        return Err(err(1, "the file is empty".into()));
    };

    // AVL looks at the first 80 characters of the first line.
    let head: String = first.chars().take(80).collect();
    let labeled = head.chars().any(|c| !NUMERIC_CHARS.contains(c));
    let (name, mut start, format) = if labeled {
        let second = lines.get(1).copied().unwrap_or("");
        let fields = getflt4(second).map_err(|m| err(2, m))?;
        let start = if fields.len() >= 4 { 2 } else { 1 };
        let lednicer = fields.len() == 2 && fields.iter().all(|&v| v > 1.5 && v.fract() == 0.0);
        let format = if lednicer {
            CoordFormat::Lednicer
        } else {
            CoordFormat::Selig
        };
        (Some(first.trim_end().to_string()), start, format)
    } else {
        (None, 0, CoordFormat::Plain)
    };

    // List-directed pairs.
    let mut points = Vec::new();
    let mut ended = false;
    loop {
        let mut pair = Vec::with_capacity(2);
        let mut pair_line = start + 1;
        while pair.len() < 2 {
            let Some(line) = lines.get(start) else {
                break;
            };
            pair_line = start + 1;
            start += 1;
            for tok in line.split([' ', '\t', ',']).filter(|t| !t.is_empty()) {
                if pair.len() == 2 {
                    break;
                }
                if tok.starts_with('/') {
                    return Err(err(
                        pair_line,
                        "a '/' in coordinates is not supported".into(),
                    ));
                }
                let v = fortran_number(tok)
                    .ok_or_else(|| err(pair_line, format!("expected a number, found '{tok}'")))?;
                pair.push(v);
            }
        }
        if pair.len() < 2 {
            break; // end of file (a lone value at the end is dropped, as in AVL)
        }
        if ended {
            return Err(err(
                pair_line,
                "points after the 999.0 end marker (multi-element files are not supported by AVL)"
                    .into(),
            ));
        }
        if pair[0] == 999.0 {
            ended = true;
            continue;
        }
        points.push([pair[0], pair[1]]);
    }

    // Shoelace area; clockwise points are reversed.
    let area: f64 = points
        .windows(2)
        .map(|w| {
            let (rx, ry) = (w[1][0] + w[0][0], w[1][1] + w[0][1]);
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            0.25 * (rx * dy - ry * dx)
        })
        .sum();
    let reversed = area < 0.0;
    if reversed {
        points.reverse();
    }

    Ok(CoordinateFile {
        name,
        points,
        format,
        reversed,
    })
}

/// Read a body shape file (`BFILE`): the same format as an airfoil file, giving the
/// body's side view (upper and lower outline, x along the body).
///
/// AVL drops a body whose file can't be read or has 2 points or fewer, so that is
/// an error here.
// Ported from AVL 3.52 ainput.f: INPUT (BFILE: IF(NB.LE.2) 'Body not defined')
pub fn read_body_shape(text: &str) -> Result<CoordinateFile, LexError> {
    let f = read_coordinates(text)?;
    if f.points.len() <= 2 {
        return Err(LexError {
            line: text.lines().count().max(1),
            column: 1,
            message: format!(
                "a body shape needs more than 2 points, found {}",
                f.points.len()
            ),
        });
    }
    Ok(f)
}

/// Read a coordinate file from disk. `name` is taken relative to `dir`, the folder
/// of the `.avl` file, unless it is absolute.
pub fn read_coordinate_file(
    dir: &std::path::Path,
    name: &str,
) -> std::io::Result<Result<CoordinateFile, LexError>> {
    let text = std::fs::read_to_string(dir.join(name))?;
    Ok(read_coordinates(&text))
}

/// AVL's `GETFLT` with `N = 4` on the line after a name: an error if any of the
/// first four fields is not a number.
fn getflt4(line: &str) -> Result<Vec<f64>, String> {
    let mut out = Vec::new();
    for tok in line.split([' ', '\t', ',']).filter(|t| !t.is_empty()) {
        if tok.starts_with('!') || out.len() == 4 {
            break;
        }
        out.push(fortran_number(tok).ok_or_else(|| format!("expected a number, found '{tok}'"))?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SELIG: &str = "TEST FOIL\n 1.0 0.0\n 0.5 0.05\n 0.0 0.0\n 0.5 -0.04\n 1.0 0.0\n";

    #[test]
    fn reads_selig_file() {
        let f = read_coordinates(SELIG).unwrap();
        assert_eq!(f.name.as_deref(), Some("TEST FOIL"));
        assert_eq!(f.format, CoordFormat::Selig);
        assert_eq!(f.points.len(), 5);
        assert_eq!(f.points[1], [0.5, 0.05]);
        assert!(!f.reversed);
    }

    #[test]
    fn reads_plain_file() {
        let f = read_coordinates(" 1.0 0.0\n 0.0 0.0\n 1.0 -0.1\n").unwrap();
        assert_eq!(f.name, None);
        assert_eq!(f.format, CoordFormat::Plain);
        assert_eq!(f.points.len(), 3);
    }

    #[test]
    fn reverses_clockwise_points() {
        let cw = "CW\n 1.0 0.0\n 0.5 -0.04\n 0.0 0.0\n 0.5 0.05\n 1.0 0.0\n";
        let f = read_coordinates(cw).unwrap();
        assert!(f.reversed);
        assert_eq!(f.points[1], [0.5, 0.05]);
    }

    #[test]
    fn pairs_may_span_lines_and_skip_blanks() {
        let f =
            read_coordinates("N\n1.0\n0.0 junk-is-ignored\n\n0.0, 0.0\n0.5 -0.1 7 8\n").unwrap();
        assert_eq!(f.points, [[1.0, 0.0], [0.0, 0.0], [0.5, -0.1]]);
    }

    #[test]
    fn domain_line_is_skipped() {
        let f = read_coordinates("N\n-1 2 -1 1\n1 0\n0 0\n").unwrap();
        assert_eq!(f.points, [[1.0, 0.0], [0.0, 0.0]]);
    }

    #[test]
    fn end_marker_and_multiple_elements() {
        let f = read_coordinates("N\n1 0\n0 0\n999.0 999.0\n").unwrap();
        assert_eq!(f.points.len(), 2);
        let e = read_coordinates("N\n1 0\n0 0\n999 999\n1 0\n").unwrap_err();
        assert_eq!(e.line, 5);
    }

    #[test]
    fn lednicer_is_detected_and_read_like_avl() {
        let f =
            read_coordinates("NACA X\n3. 3.\n\n0 0\n0.5 0.1\n1 0\n\n0 0\n0.5 -0.1\n1 0\n").unwrap();
        assert_eq!(f.format, CoordFormat::Lednicer);
        // AVL takes the counts line as a point.
        assert!(f.points.contains(&[3.0, 3.0]));
    }

    #[test]
    fn name_detection_uses_avl_characters() {
        // "DEE" only has characters AVL counts as numeric, so it's not a name,
        // and reading it as a number then fails, as in AVL.
        assert!(read_coordinates("DEE\n1 0\n").is_err());
        assert!(read_coordinates("").is_err());
    }

    #[test]
    fn bad_number_reports_line() {
        let e = read_coordinates("N\n1 0\nx 0\n").unwrap_err();
        assert_eq!(e.line, 3);
    }

    fn sample(name: &str) -> String {
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../reference/avl-3.52/runs")
                .join(name),
        )
        .unwrap()
    }

    #[test]
    fn reads_sample_airfoils() {
        let f = read_coordinates(&sample("sd7037.dat")).unwrap();
        assert_eq!(f.name.as_deref(), Some("SD7037"));
        assert_eq!(f.format, CoordFormat::Selig);
        assert!(f.points.len() > 50);
        let f = read_coordinates(&sample("d8f0c.dat")).unwrap();
        assert_eq!(f.format, CoordFormat::Plain);
    }

    #[test]
    fn reads_sample_body_files() {
        let bd = read_body_shape(&sample("fuseBD.dat")).unwrap();
        assert_eq!(bd.name.as_deref(), Some("BubbleDancer fuselage"));
        assert_eq!(bd.points[0], [24.168_69, 0.388_517]);
        assert!(bd.points.len() > 20);
        let supra = read_body_shape(&sample("fuseSupra.dat")).unwrap();
        assert_eq!(supra.name.as_deref(), Some("_F3J Fuse"));
        assert!(supra.points.len() > 20);
        // Points are counter-clockwise after reading, as AVL leaves them.
        for f in [&bd, &supra] {
            let area: f64 = f
                .points
                .windows(2)
                .map(|w| {
                    (w[1][0] + w[0][0]) * (w[1][1] - w[0][1])
                        - (w[1][1] + w[0][1]) * (w[1][0] - w[0][0])
                })
                .sum();
            assert!(area >= 0.0);
        }
    }

    #[test]
    fn body_needs_more_than_two_points() {
        assert!(read_body_shape("B\n1 0\n0 0\n").is_err());
        assert!(read_body_shape("B\n1 0\n0 0.1\n0 -0.1\n").is_ok());
    }

    #[test]
    fn reads_files_relative_to_the_avl_folder() {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/avl-3.52/runs");
        let f = read_coordinate_file(&dir, "sd7037.dat").unwrap().unwrap();
        assert_eq!(f.name.as_deref(), Some("SD7037"));
        assert!(read_coordinate_file(&dir, "no-such-file.dat").is_err());
    }

    #[test]
    fn reads_every_sample_airfoil_file() {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/avl-3.52/runs");
        let mut n = 0;
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            // w04.dat and w10.dat are wing data tables, not coordinate files.
            if !name.ends_with(".dat") || name == "w04.dat" || name == "w10.dat" {
                continue;
            }
            let f = read_coordinates(&std::fs::read_to_string(&p).unwrap())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(f.points.len() > 10, "{name}");
            assert!(!f.exceeds_avl_limit(), "{name}");
            assert_ne!(f.format, CoordFormat::Lednicer, "{name}");
            n += 1;
        }
        assert_eq!(n, 35);
    }
}
