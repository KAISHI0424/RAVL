//! A section shape between two others (task T069), keeping thickness.
//!
//! AVL never stores a section between two given ones: `MAKESURF` blends the
//! two sections' slopes (and, for thickness nodes, their outlines) at each
//! strip as it goes. For lofting a surface (STL export) VOLAR needs the whole
//! shape at a span fraction, so [`blend_sections`] blends every field of two
//! [`SectionShape`]s station by station, linearly in the span fraction `f`:
//! `(1 - f) left + f right`. The thickness is therefore linear in `f`, and
//! `f = 0` and `f = 1` give the two sections exactly.
//!
//! AVL samples `NACA`, `AIRFOIL` and `AFILE` sections at the same 50
//! stations, equally spaced from 0 to 1, so two such sections line up
//! station by station. AVL's flat default section has only 2 stations
//! (with all outline points at 0); next to a shaped section it is taken as
//! the flat plate at that section's stations: zero slope and thickness, and
//! both surfaces on the shaped section's chord line points. Only that
//! 2-station plate is widened: any other section counts as shaped, so a
//! plate already at 50 stations (the end of a blend with a plate) is
//! blended with the 2-station plate like a shaped one, and the result is
//! that wide plate (its chordwise positions to rounding).
//!
//! AVL's two-station plate (a `SECTION` with no airfoil, through
//! [`crate::section::section_shape`]) next to a NACA section:
//!
//! ```
//! use volar_geom::blend::blend_sections;
//! use volar_geom::input::load_avl_bytes;
//! use volar_geom::section::{SectionKind, section_shape};
//!
//! let avl = b"Plate and NACA\n0.0\n0 0 0\n1.0 1.0 2.0\n0 0 0\n\
//!     SURFACE\nWing\n4 1.0 4 1.0\n\
//!     SECTION\n0 0 0 1 0\n\
//!     SECTION\n0 1 0 1 0\nNACA\n2412\n";
//! let dir = std::path::Path::new(".");
//! let file = load_avl_bytes(avl, dir).unwrap();
//! let sections = &file.surfaces[0].sections;
//! let plate = section_shape(&sections[0], dir).unwrap();
//! let naca = section_shape(&sections[1], dir).unwrap();
//! assert_eq!((plate.kind, plate.stations()), (SectionKind::Flat, 2));
//! assert_eq!(naca.stations(), 50);
//!
//! // At the plate's end the blend is the plate widened to the NACA
//! // section's 50 stations: no slope, no thickness, both surfaces on the
//! // NACA section's chord-line points at z = 0.
//! let wide = blend_sections(&plate, &naca, 0.0).unwrap();
//! assert_eq!(wide.x, naca.x);
//! assert!(wide.slope.iter().chain(&wide.thickness).all(|v| *v == 0.0));
//! assert!(wide.z_upper.iter().chain(&wide.z_lower).all(|v| *v == 0.0));
//! for i in 0..50 {
//!     let mid = 0.5 * (naca.x_upper[i] + naca.x_lower[i]);
//!     assert_eq!((wide.x_upper[i], wide.x_lower[i]), (mid, mid));
//! }
//! // Halfway, half the NACA section's thickness and camber slope; at its
//! // end, the NACA section itself.
//! let half = blend_sections(&plate, &naca, 0.5).unwrap();
//! assert_eq!(half.kind, SectionKind::Naca);
//! for i in 0..50 {
//!     assert_eq!(half.thickness[i], 0.5 * naca.thickness[i]);
//!     assert_eq!(half.slope[i], 0.5 * naca.slope[i]);
//! }
//! assert_eq!(blend_sections(&plate, &naca, 1.0).unwrap(), naca);
//! ```

use crate::section::{SectionKind, SectionShape};

/// Why two sections can't be blended.
#[derive(Debug, Clone, PartialEq)]
pub enum BlendError {
    /// The span fraction is outside 0..=1 (or NaN).
    BadFraction(f64),
    /// The two sections' stations differ (counts or positions).
    Stations { left: usize, right: usize },
}

