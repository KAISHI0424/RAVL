//! Header of an `.avl` file: title, Mach, symmetry, reference quantities.

/// Image symmetry about a plane, from the `iYsym` / `iZsym` flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symmetry {
    /// Flag `0`: no symmetry is assumed.
    None,
    /// Flag `> 0`: symmetric, the plane is a solid wall (ground plane for Z).
    Symmetric,
    /// Flag `< 0`: antisymmetric, the plane is at constant Cp (free surface).
    Antisymmetric,
}

impl Symmetry {
    /// Symmetry for an AVL flag. AVL only uses the sign of the flag.
    pub fn from_flag(flag: i32) -> Self {
        match flag.signum() {
            1 => Symmetry::Symmetric,
            -1 => Symmetry::Antisymmetric,
            _ => Symmetry::None,
        }
    }

    /// AVL's normalized flag: `1`, `-1` or `0`.
    pub fn flag(self) -> i32 {
        match self {
            Symmetry::None => 0,
            Symmetry::Symmetric => 1,
            Symmetry::Antisymmetric => -1,
        }
    }
}

/// Vortex core scaling factors from the optional `CORE` keyword.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VortexCore {
    /// `VRCOREC`: vortex core size relative to strip chord.
    pub chord_factor: f64,
    /// `VRCOREW`: vortex core size relative to strip width.
    pub width_factor: f64,
    /// `SRCORE`: source/doublet core size relative to body radius or segment length.
    pub source_factor: f64,
}

impl Default for VortexCore {
    /// AVL's defaults, set in `avl.f` (0.0, 2.0, 1.0).
    fn default() -> Self {
        VortexCore {
            chord_factor: 0.0,
            width_factor: 2.0,
            source_factor: 1.0,
        }
    }
}

/// The header lines at the top of an `.avl` file.
#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    /// Configuration name (first significant line).
    pub title: String,
    /// Default freestream Mach number.
    pub mach: f64,
    /// `iYsym` flag as written (sign decides, see [`Header::y_symmetry`]).
    pub iysym: i32,
    /// `iZsym` flag as written.
    pub izsym: i32,
    /// Z location of the Z-symmetry plane.
    pub zsym: f64,
    /// Reference area as written (`Sref`).
    pub sref: f64,
    /// Reference chord as written (`Cref`).
    pub cref: f64,
    /// Reference span as written (`Bref`).
    pub bref: f64,
    /// Moment reference point (`Xref Yref Zref`), default CG location.
    pub xyz_ref: [f64; 3],
    /// Optional default profile drag coefficient (`CDp`); `None` if the line is absent.
    pub cdp: Option<f64>,
    /// Vortex core factors, if a `CORE` keyword is present.
    pub core: Option<VortexCore>,
}

impl Header {
    /// Y symmetry about the plane y = 0.
    pub fn y_symmetry(&self) -> Symmetry {
        Symmetry::from_flag(self.iysym)
    }

    /// Z symmetry about the plane z = `zsym`.
    pub fn z_symmetry(&self) -> Symmetry {
        Symmetry::from_flag(self.izsym)
    }

    /// Reference area as AVL uses it: a value `<= 0` means 1.
    // Ported from AVL 3.52 ainput.f: INPUT (IF(SREF .LE. 0.) SREF = 1.)
    pub fn sref_used(&self) -> f64 {
        positive_or_one(self.sref)
    }

    /// Reference chord as AVL uses it: a value `<= 0` means 1.
    pub fn cref_used(&self) -> f64 {
        positive_or_one(self.cref)
    }

    /// Reference span as AVL uses it: a value `<= 0` means 1.
    pub fn bref_used(&self) -> f64 {
        positive_or_one(self.bref)
    }

    /// Profile drag coefficient as AVL uses it (0 when absent).
    pub fn cdp_used(&self) -> f64 {
        self.cdp.unwrap_or(0.0)
    }

    /// Vortex core factors as AVL uses them (defaults when `CORE` is absent).
    pub fn core_used(&self) -> VortexCore {
        self.core.unwrap_or_default()
    }
}

fn positive_or_one(v: f64) -> f64 {
    if v <= 0.0 { 1.0 } else { v }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header() -> Header {
        Header {
            title: "Plane Vanilla".into(),
            mach: 0.0,
            iysym: 0,
            izsym: 0,
            zsym: 0.0,
            sref: 9.0,
            cref: 0.9,
            bref: 10.0,
            xyz_ref: [0.5, 0.0, 0.0],
            cdp: None,
            core: None,
        }
    }

    #[test]
    fn symmetry_uses_sign_of_flag() {
        assert_eq!(Symmetry::from_flag(0), Symmetry::None);
        assert_eq!(Symmetry::from_flag(1), Symmetry::Symmetric);
        assert_eq!(Symmetry::from_flag(3), Symmetry::Symmetric);
        assert_eq!(Symmetry::from_flag(-2), Symmetry::Antisymmetric);
        for s in [Symmetry::None, Symmetry::Symmetric, Symmetry::Antisymmetric] {
            assert_eq!(Symmetry::from_flag(s.flag()), s);
        }
    }

    #[test]
    fn header_symmetry_accessors() {
        let h = Header {
            iysym: 1,
            izsym: -1,
            ..header()
        };
        assert_eq!(h.y_symmetry(), Symmetry::Symmetric);
        assert_eq!(h.z_symmetry(), Symmetry::Antisymmetric);
    }

    #[test]
    fn nonpositive_reference_values_mean_one() {
        let h = Header {
            sref: 0.0,
            cref: -2.0,
            bref: 10.0,
            ..header()
        };
        assert_eq!(h.sref_used(), 1.0);
        assert_eq!(h.cref_used(), 1.0);
        assert_eq!(h.bref_used(), 10.0);
    }

    #[test]
    fn optional_values_default_like_avl() {
        let h = header();
        assert_eq!(h.cdp_used(), 0.0);
        assert_eq!(h.core_used(), VortexCore::default());
        let h = Header {
            cdp: Some(0.02),
            ..header()
        };
        assert_eq!(h.cdp_used(), 0.02);
    }
}
