//! AVL's `ENCALC`: the strip axes and the normal vectors of the vortex
//! lattice, from the vortices `MAKESURF` and `SDUPL` place.

use crate::Vec3;
use crate::strips::Vortex;

/// AVL's default chordwise fraction of the strip axis (`SAXFR`, set to 0.25
/// by AVL's main program; `OPER`'s option can move it within 0..1).
pub const SAXFR: f64 = 0.25;

/// A strip's axes, as `ENCALC` sets them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripAxes {
    /// Unit spanwise axis (`ESS`): the bound-leg direction blended between
    /// the strip's first and last vortex at the fraction `SAXFR`.
    pub ess: Vec3,
    /// The strip's normal in the Trefftz plane (`ENSY`, `ENSZ`): the y-z
    /// part of [`StripAxes::ess`] turned by 90 degrees, unit length.
    pub ensy: f64,
    /// See [`StripAxes::ensy`].
    pub ensz: f64,
    /// Reference point (`XSREF`, `YSREF`, `ZSREF`): the bound-leg middles of
    /// the first and last vortex blended at the fraction `SAXFR`.
    pub sref: Vec3,
}

/// The axes of a strip with `vortices` (its elements from leading to
/// trailing edge, at least one), at the chordwise fraction `saxfr`
/// ([`SAXFR`]). A strip with no width gives NaN, as in AVL.
///
/// # Panics
/// If `vortices` is empty (AVL then reads its neighbours' vortices).
// Ported from AVL 3.52 amake.f: ENCALC (lines 966-1003: ESS, ENSY, ENSZ, XSREF, YSREF, ZSREF)
pub fn strip_axes(vortices: &[Vortex], saxfr: f64) -> StripAxes {
    let (first, last) = (
        vortices.first().expect("a strip with vortices"),
        vortices.last().expect("a strip with vortices"),
    );
    let d_le = first.rv2 - first.rv1;
    let d_te = last.rv2 - last.rv1;
    let blend = |a: f64, b: f64| (1.0 - saxfr) * a + saxfr * b;
    let (dxt, dyt, dzt) = (
        blend(d_le.x, d_te.x),
        blend(d_le.y, d_te.y),
        blend(d_le.z, d_te.z),
    );
    let len = (dxt * dxt + dyt * dyt + dzt * dzt).sqrt();
    let len_yz = (dyt * dyt + dzt * dzt).sqrt();
    StripAxes {
        ess: Vec3::new(dxt / len, dyt / len, dzt / len),
        ensy: -dzt / len_yz,
        ensz: dyt / len_yz,
        sref: Vec3::new(
            blend(first.rv.x, last.rv.x),
            blend(first.rv.y, last.rv.y),
            blend(first.rv.z, last.rv.z),
        ),
    }
}
