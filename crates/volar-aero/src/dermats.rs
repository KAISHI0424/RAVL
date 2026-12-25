//! AVL's stability-axis derivatives (`DERMATS` in aoutput.f): the total
//! loads' sensitivities to the body-axis flight state (`CLTOT_U`, ...)
//! turned into derivatives by alpha, beta and the stability-axis rates.

use volar_geom::Vec3;
use volar_math::Portable;

use crate::freestream::Freestream;
use crate::sfforc::{LoadsDeriv, References};
use crate::totals::Totals;
use crate::unit::UNITS;

/// The body-axis rotation `WROT`'s sensitivities to the stability-axis
/// rates and to alpha, at fixed stability-axis rates (DERMATS's
/// `WROT_RX`, `WROT_RZ`, `WROT_A`; `WROT_RY` is (0, 1, 0)).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StabilityRates {
    /// Stability-axis roll rate `RX` (with `DIR`).
    pub rx: f64,
    /// Pitch rate `RY`.
    pub ry: f64,
    /// Stability-axis yaw rate `RZ` (with `DIR`).
    pub rz: f64,
    /// `WROT_RX`: d`WROT`/d`RX`.
    pub wrot_rx: Vec3,
    /// `WROT_RZ`: d`WROT`/d`RZ`.
    pub wrot_rz: Vec3,
    /// `WROT_A`, meant as d`WROT`/d(alpha) at fixed `RX`, `RY`, `RZ`:
    /// `(-RX*SA - RZ*CA, 0, -RZ*SA + RX*CA)` = `DIR*(-WROT(3), 0,
    /// WROT(1))`. AVL's code misses the `DIR` that `WROT_RX` and `WROT_RZ`
    /// carry, so in the standard axes (DIR = -1) it has the wrong sign;
    /// VOLAR copies it (it only matters at nonzero roll or yaw rate).
    pub wrot_a: Vec3,
}

/// DERMATS's stability-axis rates from the body-axis rotation `wrot` at
/// angle of attack `alpha` (radians). `dir` is AVL's axis sign (`DIR`):
/// -1 for the standard axes (x forward, z down) AVL prints by default, +1
/// for the geometric axes.
// Ported from AVL 3.52 aoutput.f: DERMATS (stability-axis rates)
#[must_use]
pub fn stability_rates(wrot: Vec3, alpha: f64, dir: f64) -> StabilityRates {
    let ca = alpha.pcos();
    let sa = alpha.psin();
    let rx = (wrot.x * ca + wrot.z * sa) * dir;
    let ry = wrot.y;
    let rz = (wrot.z * ca - wrot.x * sa) * dir;
    StabilityRates {
        rx,
        ry,
        rz,
        wrot_rx: Vec3::new(ca * dir, 0.0, sa * dir),
        wrot_rz: Vec3::new(-sa * dir, 0.0, ca * dir),
        wrot_a: Vec3::new(-rx * sa - rz * ca, 0.0, -rz * sa + rx * ca),
    }
}

/// One stability-axis quantity's derivatives by alpha and beta (per
/// radian) and by the normalized rates `p'b/2V`, `q'c/2V`, `r'b/2V`, as
/// AVL prints them in the ST output (`CLa`, `CLb`, `CLp`, `CLq`, `CLr`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StabilityDeriv {
    /// By alpha.
    pub alpha: f64,
    /// By beta.
    pub beta: f64,
    /// By `p'b/2V` (`X_RX * 2/BREF`).
    pub p: f64,
    /// By `qc/2V` (`X_RY * 2/CREF`).
    pub q: f64,
    /// By `r'b/2V` (`X_RZ * 2/BREF`).
    pub r: f64,
}

/// The stability-axis force derivatives of DERMATS: lift, side force and
/// drag.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ForceDerivatives {
    /// `CL_AL`, `CL_BE`, `CL_RX`, `CL_RY`, `CL_RZ` (normalized).
    pub cl: StabilityDeriv,
    /// `CY_*`.
    pub cy: StabilityDeriv,
    /// `CD_*`.
    pub cd: StabilityDeriv,
}

