//! One type for a section's airfoil, whatever the `.avl` file gave: AVL's
//! default flat section, a NACA 4-digit section ([`crate::naca::naca4`]) or
//! an airfoil outline from `AFILE` or `AIRFOIL`
//! ([`crate::airfoil::section_airfoil`]).
//!
//! AVL keeps all three in the same arrays (`XASEC`, `SASEC`, `TASEC` and the
//! `XLASEC`/`ZLASEC`/`XUASEC`/`ZUASEC` outline for CPOML); so does
//! [`SectionShape`]. RAVL keeps the thickness and outline (AVL's lattice only
//! needs the slope) for the STL export later.

use crate::airfoil::SectionAirfoil;
use crate::naca::NacaSection;

/// Where a [`SectionShape`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionKind {
    /// No airfoil given: AVL's flat plate.
    Flat,
    /// The `NACA` keyword.
    Naca,
    /// The `AFILE` or `AIRFOIL` keyword.
    Airfoil,
}

/// A section's airfoil, sampled at stations along its chord as AVL samples it.
/// Every field has one value per station.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionShape {
    /// Where the shape came from.
    pub kind: SectionKind,
    /// `XASEC`: the stations as chord fractions, 0 to 1.
    pub x: Vec<f64>,
    /// `SASEC`: camber-line slope dz/dx at each station.
    pub slope: Vec<f64>,
    /// `TASEC`: thickness at each station, as a fraction of chord.
    pub thickness: Vec<f64>,
    /// `XLASEC`: lower-surface x (before the stations were rescaled).
    pub x_lower: Vec<f64>,
    /// `ZLASEC`: lower-surface z.
    pub z_lower: Vec<f64>,
    /// `XUASEC`: upper-surface x (before the stations were rescaled).
    pub x_upper: Vec<f64>,
    /// `ZUASEC`: upper-surface z.
    pub z_upper: Vec<f64>,
}

impl SectionShape {
    /// AVL's default section, set at every `SECTION` before any `NACA`,
    /// `AIRFOIL` or `AFILE`: a flat camber line at 2 stations, x = 0 and 1,
    /// with zero slope and thickness. AVL's outline points are all 0, x
    /// included; this keeps them so.
    // Ported from AVL 3.52 ainput.f: INPUT (keyword SECTION, default section)
    pub fn flat() -> Self {
        SectionShape {
            kind: SectionKind::Flat,
            x: vec![0.0, 1.0],
            slope: vec![0.0, 0.0],
            thickness: vec![0.0, 0.0],
            x_lower: vec![0.0, 0.0],
            z_lower: vec![0.0, 0.0],
            x_upper: vec![0.0, 0.0],
            z_upper: vec![0.0, 0.0],
        }
    }

    /// Number of stations (AVL's `NASEC`).
    pub fn stations(&self) -> usize {
        self.x.len()
    }
}

impl From<NacaSection> for SectionShape {
    fn from(s: NacaSection) -> Self {
        SectionShape {
            kind: SectionKind::Naca,
            x: s.x,
            slope: s.slope,
            thickness: s.thickness,
            x_lower: s.x_lower,
            z_lower: s.z_lower,
            x_upper: s.x_upper,
            z_upper: s.z_upper,
        }
    }
}

/// The shape only: [`SectionAirfoil::le_found`] and
/// [`SectionAirfoil::failed_inversions`] are for warnings and are dropped.
impl From<SectionAirfoil> for SectionShape {
    fn from(s: SectionAirfoil) -> Self {
        SectionShape {
            kind: SectionKind::Airfoil,
            x: s.x,
            slope: s.slope,
            thickness: s.thickness,
            x_lower: s.x_lower,
            z_lower: s.z_lower,
            x_upper: s.x_upper,
            z_upper: s.z_upper,
        }
    }
}
