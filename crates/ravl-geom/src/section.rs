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
use crate::interp::akima;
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

/// The camber slope at chord fraction `xc` of a strip between two sections,
/// as AVL's `MAKESURF` sets `SLOPEC` (at a control point) and `SLOPEV` (at a
/// vortex): each section's slope at `xc` from [`akima`] on its stations,
/// blended by the strip's span fraction `fc` (0 at `left`, 1 at `right`),
/// each weighted by its chord over the strip's chord:
///
/// `(1 - fc) (c_left / c) s_left + fc (c_right / c) s_right`
///
/// with `chords = [c_left, c_right, c]`. Weighting by chord blends the
/// camber *heights* linearly across the span, not the slopes.
// Ported from AVL 3.52 amake.f: MAKESURF (lines 517-528)
pub fn blended_slope(
    left: &SectionShape,
    right: &SectionShape,
    xc: f64,
    fc: f64,
    chords: [f64; 3],
) -> f64 {
    let (slopel, _) = akima(&left.x, &left.slope, xc);
    let (sloper, _) = akima(&right.x, &right.slope, xc);
    let [chordl, chordr, chordc] = chords;
    (1.0 - fc) * (chordl / chordc) * slopel + fc * (chordr / chordc) * sloper
}