/// One quantity's DERMATS derivatives from its unit sensitivities `u`
/// (u, v, w, p, q, r) and its own alpha derivative `x_a` (`CLTOT_A`,
/// `CDTOT_A`; 0 where AVL adds none), in AVL's order of operations. The
/// rate derivatives are per unit `RX`, `RY`, `RZ` (`CL_RX`, ...), before
/// the ST output scales them by `2/BREF` or `2/CREF`.
pub(crate) fn derive_raw(
    u: &[f64; UNITS],
    x_a: Option<f64>,
    fs: &Freestream,
    s: &StabilityRates,
) -> StabilityDeriv {
    let (va, vb, wa) = (fs.v_alpha, fs.v_beta, s.wrot_a);
    let mut al = u[0] * va.x + u[3] * wa.x + u[1] * va.y + u[4] * wa.y + u[2] * va.z + u[5] * wa.z;
    if let Some(a) = x_a {
        al += a;
    }
    let be = u[0] * vb.x + u[1] * vb.y + u[2] * vb.z;
    let rx = u[3] * s.wrot_rx.x + u[5] * s.wrot_rx.z;
    let ry = u[4];
    let rz = u[5] * s.wrot_rz.z + u[3] * s.wrot_rz.x;
    StabilityDeriv {
        alpha: al,
        beta: be,
        p: rx,
        q: ry,
        r: rz,
    }
}

/// One quantity's DERMATS derivatives as the ST output prints them: the
/// rate derivatives per normalized rate.
pub(crate) fn derive(
    u: &[f64; UNITS],
    x_a: Option<f64>,
    fs: &Freestream,
    s: &StabilityRates,
    refs: References,
) -> StabilityDeriv {
    let d = derive_raw(u, x_a, fs, s);
    StabilityDeriv {
        alpha: d.alpha,
        beta: d.beta,
        p: d.p * 2.0 / refs.bref,
        q: d.q * 2.0 / refs.cref,
        r: d.r * 2.0 / refs.bref,
    }
}

/// DERMATS's stability-axis force derivatives from AERO's totals `t` at
/// the freestream `fs` (VINFAB at the state's alpha and beta) and rates
/// `rates` ([`stability_rates`]). `CL` and `CD` include their alpha
/// derivatives at fixed body-axis force (`CLTOT_A`, `CDTOT_A`); `CY` has
/// none (AVL). The rate derivatives are per normalized rate, as AVL
/// prints them.
///
/// AVL's approximations, kept: the bodies add no alpha derivative at
/// fixed force (BDFORC has no `CLBDY_A`, `CDBDY_A`), `CYTOT_U` has no
/// `CDREF` term, and `WROT_A` misses `DIR` (see [`StabilityRates`]).
// Ported from AVL 3.52 aoutput.f: DERMATS (force derivatives)
#[must_use]
pub fn force_derivatives(
    t: &Totals,
    fs: &Freestream,
    rates: &StabilityRates,
    refs: References,
) -> ForceDerivatives {
    let pick =
        |f: fn(&LoadsDeriv) -> f64| -> [f64; UNITS] { std::array::from_fn(|n| f(&t.derivs.u[n])) };
    ForceDerivatives {
        cl: derive(&pick(|d| d.cl), Some(t.loads.cl_a), fs, rates, refs),
        cy: derive(&pick(|d| d.cy), None, fs, rates, refs),
        cd: derive(&pick(|d| d.cd), Some(t.loads.cd_a), fs, rates, refs),
    }
}

/// The stability-axis moment derivatives of DERMATS, as the ST output
/// prints them: roll `Cl'` and yaw `Cn'` about the stability axes (with
/// `DIR`), pitch `Cm`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MomentDerivatives {
    /// `DIR*CR_AL`, ... (`Cla`, `Clb`, `Clp`, `Clq`, `Clr`).
    pub cl: StabilityDeriv,
    /// `CM_AL`, ... (`Cma`, ...).
    pub cm: StabilityDeriv,
    /// `DIR*CN_AL`, ... (`Cna`, ...).
    pub cn: StabilityDeriv,
}

/// `x` times AVL's `DIR` (exact: `dir` is 1 or -1).
pub(crate) fn signed(x: StabilityDeriv, dir: f64) -> StabilityDeriv {
    StabilityDeriv {
        alpha: dir * x.alpha,
        beta: dir * x.beta,
        p: dir * x.p,
        q: dir * x.q,
        r: dir * x.r,
    }
}

