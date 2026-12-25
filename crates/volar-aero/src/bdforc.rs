//! AVL's body forces (`BDFORC` in aero.f): each body's force and moment
//! from its source line, at a flight state.

use volar_geom::Vec3;
use volar_math::Portable;

use crate::body::BodyLine;
use crate::gamsum::Flow;
use crate::sfforc::{LoadsDeriv, References};
use crate::unit::{UNITS, cross};

/// One body's force and moment, referred to `SREF`, `CREF`, `BREF`
/// (moments about `XYZREF`), and its segments' loading.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyForce {
    /// `CFBDY`: body-axis force.
    pub cf: Vec3,
    /// `CMBDY`: body-axis moment about `XYZREF`; roll and yaw over
    /// `BREF`, pitch over `CREF`.
    pub cm: Vec3,
    /// `CLBDY`: stability-axis lift.
    pub cl: f64,
    /// `CDBDY`: stability-axis drag.
    pub cd: f64,
    /// `CYBDY`: side force.
    pub cy: f64,
    /// `DCPB(1:3, l)` for each segment `l` (from node `l` to `l + 1`).
    pub dcp: Vec<Vec3>,
    /// `CFBDY_U`, `CMBDY_U`, `CLBDY_U`, `CDBDY_U`, `CYBDY_U`: the
    /// sensitivities to the six unit components (u, v, w, p, q, r). AVL
    /// keeps them only in BDFORC's locals and adds them to the totals.
    pub u: [LoadsDeriv; UNITS],
}

/// BDFORC for one body: `line` is its source line (SRDSET's nodes and
/// radii) and `sources[l]` the source strength `SRC` of segment `l` at the
/// flight state (GAMSUM, [`crate::gamsum::body_strengths`]). `beta` is
/// `sqrt(1 - Mach^2)`, `alpha` the angle of attack (radians).
///
/// The unit sensitivities use the line's own unit strengths
/// (`line.strengths[l][iu].source`, AVL's `SRC_U`; a segment without six
/// of them counts as zero). As in AVL, the effective velocity's
/// sensitivities are not divided by `beta`, although the velocity itself
/// is (`VEFF_U(K,K) = 1`): at Mach > 0 they are not the exact derivatives.
///
/// # Panics
/// If `sources` is shorter than the body's segment count.
// Ported from AVL 3.52 aero.f: BDFORC (values and unit sensitivities)
#[must_use]
pub fn body_force(
    line: &BodyLine,
    sources: &[f64],
    beta: f64,
    flow: &Flow,
    alpha: f64,
    xyzref: [f64; 3],
    refs: References,
) -> BodyForce {
    let nseg = line.nodes.len().saturating_sub(1);
    assert!(sources.len() >= nseg, "one source strength per segment");
    let sina = alpha.psin();
    let cosa = alpha.pcos();
    let (sref, cref, bref) = (refs.sref, refs.cref, refs.bref);
    let mut out = BodyForce {
        cf: Vec3::ZERO,
        cm: Vec3::ZERO,
        cl: 0.0,
        cd: 0.0,
        cy: 0.0,
        dcp: Vec::with_capacity(nseg),
        u: [LoadsDeriv::ZERO; UNITS],
    };
    for (l, &src) in sources.iter().take(nseg).enumerate() {
        let (p1, p2) = (line.nodes[l], line.nodes[l + 1]);
        let drl = [(p2.x - p1.x) / beta, p2.y - p1.y, p2.z - p1.z];
        let drlmag = (drl[0] * drl[0] + drl[1] * drl[1] + drl[2] * drl[2]).sqrt();
        let drlmi = if drlmag == 0.0 { 0.0 } else { 1.0 / drlmag };
        let dia = line.radii[l] + line.radii[l + 1];
        let dinv = if dia <= 0.0 { 0.0 } else { 1.0 / dia };
        let esl = [drl[0] * drlmi, drl[1] * drlmi, drl[2] * drlmi];
        let rrot = Vec3::new(
            0.5 * (p2.x + p1.x) - xyzref[0],
            0.5 * (p2.y + p1.y) - xyzref[1],
            0.5 * (p2.z + p1.z) - xyzref[2],
        );
        let vrot = cross(rrot, flow.wrot);
        let veff = [
            (flow.vinf.x + vrot.x) / beta,
            flow.vinf.y + vrot.y,
            flow.vinf.z + vrot.z,
        ];
        // VEFF_U: unit freestream components, then the rotation ones.
        let veff_u: [[f64; 3]; UNITS] = std::array::from_fn(|iu| {
            if iu < 3 {
                std::array::from_fn(|k| if k == iu { 1.0 } else { 0.0 })
            } else {
                let mut w = Vec3::ZERO;
                match iu {
                    3 => w.x = 1.0,
                    4 => w.y = 1.0,
                    _ => w.z = 1.0,
                }
                let v = cross(rrot, w);
                [v.x, v.y, v.z]
            }
        });
        let src_u: [f64; UNITS] = match line.strengths.get(l) {
            Some(s) if s.len() >= UNITS => std::array::from_fn(|iu| s[iu].source),
            _ => [0.0; UNITS],
        };
        let us = veff[0] * esl[0] + veff[1] * esl[1] + veff[2] * esl[2];
        let mut fb = [0.0f64; 3];
        let mut fb_u = [[0.0f64; 3]; UNITS];
        let mut dcp = [0.0f64; 3];
        for k in 0..3 {
            let un = veff[k] - us * esl[k];
            fb[k] = un * src;
            for (iu, vu) in veff_u.iter().enumerate() {
                let un_u = vu[k] - (vu[0] * esl[0] + vu[1] * esl[1] + vu[2] * esl[2]) * esl[k];
                fb_u[iu][k] = un * src_u[iu] + un_u * src;
            }
            dcp[k] = fb[k] * 2.0 * dinv * drlmi;
        }
        out.dcp.push(Vec3::new(dcp[0], dcp[1], dcp[2]));
        let fbv = Vec3::new(fb[0], fb[1], fb[2]);
        let mb = cross(rrot, fbv);
        out.cd += (fb[0] * cosa + fb[2] * sina) * 2.0 / sref;
        out.cy += fb[1] * 2.0 / sref;
        out.cl += (-fb[0] * sina + fb[2] * cosa) * 2.0 / sref;
        out.cf.x += fb[0] * 2.0 / sref;
        out.cf.y += fb[1] * 2.0 / sref;
        out.cf.z += fb[2] * 2.0 / sref;
        out.cm.x += mb.x * 2.0 / sref / bref;
        out.cm.y += mb.y * 2.0 / sref / cref;
        out.cm.z += mb.z * 2.0 / sref / bref;
        for (d, f) in out.u.iter_mut().zip(&fb_u) {
            let mbu = cross(rrot, Vec3::new(f[0], f[1], f[2]));
            d.cd += (f[0] * cosa + f[2] * sina) * 2.0 / sref;
            d.cy += f[1] * 2.0 / sref;
            d.cl += (-f[0] * sina + f[2] * cosa) * 2.0 / sref;
            d.cf.x += f[0] * 2.0 / sref;
            d.cf.y += f[1] * 2.0 / sref;
            d.cf.z += f[2] * 2.0 / sref;
            d.cm.x += mbu.x * 2.0 / sref / bref;
            d.cm.y += mbu.y * 2.0 / sref / cref;
            d.cm.z += mbu.z * 2.0 / sref / bref;
        }
    }
    out
}

