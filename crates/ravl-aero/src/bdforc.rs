//! AVL's body forces (`BDFORC` in aero.f): each body's force and moment
//! from its source line, at a flight state.

use ravl_geom::Vec3;

use crate::body::BodyLine;
use crate::gamsum::Flow;
use crate::sfforc::References;
use crate::unit::cross;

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
}

/// BDFORC for one body: `line` is its source line (SRDSET's nodes and
/// radii) and `sources[l]` the source strength `SRC` of segment `l` at the
/// flight state (GAMSUM, [`crate::gamsum::body_strengths`]). `beta` is
/// `sqrt(1 - Mach^2)`, `alpha` the angle of attack (radians).
///
/// # Panics
/// If `sources` is shorter than the body's segment count.
// Ported from AVL 3.52 aero.f: BDFORC (values)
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
    let sina = alpha.sin();
    let cosa = alpha.cos();
    let (sref, cref, bref) = (refs.sref, refs.cref, refs.bref);
    let mut out = BodyForce {
        cf: Vec3::ZERO,
        cm: Vec3::ZERO,
        cl: 0.0,
        cd: 0.0,
        cy: 0.0,
        dcp: Vec::with_capacity(nseg),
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
        let us = veff[0] * esl[0] + veff[1] * esl[1] + veff[2] * esl[2];
        let mut fb = [0.0f64; 3];
        let mut dcp = [0.0f64; 3];
        for k in 0..3 {
            let un = veff[k] - us * esl[k];
            fb[k] = un * src;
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
    }
    out
}

/// [`body_force`] for every body: `sources[b][l]` is body `b`'s segment
/// `l` source strength.
///
/// # Panics
/// If `sources` does not hold one list per body.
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