/// DERMATS's stability-axis moment derivatives from AERO's totals `t` at
/// angle of attack `alpha` (radians): the body-axis moments are turned to
/// the stability axes (`CRSAX = CM(1)*CA + CM(3)*SA`, `CNSAX = CM(3)*CA -
/// CM(1)*SA`), whose alpha derivatives at fixed body-axis moment
/// (`CRSAX_A`, `CNSAX_A`) join the roll and yaw alpha derivatives. `dir`
/// is AVL's axis sign (see [`stability_rates`]); `rates` must be built
/// with the same `alpha` and `dir`.
// Ported from AVL 3.52 aoutput.f: DERMATS (moment derivatives)
#[must_use]
pub fn moment_derivatives(
    t: &Totals,
    fs: &Freestream,
    rates: &StabilityRates,
    alpha: f64,
    dir: f64,
    refs: References,
) -> MomentDerivatives {
    let ca = alpha.pcos();
    let sa = alpha.psin();
    let cm = t.loads.cm;
    let crsax_a = -cm.x * sa + cm.z * ca;
    let cnsax_a = -cm.z * sa - cm.x * ca;
    let u = &t.derivs.u;
    let crsax_u: [f64; UNITS] = std::array::from_fn(|k| u[k].cm.x * ca + u[k].cm.z * sa);
    let cmsax_u: [f64; UNITS] = std::array::from_fn(|k| u[k].cm.y);
    let cnsax_u: [f64; UNITS] = std::array::from_fn(|k| u[k].cm.z * ca - u[k].cm.x * sa);
    MomentDerivatives {
        cl: signed(derive(&crsax_u, Some(crsax_a), fs, rates, refs), dir),
        cm: derive(&cmsax_u, None, fs, rates, refs),
        cn: signed(derive(&cnsax_u, Some(cnsax_a), fs, rates, refs), dir),
    }
}

/// The two numbers DERMATS ends its listing with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StabilitySummary {
    /// `XNP`: the neutral point's x, `XYZREF(1) - CREF*CM_AL/CL_AL`.
    /// `None` when the lift slope `CL_AL` is exactly zero.
    pub neutral_point: Option<f64>,
    /// `BB`: `Clb Cnr / (Clr Cnb)`, above 1 for a spirally stable
    /// aircraft. `None` when `|CR_RZ*CN_BE|` is not above 0.0001 (AVL
    /// tests the derivatives per unit rate, before the `2/BREF`).
    pub spiral: Option<f64>,
}

impl StabilitySummary {
    /// What the ST file holds where a value is missing: AVL writes
    /// `-1.0E30` there (the screen listing leaves the line out).
    pub const MISSING: f64 = -1.0e30;

    /// The neutral point and the spiral parameter as the ST file has them.
    #[must_use]
    pub fn file_values(&self) -> (f64, f64) {
        (
            self.neutral_point.unwrap_or(Self::MISSING),
            self.spiral.unwrap_or(Self::MISSING),
        )
    }
}

/// DERMATS's neutral point and spiral-stability parameter from AERO's
/// totals `t`, with the same arguments as [`moment_derivatives`]; `xref`
/// is `XYZREF(1)`, the x of the moment reference point the totals are
/// about.
// Ported from AVL 3.52 aoutput.f: DERMATS (XNP, BB)
#[must_use]
pub fn stability_summary(
    t: &Totals,
    fs: &Freestream,
    rates: &StabilityRates,
    alpha: f64,
    xref: f64,
    refs: References,
) -> StabilitySummary {
    let ca = alpha.pcos();
    let sa = alpha.psin();
    let u = &t.derivs.u;
    let cl_u: [f64; UNITS] = std::array::from_fn(|k| u[k].cl);
    let crsax_u: [f64; UNITS] = std::array::from_fn(|k| u[k].cm.x * ca + u[k].cm.z * sa);
    let cmsax_u: [f64; UNITS] = std::array::from_fn(|k| u[k].cm.y);
    let cnsax_u: [f64; UNITS] = std::array::from_fn(|k| u[k].cm.z * ca - u[k].cm.x * sa);
    let cl_al = derive_raw(&cl_u, Some(t.loads.cl_a), fs, rates).alpha;
    let cm_al = derive_raw(&cmsax_u, None, fs, rates).alpha;
    // The alpha derivatives of roll and yaw are not used, so their own
    // alpha terms (`CRSAX_A`, `CNSAX_A`) are left out.
    let cr = derive_raw(&crsax_u, None, fs, rates);
    let cn = derive_raw(&cnsax_u, None, fs, rates);
    StabilitySummary {
        neutral_point: neutral_point(xref, refs.cref, cm_al, cl_al),
        spiral: spiral_parameter(cr.beta, cr.r, cn.beta, cn.r),
    }
}