/// The bodies' unit sensitivities summed in body order, as BDFORC adds
/// them to `CFTOT_U`, `CMTOT_U`, `CLTOT_U`, `CDTOT_U`, `CYTOT_U` (from zero
/// totals).
// Ported from AVL 3.52 aero.f: BDFORC (add body sensitivities to totals)
#[must_use]
pub fn bodies_total_u(bodies: &[BodyForce]) -> [LoadsDeriv; UNITS] {
    let mut t = [LoadsDeriv::ZERO; UNITS];
    for b in bodies {
        for (a, x) in t.iter_mut().zip(&b.u) {
            a.cd += x.cd;
            a.cy += x.cy;
            a.cl += x.cl;
            a.cf.x += x.cf.x;
            a.cf.y += x.cf.y;
            a.cf.z += x.cf.z;
            a.cm.x += x.cm.x;
            a.cm.y += x.cm.y;
            a.cm.z += x.cm.z;
        }
    }
    t
}

/// Each segment's force of one body per unit dynamic pressure (BDFORC's
/// `FB` times 2), geometry axes, with the segment's midpoint, where
/// BDFORC takes its moment: `sum` of these is `CFBDY * SREF`, and of
/// their moments about `xyzref` `CMBDY * SREF` times `BREF` or `CREF`.
/// Arguments as [`body_force`].
// Ported from AVL 3.52 aero.f: BDFORC (FB per segment)
#[must_use]
pub fn body_segment_forces(
    line: &BodyLine,
    sources: &[f64],
    beta: f64,
    flow: &Flow,
    xyzref: [f64; 3],
) -> Vec<(Vec3, Vec3)> {
    let nseg = line.nodes.len().saturating_sub(1);
    assert!(sources.len() >= nseg, "one source strength per segment");
    let mut out = Vec::with_capacity(nseg);
    for (l, &src) in sources.iter().take(nseg).enumerate() {
        let (p1, p2) = (line.nodes[l], line.nodes[l + 1]);
        let drl = [(p2.x - p1.x) / beta, p2.y - p1.y, p2.z - p1.z];
        let drlmag = (drl[0] * drl[0] + drl[1] * drl[1] + drl[2] * drl[2]).sqrt();
        let drlmi = if drlmag == 0.0 { 0.0 } else { 1.0 / drlmag };
        let esl = [drl[0] * drlmi, drl[1] * drlmi, drl[2] * drlmi];
        let mid = Vec3::new(
            0.5 * (p2.x + p1.x),
            0.5 * (p2.y + p1.y),
            0.5 * (p2.z + p1.z),
        );
        let rrot = Vec3::new(mid.x - xyzref[0], mid.y - xyzref[1], mid.z - xyzref[2]);
        let vrot = cross(rrot, flow.wrot);
        let veff = [
            (flow.vinf.x + vrot.x) / beta,
            flow.vinf.y + vrot.y,
            flow.vinf.z + vrot.z,
        ];
        let us = veff[0] * esl[0] + veff[1] * esl[1] + veff[2] * esl[2];
        let fb: [f64; 3] = std::array::from_fn(|k| (veff[k] - us * esl[k]) * src);
        out.push((mid, Vec3::new(fb[0] * 2.0, fb[1] * 2.0, fb[2] * 2.0)));
    }
    out
}

/// [`body_force`] for every body: `sources[b][l]` is body `b`'s segment
/// `l` source strength.
///
/// # Panics
/// If `sources` does not hold one list per body.
// Ported from AVL 3.52 aero.f: BDFORC (loop over bodies)
#[must_use]
pub fn body_forces(
    lines: &[BodyLine],
    sources: &[Vec<f64>],
    beta: f64,
    flow: &Flow,
    alpha: f64,
    xyzref: [f64; 3],
    refs: References,
) -> Vec<BodyForce> {
    assert_eq!(lines.len(), sources.len(), "one source list per body");
    lines
        .iter()
        .zip(sources)
        .map(|(line, s)| body_force(line, s, beta, flow, alpha, xyzref, refs))
        .collect()
}
