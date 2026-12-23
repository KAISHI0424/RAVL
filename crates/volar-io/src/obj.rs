//! Wavefront OBJ triangle files (task T663).
//!
//! AVL has no OBJ output; this module is VOLAR's own. OBJ suits viewers and
//! mesh tools that want shared vertices (Blender, MeshLab) rather than STL's
//! three corners per triangle. A file holds:
//!
//! ```text
//! # VOLAR OBJ: S solids, V vertices, T triangles
//! v x y z          (every distinct corner once, in first-use order)
//! ...
//! g NAME           (one group per solid, in order)
//! f a b c          (1-based vertex numbers, counter-clockwise from outside)
//! ...
//! ```
//!
//! Corners are shared when their coordinates are equal numbers: `-0` is
//! written as `0`, so that a mesh tool sees one corner where a watertight
//! check (`volar_geom::watertight::check` keys the same way) sees one.
//! Apart from that sign, a read-back gives every triangle bit for bit. Numbers
//! are written in Rust's shortest exponent form, as in ASCII STL
//! ([`crate::stl::write_ascii`]). Names follow the STL rules (printable ASCII
//! without blanks), and the errors are the STL ones.

use crate::stl::{Solid, StlError, write_ascii};
use std::collections::HashMap;
use std::fmt::Write as _;

/// Every distinct corner of `solids` once, in first-use order, and each
/// solid's triangles as 0-based numbers into that list. Corners are equal
/// when their coordinates are equal numbers (`-0` is returned as `0`). Used
/// by the OBJ and VTK writers.
///
/// # Errors
/// As [`write_obj`]: the STL writer's name and finiteness checks, solid by
/// solid.
#[allow(clippy::type_complexity)]
pub fn shared_vertices(
    solids: &[Solid],
) -> Result<(Vec<[f64; 3]>, Vec<Vec<[usize; 3]>>), StlError> {
    // The STL writer's checks, solid by solid, in the same order.
    for s in solids {
        write_ascii(&[Solid::new(s.name.clone(), Vec::new())])?;
        for (t, tri) in s.triangles.iter().enumerate() {
            for (v, p) in tri.vertices.iter().enumerate() {
                if let Some(axis) = p.iter().position(|x| !x.is_finite()) {
                    return Err(StlError::NotFinite {
                        solid: s.name.clone(),
                        triangle: t,
                        vertex: v,
                        axis,
                    });
                }
            }
        }
    }
    let mut index: HashMap<[u64; 3], usize> = HashMap::new();
    let mut vertices: Vec<[f64; 3]> = Vec::new();
    let mut faces: Vec<Vec<[usize; 3]>> = Vec::with_capacity(solids.len());
    for s in solids {
        let mut f = Vec::with_capacity(s.triangles.len());
        for tri in &s.triangles {
            f.push(tri.vertices.map(|p| {
                // `x + 0.0` turns -0 into +0 and leaves every other number.
                let p = p.map(|x| x + 0.0);
                *index.entry(p.map(f64::to_bits)).or_insert_with(|| {
                    vertices.push(p);
                    vertices.len() - 1
                })
            }));
        }
        faces.push(f);
    }
    Ok((vertices, faces))
}

/// The OBJ text of `solids` (see the module help), lines ended by `\n`.
///
/// # Errors
/// [`StlError::BadName`] for a name that is empty, has a blank or control
/// character, or is not ASCII; [`StlError::NotFinite`] for a NaN or infinite
/// corner (first solid, triangle, vertex and axis).
pub fn write_obj(solids: &[Solid]) -> Result<String, StlError> {
    let (vertices, faces) = shared_vertices(solids)?;
    let triangles: usize = faces.iter().map(Vec::len).sum();
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# VOLAR OBJ: {} solids, {} vertices, {triangles} triangles",
        solids.len(),
        vertices.len()
    );
    for [x, y, z] in &vertices {
        let _ = writeln!(out, "v {x:e} {y:e} {z:e}");
    }
    for (s, f) in solids.iter().zip(&faces) {
        let _ = writeln!(out, "g {}", s.name);
        for [a, b, c] in f {
            let _ = writeln!(out, "f {} {} {}", a + 1, b + 1, c + 1);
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
    fn two_groups_share_corners() {
        let o = [0.0, 0.0, 0.0];
        let x = [1.0, 0.0, 0.0];
        let y = [0.0, 1.0, 0.0];
        let z = [0.0, 0.0, -2.5e-3];
        let solids = [
            Solid::new("Wing", vec![t(o, x, y), t(x, o, z)]),
            Solid::new("Wing_YDUP", vec![t(y, x, z)]),
        ];
        assert_eq!(
            write_obj(&solids).unwrap(),
            "# VOLAR OBJ: 2 solids, 4 vertices, 3 triangles\n\
             v 0e0 0e0 0e0\nv 1e0 0e0 0e0\nv 0e0 1e0 0e0\nv 0e0 0e0 -2.5e-3\n\
             g Wing\nf 1 2 3\nf 2 1 4\ng Wing_YDUP\nf 3 2 4\n"
        );
    }

    #[test]
    fn negative_zero_is_zero() {
        let solids = [Solid::new(
            "s",
            vec![
                t([-0.0, 0.0, -0.0], [1.0, 0.0, 0.0], [0.0, -1e-300, 0.0]),
                t([0.0, -0.0, 0.0], [1.0, -0.0, 0.0], [5e-324, 0.0, 0.0]),
            ],
        )];
        assert_eq!(
            write_obj(&solids).unwrap(),
            "# VOLAR OBJ: 1 solids, 4 vertices, 2 triangles\n\
             v 0e0 0e0 0e0\nv 1e0 0e0 0e0\nv 0e0 -1e-300 0e0\nv 5e-324 0e0 0e0\n\
             g s\nf 1 2 3\nf 1 2 4\n"
        );
    }

    #[test]
    fn empty_and_errors() {
        assert_eq!(
            write_obj(&[]).unwrap(),
            "# VOLAR OBJ: 0 solids, 0 vertices, 0 triangles\n"
        );
        assert_eq!(
            write_obj(&[Solid::new("e", vec![])]).unwrap(),
            "# VOLAR OBJ: 1 solids, 0 vertices, 0 triangles\ng e\n"
        );
        let ok = t([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        for bad in ["", "a b", "tab\there", "é", "nl\n"] {
            assert_eq!(
                write_obj(&[Solid::new(bad, vec![ok])]).unwrap_err(),
                StlError::BadName(bad.into())
            );
        }
        // The first bad item wins, in solid order: a bad name after a NaN.
        let nan = t([0.0; 3], [1.0, 0.0, 0.0], [0.0, f64::NAN, 0.0]);
        assert_eq!(
            write_obj(&[Solid::new("a", vec![ok, nan]), Solid::new("b c", vec![])]).unwrap_err(),
            StlError::NotFinite {
                solid: "a".into(),
                triangle: 1,
                vertex: 2,
                axis: 1
            }
        );
        let inf = t([0.0; 3], [1.0, 0.0, f64::NEG_INFINITY], [0.0, 1.0, 0.0]);
        assert_eq!(
            write_obj(&[Solid::new("a", vec![ok]), Solid::new("b", vec![inf])]).unwrap_err(),
            StlError::NotFinite {
                solid: "b".into(),
                triangle: 0,
                vertex: 1,
                axis: 2
            }
        );
        // Bigger than f32 is fine (OBJ text keeps f64).
        assert!(write_obj(&[Solid::new("big", vec![t([1e300; 3], [0.0; 3], [1.0; 3])])]).is_ok());
    }
}
