//! Which bodies AVL 3.52 keeps once their `BFILE` shape files are read.
//!
//! In AVL's `INPUT`, a `BFILE` line reads its file with `READBL` and then
//! checks the point count `NB`. With 2 points or fewer, AVL prints
//! "Error reading body from ..." and drops the whole body (`NBODY - 1`,
//! `IBODY = 0`). The body is gone: later lines of its block are misplaced, so
//! a second `BFILE` can't bring it back, and an earlier good `BFILE` doesn't
//! save it either.
//!
//! When the file can't be opened or a coordinate can't be read, `READBL`
//! leaves `NB` as it was, so AVL tests the point count of whatever it read
//! before: the last airfoil or body file, or an inline `AIRFOIL`, or nothing
//! (then a leftover stack value). If that count is above 2, AVL keeps the body
//! and builds it from the points still in its buffer, which belong to an
//! earlier file. VOLAR drops the body in these cases too, deliberately: the
//! shape AVL builds is not the one the file asked for. The scenario files in
//! `tests/data/avl-quirks/bfile/` record both behaviours.
//!
//! [`super::parse_avl_reading`] reads each `BFILE` when its line comes and
//! drops the body at once, so the lines after it are misplaced, as in AVL.
//! [`body_shapes`] gives the same verdicts for a file parsed without reading
//! its body files.
//!
//! A body with no usable `BFILE` line (none at all, or only lines with bad
//! quotes) is still built by AVL, with zero length, and the run's forces come
//! out NaN. VOLAR keeps such a body as [`BodyShape::Missing`] so the body list
//! matches AVL's; building geometry from it is up to the caller.

use std::path::Path;

use super::model::{AvlFile, Body, BodyFile};
use crate::Warning;
use crate::coords::{CoordinateFile, read_body_shape};

/// What AVL 3.52 makes of one body of a `.avl` file.
#[derive(Debug, Clone, PartialEq)]
pub enum BodyShape {
    /// AVL builds the body from this shape, read from the last `BFILE` file.
    Shape(CoordinateFile),
    /// The body has no usable `BFILE` line. AVL builds it anyway, with zero
    /// length (its forces come out NaN).
    Missing,
    /// AVL drops the body. The warning names the `BFILE` line and the reason.
    Dropped(Warning),
}

impl BodyShape {
    /// Whether AVL keeps the body (it counts in `NBODY`).
    pub fn is_kept(&self) -> bool {
        !matches!(self, BodyShape::Dropped(_))
    }
}

/// Read every body's `BFILE` files and decide, as AVL 3.52 does, which bodies
/// are kept. `read` returns a file's text, or an error message if it can't be
/// read; names are passed exactly as written in the `.avl` file.
///
/// The result has one entry per body of `file`, in order.
// Ported from AVL 3.52 ainput.f: INPUT (BFILE: CALL READBL; IF(NB.LE.2) NBODY = NBODY - 1)
pub fn body_shapes(
    file: &AvlFile,
    mut read: impl FnMut(&str) -> Result<String, String>,
) -> Vec<BodyShape> {
    file.bodies
        .iter()
        .map(|body| {
            let mut shape = BodyShape::Missing;
            for f in &body.files {
                match check_body_file(body, f, &mut read) {
                    Ok(c) => shape = BodyShape::Shape(c),
                    Err(u) => return BodyShape::Dropped(u.warning),
                }
            }
            shape
        })
        .collect()
}

/// A shape file AVL can't use: VOLAR's warning, and what READBL says about
/// the file (nothing when it is read but has too few points).
pub(super) struct Unusable {
    pub(super) warning: Warning,
    /// `OPEN` or `READ`, for READBL's ` File OPEN error:` message.
    pub(super) readbl: Option<&'static str>,
}

/// Read one `BFILE` file of `body`: its shape, or the warning for dropping
/// the body.
pub(super) fn check_body_file(
    body: &Body,
    f: &BodyFile,
    read: &mut dyn FnMut(&str) -> Result<String, String>,
) -> Result<CoordinateFile, Unusable> {
    let (problem, readbl) = match read(&f.path) {
        Err(e) => (format!("can't read {}: {e}", f.path), Some("OPEN")),
        Ok(text) => match read_body_shape(&text) {
            Ok(c) => return Ok(c),
            Err(e) => (
                format!("{}: {e}", f.path),
                crate::coords::is_file_read_error(&e).then_some("READ"),
            ),
        },
    };
    Err(Unusable {
        warning: Warning {
            line: f.line,
            message: format!(
                "body \"{}\" dropped, as AVL 3.52 drops it: {problem}",
                body.name
            ),
        },
        readbl,
    })
}

