//! Lofting a wing surface into a closed triangle mesh, for STL export
//! (tasks T601-T604, split from T125).
//!
//! Each section's airfoil ([`SectionShape`], chord fractions in the
//! section's `(x, z)` plane) is placed in space as AVL places the section
//! ([`PlacedSection`]: leading edge, chord, incidence) into a [`Ring`] of
//! 3D points.
//!
//! The section plane stays parallel to AVL's x-z plane, as AVL's own
//! sections do (dihedral moves the leading edges, not the section planes).

use crate::Vec3;
use crate::placement::PlacedSection;
use crate::section::SectionShape;

/// A section's surface points in space, station by station from the
/// leading edge to the trailing edge.
#[derive(Debug, Clone, PartialEq)]
pub struct Ring {
    /// Upper-surface points.
    pub upper: Vec<Vec3>,
    /// Lower-surface points.
    pub lower: Vec<Vec3>,
}

/// The point at chord fraction `x` and height `z` (in chords) of the
/// section `at`, turned by its incidence about the leading edge as AVL
/// turns the chord line (`CHCOS`, `CHSIN`: a positive incidence raises the
/// leading edge, so the trailing edge goes down):
///
/// `X = Xle + x CHCOS + z CHSIN`, `Y = Yle`, `Z = Zle - x CHSIN + z CHCOS`.
///
/// That is the section turned by its incidence and scaled by its chord. At
/// zero incidence it is AVL's thickness-node placement (`amake.f`:
/// `ZUPN1 = Zle + ZU*CHORD1`); AVL leaves those nodes unturned at other
/// incidences, which only its pressure output uses. A negative chord (a
/// negative x `SCALE`) turns the section half a turn, z included, as in AVL.
pub fn place_point(at: &PlacedSection, x: f64, z: f64) -> Vec3 {
    Vec3::new(
        at.le.x + x * at.chcos + z * at.chsin,
        at.le.y,
        at.le.z - x * at.chsin + z * at.chcos,
    )
}

/// The ring of `shape` placed as `at`: every upper and lower point of the
/// shape through [`place_point`].
pub fn section_ring(shape: &SectionShape, at: &PlacedSection) -> Ring {
    let n = shape.stations();
    Ring {
        upper: (0..n)
            .map(|i| place_point(at, shape.x_upper[i], shape.z_upper[i]))
            .collect(),
        lower: (0..n)
            .map(|i| place_point(at, shape.x_lower[i], shape.z_lower[i]))
            .collect(),
    }
}
