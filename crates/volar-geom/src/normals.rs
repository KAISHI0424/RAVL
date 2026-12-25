//! AVL's `ENCALC`: the strip axes and the normal vectors of the vortex
//! lattice, from the vortices `MAKESURF` and `SDUPL` place.

use crate::Vec3;
use crate::strips::Vortex;
use volar_math::Portable;

/// AVL's default chordwise fraction of the strip axis (`SAXFR`, set to 0.25
/// by AVL's main program; `OPER`'s option can move it within 0..1).
// Ported from AVL 3.52 avl.f: DEFINI (SAXFR)
pub const SAXFR: f64 = 0.25;

/// What OPER's `O` menu `S` item stores for a typed `x`: `MAX(0, MIN(1,
/// x))`, so a NaN becomes 1 (gfortran's `MIN(1.0, NaN)` is 1, as for the
/// core sizes, T783).
// Ported from AVL 3.52 aoper.f: OPTGET (S)
#[must_use]
pub fn clamp_span_axis(x: f64) -> f64 {
    0.0_f64.max(1.0_f64.min(x))
}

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

/// The normal vectors of one vortex element, as `ENCALC` sets them with no
/// control or design deflection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VortexNormals {
    /// Unit normal at the control point (`ENC`).
    pub enc: Vec3,
    /// Unit normal at the vortex (`ENV`).
    pub env: Vec3,
}

/// The normals of a strip's vortices: each is the cross product of the
/// chord direction, tilted by the strip's incidence `ainc` minus the camber
/// slope's angle (`SLOPEC` at the control point, `SLOPEV` at the vortex),
/// with the bound leg's direction, normalised; where that product is zero,
/// the strip's Trefftz-plane normal `(0, ENSY, ENSZ)` instead.
///
/// `design_terms` are the strip's `AINC_G * DELDES` per design variable,
/// added to the angle one by one as AVL does (zeros for no deflection; T265
/// gives the rest). `slopes` holds each vortex's `[SLOPEC, SLOPEV]`
/// ([`crate::strips::surface_camber_slopes`]).
///
/// AVL 3.52 does not turn `ENC` and `ENV` by a control deflection: those
/// lines are commented out in ENCALC, and deflections act only through
/// `ENC_D` and `ENV_D` (T264).
///
/// # Panics
/// If `slopes` is shorter than `vortices`.
// Ported from AVL 3.52 amake.f: ENCALC (lines 1033-1137: EB, EC, ENC, ENV)
pub fn vortex_normals(
    ainc: f64,
    design_terms: &[f64],
    axes: &StripAxes,
    vortices: &[Vortex],
    slopes: &[[f64; 2]],
) -> Vec<VortexNormals> {
    let es = Vec3::new(0.0, axes.ensy, axes.ensz);
    vortices
        .iter()
        .zip(slopes)
        .map(|(v, s)| {
            let d = v.rv2 - v.rv1;
            let emag = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
            let eb = Vec3::new(d.x / emag, d.y / emag, d.z / emag);
            let normal = |slope: f64| {
                let mut ang = ainc - slope.patan();
                for t in design_terms {
                    ang += t;
                }
                let (sinc, cosc) = (ang.psin(), ang.pcos());
                let ec = Vec3::new(cosc, -sinc * es.y, -sinc * es.z);
                let c = ec.cross(eb);
                let m = (c.x * c.x + c.y * c.y + c.z * c.z).sqrt();
                if m != 0.0 {
                    Vec3::new(c.x / m, c.y / m, c.z / m)
                } else {
                    es
                }
            };
            VortexNormals {
                enc: normal(s[0]),
                env: normal(s[1]),
            }
        })
        .collect()
}

