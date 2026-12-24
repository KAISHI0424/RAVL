//! VTK legacy PolyData files for ParaView (task T664).
//!
//! AVL has no VTK output; this module is VOLAR's own. A file holds every
//! solid's triangles with shared points ([`crate::obj::shared_vertices`]) and
//! a per-cell `solid_id` (0, 1, ... in solid order) to colour or threshold by:
//!
//! ```text
//! # vtk DataFile Version 3.0
//! VOLAR solids: 0 NAME0, 1 NAME1, ...
//! ASCII
//! DATASET POLYDATA
//! POINTS V double
//! x y z                  (one point per line)
//! POLYGONS T 4T
//! 3 a b c                (0-based point numbers)
//! CELL_DATA T
//! SCALARS solid_id int 1
//! LOOKUP_TABLE default
//! id                     (one per triangle)
//! ```
//!
//! The title line lists the names by id as far as they fit in VTK's 256
//! bytes ([`title`]). Numbers are written in Rust's shortest exponent form,
//! which reads back bit for bit; `-0` is written as `0`. Names and errors
//! follow the STL writer.

use crate::obj::shared_vertices;
use crate::stl::{Solid, StlError};
use std::fmt::Write as _;

/// The most bytes of a VTK legacy title line (the reader keeps 256).
pub const TITLE_ROOM: usize = 255;

/// A number of a VTK legacy file: Rust's shortest exponent form, `-0` as
/// `0`, a missing number as VTK's own writer spells it (`nan`).
#[must_use]
pub fn number(x: f64) -> String {
    if x.is_nan() {
        "nan".to_owned()
    } else {
        format!("{:e}", x + 0.0)
    }
}

/// The title line for solids named `names`: `VOLAR solids: 0 A, 1 B`, as many
/// whole entries as fit in [`TITLE_ROOM`] bytes; when some don't fit, the
/// line ends with `, +K more` for the K left out. `VOLAR solids: none` for no
/// solids.
pub fn title(names: &[&str]) -> String {
    title_after("VOLAR solids: ", names)
}

/// [`title`] with other first words, `head`, which stay whole.
#[must_use]
pub fn title_after(head: &str, names: &[&str]) -> String {
    if names.is_empty() {
        return format!("{head}none");
    }
    let entries: Vec<String> = names
        .iter()
        .enumerate()
        .map(|(i, n)| format!("{i} {n}"))
        .collect();
    let all = format!("{head}{}", entries.join(", "));
    if all.len() <= TITLE_ROOM {
        return all;
    }
    let mut best = format!("{head}+{} more", names.len());
    let mut text = head.to_string();
    for (i, e) in entries.iter().enumerate() {
        if i > 0 {
            text.push_str(", ");
        }
        text.push_str(e);
        let candidate = format!("{text}, +{} more", names.len() - i - 1);
        if candidate.len() > TITLE_ROOM {
            break;
        }
        best = candidate;
    }
    best
}

