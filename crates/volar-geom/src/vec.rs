//! The 3D vector type and AVL's axis conventions.
//!
//! VOLAR uses [`glam::DVec3`] (as [`Vec3`]): `f64` components, `Copy`, with the
//! usual operators and `dot`, `cross`, `length` methods. Its `cross` and `dot`
//! do the same multiplications and additions in the same order as AVL's `CROSS`
//! and `DOT`, so results are bit-for-bit identical (tested against the Fortran).
//!
//! # Axes
//!
//! Geometry uses AVL's body axes, the axes of the `.avl` file:
//!
//! - **x** points aft (from nose to tail),
//! - **y** points right (out along the right wing),
//! - **z** points up.
//!
//! This is a right-handed system. It differs from the usual flight-mechanics body
//! axes (x forward, z down) by a 180° rotation about y. AVL's stability-axis and
//! body-axis outputs keep AVL's own sign conventions; VOLAR follows them exactly
//! where they are computed.

pub use glam::DVec3 as Vec3;

/// Unit vector along +x: aft.
pub const AFT: Vec3 = Vec3::X;
/// Unit vector along +y: right.
pub const RIGHT: Vec3 = Vec3::Y;
/// Unit vector along +z: up.
pub const UP: Vec3 = Vec3::Z;

/// Mirror a point in the plane `y = y_dup`, as AVL's `YDUPLICATE` does: the
/// image of `(x, y, z)` is `(x, 2 y_dup - y, z)`.
// Ported from AVL 3.52 amake.f: SDUPL (point mirroring, `-Y + YOFF`)
pub fn mirror_y(p: Vec3, y_dup: f64) -> Vec3 {
    let y_off = 2.0 * y_dup;
    Vec3::new(p.x, -p.y + y_off, p.z)
}

/// Mirror a direction (such as a normal vector or hinge axis) in a plane of
/// constant y: only its y component changes sign.
pub fn mirror_y_dir(d: Vec3) -> Vec3 {
    Vec3::new(d.x, -d.y, d.z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use volar_testdata::probe_rows;

    fn same_bits(a: f64, b: f64) -> bool {
        a.to_bits() == b.to_bits()
    }

    #[test]
    fn axes_are_right_handed() {
        assert_eq!(AFT.cross(RIGHT), UP);
        assert_eq!(RIGHT.cross(UP), AFT);
        assert_eq!(UP.cross(AFT), RIGHT);
    }

    /// `cross` and `dot` match AVL's CROSS and DOT bit for bit on every probe row,
    /// including signed zeros, parallel vectors and magnitudes from 1e-150 to 1e150.
    #[test]
    fn cross_and_dot_match_avl_exactly() {
        let rows = probe_rows("cross_dot").unwrap();
        assert_eq!(rows.len(), 78);
        for (i, r) in rows.iter().enumerate() {
            let u = Vec3::new(r[0], r[1], r[2]);
            let v = Vec3::new(r[3], r[4], r[5]);
            let w = u.cross(v);
            for (k, (got, want)) in w.to_array().iter().zip(&r[6..9]).enumerate() {
                assert!(
                    same_bits(*got, *want),
                    "row {i}, W({}): {got:e} vs {want:e}",
                    k + 1
                );
            }
            let d = u.dot(v);
            assert!(same_bits(d, r[9]), "row {i}, DOT: {d:e} vs {:e}", r[9]);
        }
    }

    #[test]
    fn mirror_y_reflects_in_the_duplicate_plane() {
        let p = Vec3::new(1.0, 2.5, -3.0);
        assert_eq!(mirror_y(p, 0.0), Vec3::new(1.0, -2.5, -3.0));
        assert_eq!(mirror_y(p, 1.0), Vec3::new(1.0, -0.5, -3.0));
        // Mirroring twice gives the point back (exactly, for these values).
        assert_eq!(mirror_y(mirror_y(p, 1.0), 1.0), p);
        // A point on the plane stays put.
        assert_eq!(mirror_y(Vec3::new(4.0, 0.75, 5.0), 0.75).y, 0.75);
    }

    #[test]
    fn mirror_y_uses_avls_arithmetic() {
        // AVL computes YOFF = 2*YDUPL, then -Y + YOFF.
        for (y, yd) in [(0.1, 0.3), (1e-17, 0.7), (-3.3, 1.1)] {
            let got = mirror_y(Vec3::new(0.0, y, 0.0), yd).y;
            assert!(same_bits(got, -y + 2.0 * yd));
        }
    }

    #[test]
    fn mirrored_directions_flip_only_y() {
        let n = Vec3::new(0.1, 0.2, 0.97);
        assert_eq!(mirror_y_dir(n), Vec3::new(0.1, -0.2, 0.97));
        assert_eq!(mirror_y_dir(mirror_y_dir(n)), n);
        // Mirroring a direction keeps its length.
        assert_eq!(mirror_y_dir(n).length(), n.length());
    }
}