/// The control derivatives of a strip's normals (`ENC_D`, `ENV_D`): per
/// vortex and control variable, how `ENC` and `ENV` turn per degree of the
/// control variable: the normal's part across the hinge axis (`VHINGE`),
/// turned about it (`VHINGE` x that part), times `DTR * DCONTROL`. Zero
/// where the vortex is not on the control (`DCONTROL` 0).
///
/// `controls` is the strip's control data ([`crate::strips::surface_controls`]
/// or [`crate::strips::image_controls`]), `normals` its vortices' normals
/// ([`vortex_normals`]). The result is `[ENC_D, ENV_D]` per vortex, then
/// per control variable.
///
/// # Panics
/// If `controls` has fewer vortices than `normals`.
// Ported from AVL 3.52 amake.f: ENCALC (lines 1038-1045 and 1139-1178: ENC_D, ENV_D)
pub fn normal_derivatives(
    normals: &[VortexNormals],
    controls: &crate::strips::StripControls,
) -> Vec<Vec<[Vec3; 2]>> {
    let turn = |n: Vec3, vh: Vec3, a: f64| {
        let endot = n.x * vh.x + n.y * vh.y + n.z * vh.z;
        let ep = Vec3::new(n.x - endot * vh.x, n.y - endot * vh.y, n.z - endot * vh.z);
        let eq = vh.cross(ep);
        // ENC_D starts at 0 and AVL adds to it (so -0 becomes +0).
        Vec3::new(0.0 + eq.x * a, 0.0 + eq.y * a, 0.0 + eq.z * a)
    };
    normals
        .iter()
        .zip(&controls.deflection)
        .map(|(nv, d)| {
            controls
                .controls
                .iter()
                .zip(d)
                .map(|(c, &dc)| {
                    if dc == 0.0 {
                        [Vec3::ZERO, Vec3::ZERO]
                    } else {
                        let a = crate::placement::DTR * dc;
                        [turn(nv.enc, c.hinge, a), turn(nv.env, c.hinge, a)]
                    }
                })
                .collect()
        })
        .collect()
}

/// A strip's design terms for [`vortex_normals`] and
/// [`design_derivatives`]: each variable's incidence sensitivity times its
/// deflection (`AINC_G * DELDES`), in AVL's order. ENCALC adds them to the
/// angle one by one, so the order matters to the last bit.
///
/// # Panics
/// If `deldes` is shorter than `ainc_g`.
// Ported from AVL 3.52 amake.f: ENCALC (lines 1072-1075 and 1117-1120: AINC_G * DELDES)
pub fn design_terms(ainc_g: &[f64], deldes: &[f64]) -> Vec<f64> {
    assert!(deldes.len() >= ainc_g.len(), "one deflection per variable");
    ainc_g.iter().zip(deldes).map(|(g, d)| g * d).collect()
}