impl std::fmt::Display for BlendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BlendError::BadFraction(v) => write!(f, "span fraction {v} is outside 0 to 1"),
            BlendError::Stations { left, right } => write!(
                f,
                "sections have different stations ({left} and {right} stations)"
            ),
        }
    }
}

impl std::error::Error for BlendError {}

/// The flat plate at the stations of `shaped`: zero slope and thickness,
/// with both surfaces on `shaped`'s chord-line points (the middle of its
/// upper and lower points in x, at z = 0).
fn flat_like(shaped: &SectionShape) -> SectionShape {
    let n = shaped.stations();
    let x_mid: Vec<f64> = (0..n)
        .map(|i| 0.5 * (shaped.x_upper[i] + shaped.x_lower[i]))
        .collect();
    SectionShape {
        kind: SectionKind::Flat,
        x: shaped.x.clone(),
        slope: vec![0.0; n],
        thickness: vec![0.0; n],
        x_lower: x_mid.clone(),
        z_lower: vec![0.0; n],
        x_upper: x_mid,
        z_upper: vec![0.0; n],
    }
}

/// The section at span fraction `f` (0 at `left`, 1 at `right`), every
/// field blended linearly station by station (see the module docs). Its
/// kind is the shaped one's when the other is flat, the common kind when
/// both have the same, and [`SectionKind::Airfoil`] for a NACA section
/// blended with an airfoil.
///
/// ```
/// use volar_geom::blend::blend_sections;
/// use volar_geom::naca::naca4;
/// use volar_geom::section::SectionShape;
///
/// let (a, b): (SectionShape, SectionShape) =
///     (naca4(12, [0.0, 1.0]).into(), naca4(6, [0.0, 1.0]).into());
/// let mid = blend_sections(&a, &b, 0.5).unwrap();
/// // The thickness is linear in the span fraction: NACA 0009's, halfway.
/// let i = 15;
/// let want = 0.5 * (a.thickness[i] + b.thickness[i]);
/// assert!((mid.thickness[i] - want).abs() <= 1e-16);
/// assert_eq!(blend_sections(&a, &b, 0.0).unwrap().thickness, a.thickness);
/// ```
///
/// # Errors
/// [`BlendError::BadFraction`] for `f` outside 0..=1, and
/// [`BlendError::Stations`] when the sections' stations differ (two
/// shaped sections always share AVL's 50 equally spaced stations).
pub fn blend_sections(
    left: &SectionShape,
    right: &SectionShape,
    f: f64,
) -> Result<SectionShape, BlendError> {
    if !(0.0..=1.0).contains(&f) {
        return Err(BlendError::BadFraction(f));
    }
    let flat = |s: &SectionShape| s.kind == SectionKind::Flat && s.stations() == 2;
    let (l, r) = match (flat(left), flat(right)) {
        (true, false) => (flat_like(right), right.clone()),
        (false, true) => (left.clone(), flat_like(left)),
        _ => (left.clone(), right.clone()),
    };
    if l.x != r.x {
        return Err(BlendError::Stations {
            left: l.stations(),
            right: r.stations(),
        });
    }
    let kind = match (l.kind, r.kind) {
        (SectionKind::Flat, k) | (k, SectionKind::Flat) => k,
        (a, b) if a == b => a,
        _ => SectionKind::Airfoil,
    };
    let mix = |a: &[f64], b: &[f64]| -> Vec<f64> {
        a.iter()
            .zip(b)
            .map(|(&p, &q)| (1.0 - f) * p + f * q)
            .collect()
    };
    Ok(SectionShape {
        kind,
        x: l.x.clone(),
        slope: mix(&l.slope, &r.slope),
        thickness: mix(&l.thickness, &r.thickness),
        x_lower: mix(&l.x_lower, &r.x_lower),
        z_lower: mix(&l.z_lower, &r.z_lower),
        x_upper: mix(&l.x_upper, &r.x_upper),
        z_upper: mix(&l.z_upper, &r.z_upper),
    })
}