/// [`body_shapes`] reading the files from disk, relative to `dir` (the folder
/// of the `.avl` file) unless a name is absolute.
pub fn read_body_shapes(file: &AvlFile, dir: &Path) -> Vec<BodyShape> {
    body_shapes(file, |name| crate::text::read_shape_file(dir, name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::avl::parse_avl;

    const HEAD: &str = "T\n0\n0 0 0\n1 1 1\n0 0 0\n";
    const POD: &str = "Pod\n4 0\n2 0.3\n0 0\n2 -0.3\n4 0\n";

    fn shapes(bodies: &str) -> Vec<BodyShape> {
        let f = parse_avl(&format!("{HEAD}{bodies}")).unwrap();
        body_shapes(&f, |name| match name {
            "pod.dat" => Ok(POD.to_string()),
            "two.dat" => Ok("Two\n1 0\n0 0\n".to_string()),
            _ => Err("not found".to_string()),
        })
    }

    #[test]
    fn keeps_good_and_drops_bad_bodies() {
        let s = shapes(
            "BODY\nA\n4 1\nBFILE\npod.dat\nBODY\nB\n4 1\nBFILE\ntwo.dat\n\
             BODY\nC\n4 1\nBFILE\nnone.dat\nBODY\nD\n4 1\n",
        );
        assert_eq!(s.len(), 4);
        match &s[0] {
            BodyShape::Shape(c) => assert_eq!(c.points.len(), 5),
            other => panic!("{other:?}"),
        }
        let BodyShape::Dropped(w) = &s[1] else {
            panic!("{:?}", s[1])
        };
        assert_eq!(w.line, 15);
        assert_eq!(
            w.message,
            "body \"B\" dropped, as AVL 3.52 drops it: two.dat: \
             line 3, column 1: a body shape needs more than 2 points, found 2"
        );
        let BodyShape::Dropped(w) = &s[2] else {
            panic!("{:?}", s[2])
        };
        assert_eq!(w.line, 20);
        assert_eq!(
            w.message,
            "body \"C\" dropped, as AVL 3.52 drops it: can't read none.dat: not found"
        );
        assert_eq!(s[3], BodyShape::Missing);
        let kept: Vec<bool> = s.iter().map(BodyShape::is_kept).collect();
        assert_eq!(kept, [true, false, false, true]);
    }

    #[test]
    fn any_bad_bfile_drops_the_body() {
        for order in ["two.dat\nBFILE\npod.dat", "pod.dat\nBFILE\ntwo.dat"] {
            let s = shapes(&format!("BODY\nA\n4 1\nBFILE\n{order}\n"));
            assert!(!s[0].is_kept(), "{order}");
        }
        // Bad quotes: AVL skips the line, the body keeps its shape.
        let s = shapes("BODY\nA\n4 1\nBFILE\npod.dat\nBFILE\n\"x.dat\n");
        assert!(matches!(&s[0], BodyShape::Shape(_)));
    }

    #[test]
    fn parse_avl_reading_drops_at_once() {
        let src = format!(
            "{HEAD}BODY\nA\n4 1\nBFILE\ntwo.dat\nTRANSLATE\n0 0 0\nBFILE\npod.dat\n\
             BODY\nB\n4 1\nYDUPLICATE\n0\nBFILE\npod.dat\nSURFACE\nW\n4 1\n\
             SECTION\n0 0 0 1 0\nSECTION\n0 1 0 1 0\n"
        );
        let mut asked = Vec::new();
        let f = crate::avl::parse_avl_reading(&src, |name| {
            asked.push(name.to_string());
            match name {
                "pod.dat" => Ok(POD.to_string()),
                _ => Ok("Two\n1 0\n0 0\n".to_string()),
            }
        })
        .unwrap();
        // The second BFILE of A is misplaced, so it is never read.
        assert_eq!(asked, ["two.dat", "pod.dat"]);
        let names: Vec<&str> = f.bodies.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["B"]);
        assert_eq!(f.bodies[0].y_duplicate, Some(0.0));
        let w: Vec<(usize, &str)> = f
            .warnings
            .iter()
            .map(|w| (w.line, w.message.as_str()))
            .collect();
        assert_eq!(
            w,
            [
                (
                    10,
                    "body \"A\" dropped, as AVL 3.52 drops it: two.dat: \
                     line 3, column 1: a body shape needs more than 2 points, found 2"
                ),
                (
                    11,
                    "misplaced line 'TRANSLATE': no active surface or body for translation"
                ),
                (12, "line ignored: 0 0 0"),
                (13, "misplaced line 'BFILE': no active body for this shape"),
                (14, "line ignored: pod.dat"),
            ]
        );
        // Without reading the files, A is kept with both files. B lies on
        // the plane but is closed by SURFACE, where AVL doesn't check that.
        let plain = crate::avl::parse_avl(&src).unwrap();
        assert_eq!(plain.bodies.len(), 2);
        assert_eq!(plain.bodies[0].files.len(), 2);
    }
}
