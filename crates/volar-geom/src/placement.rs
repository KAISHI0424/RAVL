//! Placing a surface's sections in space: `SCALE`, `TRANSLATE` and `ANGLE`
//! applied to the sections' leading edges, chords and incidences, as AVL's
//! `MAKESURF` does for each section interval before it builds the strips.

use volar_io::avl::Surface;
use volar_math::Portable;

use crate::Vec3;

/// Degrees to radians as AVL sets it (`avl.f`: `PI = 4.0*ATAN(1.0)`,
/// `DTR = PI/180.0`); equal to `std::f64::consts::PI / 180.0`.
pub const DTR: f64 = std::f64::consts::PI / 180.0;

/// The `SCALE`, `TRANSLATE` and `ANGLE` of a surface, as `MAKESURF` uses
/// them: the added incidence is in radians (AVL's `ADDINC`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// `XYZSCAL`: x, y and z scale factors.
    pub scale: [f64; 3],
    /// `XYZTRAN`: x, y and z offsets, added after scaling.
    pub translate: [f64; 3],
    /// `ADDINC`: incidence added to every section, in radians.
    pub add_inc: f64,
}

impl Placement {
    /// The surface's placement (`ANGLE` in degrees times [`DTR`], as AVL's
    /// INPUT converts it).
    // Ported from AVL 3.52 ainput.f: INPUT (ADDINC = ADDINC*DTR)
    pub fn of_surface(surface: &Surface) -> Self {
        Placement {
            scale: surface.scale,
            translate: surface.translate,
            add_inc: surface.angle_deg * DTR,
        }
    }
}

/// A section as `MAKESURF` takes it from INPUT: leading edge and chord as
/// written, incidence in radians (`AINCS`, the section's `Ainc` times [`DTR`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SectionInput {
    /// `XYZLES`: leading edge as written.
    pub le: [f64; 3],
    /// `CHORDS`: chord as written.
    pub chord: f64,
    /// `AINCS`: incidence in radians.
    pub ainc: f64,
}

impl SectionInput {
    /// Every section of `surface`, with `Ainc` converted as AVL's INPUT does.
    // Ported from AVL 3.52 ainput.f: INPUT (AINCS(ISEC) = RINPUT(5)*DTR)
    pub fn of_surface(surface: &Surface) -> Vec<SectionInput> {
        surface
            .sections
            .iter()
            .map(|s| SectionInput {
                le: s.xle,
                chord: s.chord,
                ainc: s.ainc_deg * DTR,
            })
            .collect()
    }
}

/// One end of a section interval, placed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedSection {
    /// Leading edge: `scale * le + translate`, per axis.
    pub le: Vec3,
    /// Chord: the x scale times the chord (so a negative x scale gives a
    /// negative chord, as in AVL).
    pub chord: f64,
    /// Incidence in radians: the section's plus the surface's `ANGLE`.
    pub ainc: f64,
    /// `chord * sin(ainc)` (AVL's `CHSIN`).
    pub chsin: f64,
    /// `chord * cos(ainc)` (AVL's `CHCOS`).
    pub chcos: f64,
}

/// A section interval as `MAKESURF` places it: its two ends and its width
/// in the y-z plane (x does not enter).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedInterval {
    /// The interval's first section (AVL's `...L` values).
    pub left: PlacedSection,
    /// The interval's second section (AVL's `...R` values).
    pub right: PlacedSection,
    /// `WIDTH`: y-z distance between the two placed leading edges.
    pub width: f64,
}

fn place(p: &Placement, s: &SectionInput) -> PlacedSection {
    let le = Vec3::new(
        p.scale[0] * s.le[0] + p.translate[0],
        p.scale[1] * s.le[1] + p.translate[1],
        p.scale[2] * s.le[2] + p.translate[2],
    );
    let chord = p.scale[0] * s.chord;
    let ainc = s.ainc + p.add_inc;
    PlacedSection {
        le,
        chord,
        ainc,
        chsin: chord * ainc.psin(),
        chcos: chord * ainc.pcos(),
    }
}

/// The interval from section `left` to section `right`, placed.
// Ported from AVL 3.52 amake.f: MAKESURF (lines 273-298, section interval placement)
pub fn place_interval(p: &Placement, left: &SectionInput, right: &SectionInput) -> PlacedInterval {
    let left = place(p, left);
    let right = place(p, right);
    let dy = right.le.y - left.le.y;
    let dz = right.le.z - left.le.z;
    PlacedInterval {
        left,
        right,
        width: (dy * dy + dz * dz).sqrt(),
    }
}

/// Every section interval of `surface` (one fewer than its sections),
/// placed as `MAKESURF` places them.
pub fn surface_intervals(surface: &Surface) -> Vec<PlacedInterval> {
    let p = Placement::of_surface(surface);
    let secs = SectionInput::of_surface(surface);
    secs.windows(2)
        .map(|w| place_interval(&p, &w[0], &w[1]))
        .collect()
}
