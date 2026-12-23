//! The Prandtl-Glauert compressibility factor.

use std::fmt;

/// A Mach number the Prandtl-Glauert correction cannot use.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MachError {
    /// The Mach number given.
    pub mach: f64,
}

impl fmt::Display for MachError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Mach {} is outside the subsonic range 0 <= Mach < 1 that the Prandtl-Glauert \
             correction needs",
            self.mach
        )
    }
}

impl std::error::Error for MachError {}

/// `beta = sqrt(1 - Mach^2)`, computed exactly as AVL computes `BETM`.
///
/// AVL itself gives NaN for Mach >= 1 (and silently accepts a negative Mach
/// number); VOLAR returns an error for anything outside 0 <= Mach < 1, and for
/// NaN.
// Ported from AVL 3.52 asetup.f: SETUP (BETM = SQRT(1.0 - AMACH**2))
pub fn prandtl_glauert(mach: f64) -> Result<f64, MachError> {
    if (0.0..1.0).contains(&mach) {
        Ok((1.0 - mach * mach).sqrt())
    } else {
        Err(MachError { mach })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn exact_values() {
        assert_eq!(prandtl_glauert(0.0), Ok(1.0));
        assert_eq!(prandtl_glauert(-0.0), Ok(1.0));
        // Expected bits from gfortran -O -fdefault-real-8: SQRT(1.0 - AMACH**2).
        let bits = |m: f64| prandtl_glauert(m).unwrap().to_bits();
        assert_eq!(bits(0.3), 0x3FEE_86AB_810E_A912);
        assert_eq!(bits(0.8), 0x3FE3_3333_3333_3332);
        assert_eq!(bits(0.999), 0x3FA6_E440_9F00_ED95);
        // The largest Mach number below 1 still gives a positive factor.
        assert!(prandtl_glauert(1.0 - f64::EPSILON / 2.0).unwrap() > 0.0);
    }

    #[test]
    fn exact_errors() {
        let msg = |m: f64| prandtl_glauert(m).unwrap_err().to_string();
        let tail = " is outside the subsonic range 0 <= Mach < 1 that the Prandtl-Glauert correction needs";
        assert_eq!(msg(1.0), format!("Mach 1{tail}"));
        assert_eq!(msg(1.2), format!("Mach 1.2{tail}"));
        assert_eq!(msg(-0.1), format!("Mach -0.1{tail}"));
        assert_eq!(msg(f64::NAN), format!("Mach NaN{tail}"));
        assert_eq!(msg(f64::INFINITY), format!("Mach inf{tail}"));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        /// beta^2 + Mach^2 = 1 and beta falls as Mach rises.
        #[test]
        fn beta_identity_and_monotone(m in 0.0f64..1.0, d in 0.0f64..0.01) {
            let b = prandtl_glauert(m).unwrap();
            prop_assert!((b * b + m * m - 1.0).abs() <= 4.0 * f64::EPSILON);
            prop_assert!(b > 0.0 && b <= 1.0);
            if m + d < 1.0 {
                prop_assert!(prandtl_glauert(m + d).unwrap() <= b);
            }
        }
    }
}