/// The VTK legacy ASCII text of `solids` (see the module help), lines ended
/// by `\n`.
///
/// # Errors
/// [`StlError::BadName`] for a name that is empty, has a blank or control
/// character, or is not ASCII; [`StlError::NotFinite`] for a NaN or infinite
/// corner (first solid, triangle, vertex and axis).
pub fn write_vtk(solids: &[Solid]) -> Result<String, StlError> {
    let (points, faces) = shared_vertices(solids)?;
    let names: Vec<&str> = solids.iter().map(|s| s.name.as_str()).collect();
    let cells: usize = faces.iter().map(Vec::len).sum();
    let mut out = String::new();
    out.push_str("# vtk DataFile Version 3.0\n");
    let _ = writeln!(out, "{}", title(&names));
    out.push_str("ASCII\nDATASET POLYDATA\n");
    let _ = writeln!(out, "POINTS {} double", points.len());
    for [x, y, z] in &points {
        let _ = writeln!(out, "{x:e} {y:e} {z:e}");
    }
    let _ = writeln!(out, "POLYGONS {cells} {}", 4 * cells);
    for f in &faces {
        for [a, b, c] in f {
            let _ = writeln!(out, "3 {a} {b} {c}");
        }
    }
    let _ = writeln!(out, "CELL_DATA {cells}");
    out.push_str("SCALARS solid_id int 1\nLOOKUP_TABLE default\n");
    for (id, f) in faces.iter().enumerate() {
        for _ in f {
            let _ = writeln!(out, "{id}");
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stl::Triangle;

    fn t(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Triangle {
        Triangle::new(a, b, c)
    }

    #[test]
    fn two_solids_exact_text() {
        let o = [-0.0, 0.0, 0.0];
        let x = [1.0, 0.0, 0.0];
        let y = [0.0, 1.0, 0.0];
        let z = [0.0, 0.0, -2.5e-3];
        let solids = [
            Solid::new("Wing", vec![t(o, x, y), t(x, o, z)]),
            Solid::new("Fuse", vec![t(y, x, z)]),
        ];
        assert_eq!(
            write_vtk(&solids).unwrap(),
            "# vtk DataFile Version 3.0\n\
             VOLAR solids: 0 Wing, 1 Fuse\n\
             ASCII\nDATASET POLYDATA\n\
             POINTS 4 double\n0e0 0e0 0e0\n1e0 0e0 0e0\n0e0 1e0 0e0\n0e0 0e0 -2.5e-3\n\
             POLYGONS 3 12\n3 0 1 2\n3 1 0 3\n3 2 1 3\n\
             CELL_DATA 3\nSCALARS solid_id int 1\nLOOKUP_TABLE default\n0\n0\n1\n"
        );
    }

    #[test]
    fn numbers() {
        let given = [0.1, -0.0, f64::NAN, -f64::NAN, -2.5e300, 5e-324];
        let text = ["1e-1", "0e0", "nan", "nan", "-2.5e300", "5e-324"];
        assert_eq!(given.map(number), text);
    }

    #[test]
    fn empty() {
        assert_eq!(
            write_vtk(&[]).unwrap(),
            "# vtk DataFile Version 3.0\nVOLAR solids: none\nASCII\nDATASET POLYDATA\n\
             POINTS 0 double\nPOLYGONS 0 0\nCELL_DATA 0\n\
             SCALARS solid_id int 1\nLOOKUP_TABLE default\n"
        );
        // An empty solid still takes an id.
        let one = t([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let v = write_vtk(&[Solid::new("e", vec![]), Solid::new("w", vec![one])]).unwrap();
        assert!(v.contains("VOLAR solids: 0 e, 1 w\n"));
        assert!(v.ends_with("LOOKUP_TABLE default\n1\n"));
    }

    #[test]
    fn errors() {
        let ok = t([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert_eq!(
            write_vtk(&[Solid::new("a b", vec![ok])]).unwrap_err(),
            StlError::BadName("a b".into())
        );
        let nan = t([0.0; 3], [f64::NAN, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert_eq!(
            write_vtk(&[Solid::new("a", vec![ok, nan])]).unwrap_err(),
            StlError::NotFinite {
                solid: "a".into(),
                triangle: 1,
                vertex: 1,
                axis: 0
            }
        );
    }

    #[test]
    fn titles() {
        assert_eq!(title(&[]), "VOLAR solids: none");
        assert_eq!(title(&["Wing"]), "VOLAR solids: 0 Wing");
        // "VOLAR solids: " is 14 bytes and "0 " 2 more: a 239-byte name
        // exactly fills 255; 240 bytes does not fit even alone.
        let a = "a".repeat(239);
        assert_eq!(title(&[&a]), format!("VOLAR solids: 0 {a}"));
        assert_eq!(title(&[&a]).len(), TITLE_ROOM);
        let b = "b".repeat(240);
        assert_eq!(title(&[&b]), "VOLAR solids: +1 more");
        // Many names: whole entries and the count of the rest.
        let names: Vec<String> = (0..100).map(|i| format!("solid{i:02}")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let t100 = title(&refs);
        assert!(t100.len() <= TITLE_ROOM, "{t100}");
        // 14 bytes of head, ids 0-9 take 9 bytes and 10-19 take 10, with
        // 19 ", " between: 242 bytes, and ", +80 more" makes 252. Id 20
        // would add 12 bytes: 264.
        let kept: Vec<String> = (0..20).map(|i| format!("{i} solid{i:02}")).collect();
        let want = format!("VOLAR solids: {}, +80 more", kept.join(", "));
        assert_eq!(want.len(), 252);
        assert_eq!(t100, want);
        for n in 0..150 {
            let names: Vec<String> = (0..n).map(|i| "w".repeat(1 + i % 60)).collect();
            let refs: Vec<&str> = names.iter().map(String::as_str).collect();
            assert!(title(&refs).len() <= TITLE_ROOM, "{n}");
        }
    }
}