/// The design sensitivities of a strip's normals (`ENC_G`, `ENV_G`): per
/// vortex and design variable, how `ENC` and `ENV` turn per unit of the
/// variable, from the strip's incidence sensitivities `ainc_g`
/// ([`crate::strips::surface_design_gradients`]). The arguments before
/// `ainc_g` are those of [`vortex_normals`]. The result is
/// `[ENC_G, ENV_G]` per vortex, then per design variable; zero where the
/// normal fell back to the strip's Trefftz-plane normal.
///
/// As in AVL 3.52, `ENV_G` takes the normal's stretch from `ENC`, not
/// `ENV` (`EMAG_G = ENC . d(EC x EB)` in both blocks), so it is exact only
/// where the two normals agree (no camber-slope difference).
///
/// # Panics
/// If `slopes` is shorter than `vortices`.
// Ported from AVL 3.52 amake.f: ENCALC (lines 1083-1104 and 1128-1149: EC_G, ECXB_G, EMAG_G, ENC_G, ENV_G)
pub fn design_derivatives(
    ainc: f64,
    design_terms: &[f64],
    ainc_g: &[f64],
    axes: &StripAxes,
    vortices: &[Vortex],
    slopes: &[[f64; 2]],
) -> Vec<Vec<[Vec3; 2]>> {
    let es = Vec3::new(0.0, axes.ensy, axes.ensz);
    let normals = vortex_normals(ainc, design_terms, axes, vortices, slopes);
    vortices
        .iter()
        .zip(slopes)
        .zip(&normals)
        .map(|((v, s), nv)| {
            let d = v.rv2 - v.rv1;
            let emag = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
            let eb = Vec3::new(d.x / emag, d.y / emag, d.z / emag);
            // Per normal: SINC, COSC and the length of EC x EB.
            let tilt = |slope: f64| {
                let mut ang = ainc - slope.patan();
                for t in design_terms {
                    ang += t;
                }
                let (sinc, cosc) = (ang.psin(), ang.pcos());
                let ec = Vec3::new(cosc, -sinc * es.y, -sinc * es.z);
                let c = ec.cross(eb);
                (sinc, cosc, (c.x * c.x + c.y * c.y + c.z * c.z).sqrt())
            };
            let (c, w) = (tilt(s[0]), tilt(s[1]));
            let enc = nv.enc;
            let grad = |(sinc, cosc, m): (f64, f64, f64), n: Vec3, g: f64| {
                if m == 0.0 {
                    return Vec3::ZERO;
                }
                let ec_g = Vec3::new(-sinc * g, -cosc * es.y * g, -cosc * es.z * g);
                let x = ec_g.cross(eb);
                let emag_g = enc.x * x.x + enc.y * x.y + enc.z * x.z;
                Vec3::new(
                    (x.x - n.x * emag_g) / m,
                    (x.y - n.y * emag_g) / m,
                    (x.z - n.z * emag_g) / m,
                )
            };
            ainc_g
                .iter()
                .map(|&g| [grad(c, nv.enc, g), grad(w, nv.env, g)])
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vortex(rv1: Vec3, rv2: Vec3) -> Vortex {
        Vortex {
            rv1,
            rv2,
            rv: (rv1 + rv2) * 0.5,
            rc: (rv1 + rv2) * 0.5,
            rs: Vec3::ZERO,
            dxv: 1.0,
            chordv: 1.0,
        }
    }

    /// A bound leg along x with no tilt: the chord direction is parallel to
    /// it, the cross product is zero, and AVL takes the strip's
    /// Trefftz-plane normal instead.
    #[test]
    fn parallel_chord_and_leg_fall_back_to_the_strip_normal() {
        let axes = StripAxes {
            ess: Vec3::Y,
            ensy: 0.6,
            ensz: 0.8,
            sref: Vec3::ZERO,
        };
        let v = [vortex(Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0))];
        let n = vortex_normals(0.0, &[], &axes, &v, &[[0.0, 0.0]]);
        assert_eq!(n[0].enc, Vec3::new(0.0, 0.6, 0.8));
        assert_eq!(n[0].env, Vec3::new(0.0, 0.6, 0.8));
        // A flat strip along y: the normal is +z for no incidence, and the
        // incidence tilts it aft (x = sin(ainc)) and the camber slope tilts
        // it back.
        let flat = StripAxes {
            ess: Vec3::Y,
            ensy: 0.0,
            ensz: 1.0,
            sref: Vec3::ZERO,
        };
        let v = [vortex(Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0))];
        let n = vortex_normals(0.0, &[], &flat, &v, &[[0.0, 0.0]]);
        assert_eq!(n[0].enc, Vec3::new(0.0, 0.0, 1.0));
        let up = vortex_normals(0.1, &[], &flat, &v, &[[0.0, 0.1f64.ptan()]]);
        assert!((up[0].enc.x - 0.1f64.psin()).abs() < 1e-15 && up[0].env.x.abs() < 1e-15);
        // Where a normal falls back, its design sensitivity is zero.
        let v = [vortex(Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0))];
        let g = design_derivatives(0.0, &[0.0], &[1.0], &axes, &v, &[[0.0, 0.0]]);
        assert_eq!(g, vec![vec![[Vec3::ZERO, Vec3::ZERO]]]);
        let v = [vortex(Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0))];
        // A flat strip: d(ENC)/d(angle) is (cos, 0, -sin) at angle 0.1.
        let g = design_derivatives(0.1, &[0.0], &[2.0], &flat, &v, &[[0.0, 0.0]]);
        let want = Vec3::new(2.0 * 0.1f64.pcos(), 0.0, -2.0 * 0.1f64.psin());
        assert!((g[0][0][0] - want).length() < 1e-15 && (g[0][0][1] - want).length() < 1e-15);
        // A design term adds to the angle like the incidence.
        let d = vortex_normals(0.0, &[0.05, 0.05], &flat, &v, &[[0.0, 0.0]]);
        let i = vortex_normals(0.1, &[], &flat, &v, &[[0.0, 0.0]]);
        assert!((d[0].enc - i[0].enc).length() < 1e-15);
    }
}
