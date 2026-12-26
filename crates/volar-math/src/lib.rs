//! The elementary functions of VOLAR's numbers (T2969), the same ones on every
//! computer that doesn't have glibc.
//!
//! `f64::sin` and the like call the system's math library, and those round
//! their last digit differently: glibc's, Windows', and Apple's, which is one
//! library on Apple chips and another on Intel Macs. A mesh then differs in
//! the last digit from one computer to the next, and a nearly singular model
//! makes that a visible difference (1e-11 of a load on AVL's `d81`).
//!
//! AVL's reference outputs were made with glibc, so Linux keeps it, and VOLAR's
//! mesh is AVL's bit for bit there. Everywhere else [`Portable`] uses the
//! `libm` crate, musl's functions written in Rust: Windows, both kinds of Mac
//! and musl give the same bits, which the CI job `test off glibc (musl libm)`
//! checks. Square roots are exact in every library, so they need nothing.
//! `hypot` is that crate's with glibc too: newer versions of glibc round it
//! differently, and nothing of AVL's needs it.
//!
//! The solver's crates call these and not `f64`'s own;
//! `crates/volar-testdata/tests/portable_math.rs` finds a call that doesn't.

/// `f64`'s elementary functions with the same result on every system without
/// glibc, named with a `p` in front.
pub trait Portable {
    /// The sine.
    fn psin(self) -> f64;
    /// The cosine.
    fn pcos(self) -> f64;
    /// The tangent.
    fn ptan(self) -> f64;
    /// The arccosine.
    fn pacos(self) -> f64;
    /// The arctangent.
    fn patan(self) -> f64;
    /// The exponential.
    fn pexp(self) -> f64;
    /// The natural logarithm.
    fn pln(self) -> f64;
    /// The logarithm to base 2.
    fn plog2(self) -> f64;
    /// The logarithm to base 10.
    fn plog10(self) -> f64;
    /// The cube root.
    fn pcbrt(self) -> f64;
    /// The sine and the cosine.
    fn psin_cos(self) -> (f64, f64);
    /// The angle of the point (`x`, `self`), from -pi to pi.
    fn patan2(self, x: f64) -> f64;
    /// The length of the vector (`self`, `y`).
    fn phypot(self, y: f64) -> f64;
    /// `self` to the power `y`.
    fn ppowf(self, y: f64) -> f64;
}

/// glibc's, through `f64`'s own functions, but for `phypot`.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
impl Portable for f64 {
    #[inline]
    fn psin(self) -> f64 {
        self.sin()
    }
    #[inline]
    fn pcos(self) -> f64 {
        self.cos()
    }
    #[inline]
    fn ptan(self) -> f64 {
        self.tan()
    }
    #[inline]
    fn pacos(self) -> f64 {
        self.acos()
    }
    #[inline]
    fn patan(self) -> f64 {
        self.atan()
    }
    #[inline]
    fn pexp(self) -> f64 {
        self.exp()
    }
    #[inline]
    fn pln(self) -> f64 {
        self.ln()
    }
    #[inline]
    fn plog2(self) -> f64 {
        self.log2()
    }
    #[inline]
    fn plog10(self) -> f64 {
        self.log10()
    }
    #[inline]
    fn pcbrt(self) -> f64 {
        self.cbrt()
    }
    #[inline]
    fn psin_cos(self) -> (f64, f64) {
        self.sin_cos()
    }
    #[inline]
    fn patan2(self, x: f64) -> f64 {
        self.atan2(x)
    }
    #[inline]
    fn phypot(self, y: f64) -> f64 {
        // Not glibc's: Ubuntu 26.04's and 24.04's differ in the last digit.
        libm::hypot(self, y)
    }
    #[inline]
    fn ppowf(self, y: f64) -> f64 {
        self.powf(y)
    }
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
impl Portable for f64 {
    #[inline]
    fn psin(self) -> f64 {
        libm::sin(self)
    }
    #[inline]
    fn pcos(self) -> f64 {
        libm::cos(self)
    }
    #[inline]
    fn ptan(self) -> f64 {
        libm::tan(self)
    }
    #[inline]
    fn pacos(self) -> f64 {
        libm::acos(self)
    }
    #[inline]
    fn patan(self) -> f64 {
        libm::atan(self)
    }
    #[inline]
    fn pexp(self) -> f64 {
        libm::exp(self)
    }
    #[inline]
    fn pln(self) -> f64 {
        libm::log(self)
    }
    #[inline]
    fn plog2(self) -> f64 {
        libm::log2(self)
    }
    #[inline]
    fn plog10(self) -> f64 {
        libm::log10(self)
    }
    #[inline]
    fn pcbrt(self) -> f64 {
        libm::cbrt(self)
    }
    #[inline]
    fn psin_cos(self) -> (f64, f64) {
        libm::sincos(self)
    }
    #[inline]
    fn patan2(self, x: f64) -> f64 {
        libm::atan2(self, x)
    }
    #[inline]
    fn phypot(self, y: f64) -> f64 {
        libm::hypot(self, y)
    }
    #[inline]
    fn ppowf(self, y: f64) -> f64 {
        libm::pow(self, y)
    }
}