/// `XNP = XYZREF(1) - CREF*CM_AL/CL_AL`, unless the lift slope is exactly
/// zero.
// Ported from AVL 3.52 aoutput.f: DERMATS (XNP)
pub(crate) fn neutral_point(xref: f64, cref: f64, cm_al: f64, cl_al: f64) -> Option<f64> {
    (cl_al != 0.0).then(|| xref - cref * cm_al / cl_al)
}

/// `BB = CR_BE*CN_RZ / (CR_RZ*CN_BE)` when `|CR_RZ*CN_BE|` is above
/// 0.0001, from the derivatives per unit sideslip and per unit yaw rate.
// Ported from AVL 3.52 aoutput.f: DERMATS (BB)
pub(crate) fn spiral_parameter(cr_be: f64, cr_rz: f64, cn_be: f64, cn_rz: f64) -> Option<f64> {
    ((cr_rz * cn_be).abs() > 0.0001).then(|| cr_be * cn_rz / (cr_rz * cn_be))
}

/// The derivatives by one control deflection or design variable, as the
/// ST output prints them (`CLd*`, `CYd*`, `CDd*`, `Cld*`, `Cmd*`, `Cnd*`,
/// or the `g` ones).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VariableDerivative {
    /// `CLTOT_D(k)`.
    pub cl: f64,
    /// `CYTOT_D(k)`.
    pub cy: f64,
    /// `CDTOT_D(k)`.
    pub cd: f64,
    /// `DIR*CRSAX_D(k)`: roll about the stability axis.
    pub roll: f64,
    /// `CMSAX_D(k)`: pitch.
    pub pitch: f64,
    /// `DIR*CNSAX_D(k)`: yaw about the stability axis.
    pub yaw: f64,
}

/// DERMATS's control and design derivatives from AERO's totals `t`: the
/// force sensitivities as they are, the moments turned to the stability
/// axes at `alpha` (radians) with the sign `dir`. Returns (controls,
/// designs). The Trefftz-plane ones (`CDffd*`, `ed*`) are
/// [`crate::tpforc::FarField`]'s own `d` and `g`.
// Ported from AVL 3.52 aoutput.f: DERMATS (control and design derivatives)
#[must_use]
pub fn variable_derivatives(
    t: &Totals,
    alpha: f64,
    dir: f64,
) -> (Vec<VariableDerivative>, Vec<VariableDerivative>) {
    let ca = alpha.pcos();
    let sa = alpha.psin();
    let one = |x: &LoadsDeriv| VariableDerivative {
        cl: x.cl,
        cy: x.cy,
        cd: x.cd,
        roll: dir * (x.cm.x * ca + x.cm.z * sa),
        pitch: x.cm.y,
        yaw: dir * (x.cm.z * ca - x.cm.x * sa),
    };
    (
        t.derivs.d.iter().map(one).collect(),
        t.derivs.g.iter().map(one).collect(),
    )
}

