//! Data model for the parts of an `.avl` file after the header.

use super::Header;

/// A whole `.avl` file, as written (no geometry has been built yet).
#[derive(Debug, Clone, PartialEq)]
pub struct AvlFile {
    /// Title, Mach, symmetry and reference quantities.
    pub header: Header,
    /// Lifting surfaces, in file order.
    pub surfaces: Vec<Surface>,
    /// Lines AVL would skip with a message (unknown or misplaced keywords).
    pub warnings: Vec<Warning>,
}

/// A line that AVL skips, with the reason. Reading continues after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    /// 1-based line number.
    pub line: usize,
    /// Why the line was skipped.
    pub message: String,
}

/// A `SURFACE` block: one lifting surface made of sections.
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    /// Surface name (line after `SURFACE`).
    pub name: String,
    /// `Nchordwise`: number of chordwise vortices.
    pub n_chord: i32,
    /// `Cspace`: chordwise spacing parameter.
    pub c_space: f64,
    /// `Nspanwise` and `Sspace`, if given for the whole surface
    /// (otherwise each section gives its own).
    pub span: Option<SpanSpacing>,
    /// `COMPONENT` (or `INDEX`) number; AVL uses the surface number when absent.
    pub component: Option<i32>,
    /// `YDUPLICATE` y-location of the mirror plane, if the surface is mirrored.
    pub y_duplicate: Option<f64>,
    /// `SCALE` factors for x, y, z (1 when absent).
    pub scale: [f64; 3],
    /// `TRANSLATE` offsets for x, y, z (0 when absent).
    pub translate: [f64; 3],
    /// `ANGLE` (or `AINC`): incidence added to every section, in degrees.
    pub angle_deg: f64,
    /// `false` after `NOWAKE`: the surface sheds no wake.
    pub wake: bool,
    /// `false` after `NOALBE`: freestream angles and rotations don't act on it.
    pub albe: bool,
    /// `false` after `NOLOAD`: its forces are left out of the totals.
    pub load: bool,
    /// `SECTION`s from root to tip (in file order).
    pub sections: Vec<Section>,
}

/// A `SECTION` of a surface: a chord line at one spanwise station.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    /// Leading-edge point `Xle Yle Zle`.
    pub xle: [f64; 3],
    /// `Chord` length.
    pub chord: f64,
    /// `Ainc` incidence angle in degrees.
    pub ainc_deg: f64,
    /// `Nspanwise Sspace` for the panel from this section to the next, if given.
    pub span: Option<SpanSpacing>,
    /// Airfoil from `NACA`, `AIRFOIL` or `AFILE`; a flat plate when absent.
    /// If several are given, the last one counts, as in AVL.
    pub airfoil: Option<AirfoilSpec>,
}

/// Where a section's airfoil shape comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum Airfoil {
    /// `NACA`: a 4-digit NACA designation, read as a whole number (`0012` is 12).
    Naca(i32),
    /// `AIRFOIL`: x, y coordinates listed in the file itself.
    Coordinates(Vec<[f64; 2]>),
    /// `AFILE`: an airfoil coordinate file, relative to the `.avl` file's folder.
    File(String),
}

/// An airfoil and the optional chord range of it that is used.
#[derive(Debug, Clone, PartialEq)]
pub struct AirfoilSpec {
    /// The airfoil shape.
    pub shape: Airfoil,
    /// Optional `X1 X2` after the keyword: the x/c range of the airfoil to use, as written.
    pub x_range: Option<[f64; 2]>,
}

impl AirfoilSpec {
    /// The x/c range AVL uses: the written range clamped to 0..1, or the whole airfoil.
    // Ported from AVL 3.52 ainput.f: INPUT (XFMIN = MAX(0,..), XFMAX = MIN(1,..))
    pub fn x_range_used(&self) -> [f64; 2] {
        match self.x_range {
            Some([a, b]) => [a.max(0.0), b.min(1.0)],
            None => [0.0, 1.0],
        }
    }

    /// `false` when only part of the airfoil is used (AVL's `LRANGE`).
    pub fn full_range(&self) -> bool {
        let [a, b] = self.x_range_used();
        !(a > 0.01 || b < 0.99)
    }
}

/// Spanwise vortex count and spacing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpanSpacing {
    /// `Nspanwise`: number of spanwise vortices.
    pub n_span: i32,
    /// `Sspace`: spanwise spacing parameter.
    pub s_space: f64,
}

impl Surface {
    /// A surface with AVL's defaults, before any keyword is read.
    pub fn new(name: String, n_chord: i32, c_space: f64, span: Option<SpanSpacing>) -> Self {
        Surface {
            name,
            n_chord,
            c_space,
            span,
            component: None,
            y_duplicate: None,
            scale: [1.0; 3],
            translate: [0.0; 3],
            angle_deg: 0.0,
            wake: true,
            albe: true,
            load: true,
            sections: Vec::new(),
        }
    }
}

/// Fortran's `INT(R + 0.001)`, which AVL uses to read whole-number counts.
pub(crate) fn fortran_count(r: f64) -> i32 {
    (r + 0.001).trunc() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_rounding_matches_fortran() {
        assert_eq!(fortran_count(12.0), 12);
        assert_eq!(fortran_count(11.9995), 12);
        assert_eq!(fortran_count(11.99), 11);
        assert_eq!(fortran_count(-1.5), -1);
    }

    #[test]
    fn airfoil_range_is_clamped() {
        let spec = |r| AirfoilSpec {
            shape: Airfoil::Naca(12),
            x_range: r,
        };
        assert_eq!(spec(None).x_range_used(), [0.0, 1.0]);
        assert!(spec(None).full_range());
        assert_eq!(spec(Some([-0.5, 1.5])).x_range_used(), [0.0, 1.0]);
        assert_eq!(spec(Some([0.1, 0.8])).x_range_used(), [0.1, 0.8]);
        assert!(!spec(Some([0.1, 0.8])).full_range());
        assert!(spec(Some([0.005, 0.995])).full_range());
    }

    #[test]
    fn new_surface_has_avl_defaults() {
        let s = Surface::new("Wing".into(), 8, 1.0, None);
        assert_eq!(s.scale, [1.0; 3]);
        assert_eq!(s.translate, [0.0; 3]);
        assert!(s.wake && s.albe && s.load);
        assert_eq!(s.component, None);
    }
}