#[cfg(test)]
mod summary_tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn the_neutral_point_needs_a_lift_slope() {
        assert_eq!(
            neutral_point(0.25, 1.5, -0.6, 4.0),
            Some(0.25 + 1.5 * 0.6 / 4.0)
        );
        assert_eq!(neutral_point(0.25, 1.5, -0.6, 0.0), None);
        assert_eq!(neutral_point(0.25, 1.5, -0.6, -0.0), None);
        // AVL tests for exactly zero: the smallest slope still gives a
        // (huge) number, and a negative slope is as good as a positive one.
        let tiny = neutral_point(0.25, 1.5, -0.6, f64::MIN_POSITIVE).unwrap();
        assert!(tiny > 1e300);
        assert_eq!(
            neutral_point(0.25, 1.5, -0.6, -4.0),
            Some(0.25 - 1.5 * 0.6 / 4.0)
        );
        // No pitching-moment slope: the neutral point is the reference point.
        assert_eq!(neutral_point(0.25, 1.5, 0.0, 4.0), Some(0.25));
    }

    #[test]
    fn the_spiral_parameter_needs_a_product_above_one_ten_thousandth() {
        // Clb Cnr / (Clr Cnb), whatever the signs.
        assert_eq!(
            spiral_parameter(-0.125, 0.25, 0.5, -0.75),
            Some(0.09375 / 0.125)
        );
        assert_eq!(
            spiral_parameter(-0.125, -0.25, 0.5, -0.75),
            Some(-(0.09375 / 0.125))
        );
        // The limit is on |CR_RZ*CN_BE|, strictly above 0.0001.
        let below = 0.0001f64.next_down();
        assert_eq!(spiral_parameter(-0.1, 1.0, below, -0.3), None);
        assert_eq!(spiral_parameter(-0.1, -1.0, below, -0.3), None);
        assert_eq!(spiral_parameter(-0.1, 0.0, 5.0, -0.3), None);
        assert_eq!(spiral_parameter(-0.1, 5.0, 0.0, -0.3), None);
        let above = 0.0001f64.next_up();
        assert!((1.0 * above).abs() > 0.0001);
        assert_eq!(spiral_parameter(2.0, 1.0, above, 3.0), Some(6.0 / above));
        assert_eq!(spiral_parameter(2.0, -1.0, above, 3.0), Some(6.0 / -above));
        assert_eq!(spiral_parameter(2.0, 1.0, 0.0001, 3.0), None);
        // The numerator plays no part in the test.
        assert_eq!(spiral_parameter(0.0, 0.2, 0.05, 0.0), Some(0.0));
        assert_eq!(spiral_parameter(1e9, 1.0, below, 1e9), None);
    }

    #[test]
    fn the_file_holds_avls_number_where_a_value_is_missing() {
        let none = StabilitySummary {
            neutral_point: None,
            spiral: None,
        };
        assert_eq!(none.file_values(), (-1.0e30, -1.0e30));
        let both = StabilitySummary {
            neutral_point: Some(0.5),
            spiral: Some(-2.0),
        };
        assert_eq!(both.file_values(), (0.5, -2.0));
        assert_eq!(StabilitySummary::MISSING.to_bits(), (-1.0e30f64).to_bits());
    }

    proptest! {
        /// Moving the reference point by a distance moves the pitching
        /// moment slope by the lift slope times it, and leaves the
        /// neutral point where it is.
        #[test]
        fn the_neutral_point_does_not_depend_on_the_reference_point(
            xref in -5.0f64..5.0,
            dx in -3.0f64..3.0,
            cref in 0.1f64..4.0,
            cm_al in -3.0f64..3.0,
            cl_al in prop_oneof![0.5f64..8.0, -8.0f64..-0.5],
        ) {
            let here = neutral_point(xref, cref, cm_al, cl_al).unwrap();
            let moved = neutral_point(xref + dx, cref, cm_al + cl_al * dx / cref, cl_al).unwrap();
            prop_assert!((here - moved).abs() <= 1e-12 * (1.0 + here.abs() + dx.abs() + xref.abs()));
        }

        /// The parameter is a ratio: scaling the roll pair or the yaw
        /// pair by a power of two changes nothing while the product stays
        /// above the limit.
        #[test]
        fn the_spiral_parameter_is_a_ratio(
            cr_be in -1.0f64..1.0,
            cr_rz in 0.05f64..1.0,
            cn_be in 0.05f64..1.0,
            cn_rz in -1.0f64..1.0,
            k in 0i32..6,
        ) {
            let f = 2f64.powi(k);
            let base = spiral_parameter(cr_be, cr_rz, cn_be, cn_rz).unwrap();
            prop_assert_eq!(spiral_parameter(cr_be * f, cr_rz * f, cn_be, cn_rz), Some(base));
            prop_assert_eq!(spiral_parameter(cr_be, cr_rz, cn_be * f, cn_rz * f), Some(base));
        }
    }
}
