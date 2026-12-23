//! Velocity induced by a body's source and doublet line segments (AVL's
//! slender-body model).

use rayon::prelude::*;
use volar_geom::Vec3;
use volar_geom::body::BodyLayout;

use crate::influence::ImagePlanes;
use crate::vortex::PI4INV;

/// Velocity at a point from one source+doublet line segment of unit strength.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceDoubletVelocity {
    /// Velocity from a unit line source (AVL's `UVWS`).
    pub source: Vec3,
    /// `doublet[k][j]`: velocity component `k` from a unit line doublet along
    /// axis `j` (AVL's `UVWD(K,J)`).
    pub doublet: [[f64; 3]; 3],
}

/// Velocity at `p` induced by a line segment from `a` to `b` carrying a unit
/// source and unit doublets along x, y and z, with a finite core of radius
/// `rcore`.
///
/// `beta` = sqrt(1 - Mach^2) is the Prandtl-Glauert factor: x distances are
/// divided by it, and so is the x velocity. As in AVL there is no guard: a
/// point on the segment's line with `rcore = 0`, or a segment of zero length,
/// gives NaN or infinite values.
// Ported from AVL 3.52 aic.f: SRDVELC
pub fn srdvelc(p: Vec3, a: Vec3, b: Vec3, beta: f64, rcore: f64) -> SourceDoubletVelocity {
    let r1 = [(a.x - p.x) / beta, a.y - p.y, a.z - p.z];
    let r2 = [(b.x - p.x) / beta, b.y - p.y, b.z - p.z];

    let rcsq = rcore * rcore;

    let r1sq = r1[0] * r1[0] + r1[1] * r1[1] + r1[2] * r1[2];
    let r2sq = r2[0] * r2[0] + r2[1] * r2[1] + r2[2] * r2[2];

    let r1sqeps = r1sq + rcsq;
    let r2sqeps = r2sq + rcsq;

    let r1eps = r1sqeps.sqrt();
    let r2eps = r2sqeps.sqrt();

    let rdr = r1[0] * r2[0] + r1[1] * r2[1] + r1[2] * r2[2];
    let rxr = [
        r1[1] * r2[2] - r1[2] * r2[1],
        r1[2] * r2[0] - r1[0] * r2[2],
        r1[0] * r2[1] - r1[1] * r2[0],
    ];

    let xdx = rxr[0] * rxr[0] + rxr[1] * rxr[1] + rxr[2] * rxr[2];

    let all = r1sq + r2sq - 2.0 * rdr;

    let den = rcsq * all + xdx;

    let ai1 = ((rdr + rcsq) / r1eps - r2eps) / den;
    let ai2 = ((rdr + rcsq) / r2eps - r1eps) / den;

    let r1eps3 = r1eps * r1eps * r1eps;
    let r2eps3 = r2eps * r2eps * r2eps;

    // Velocity components for a unit source and unit doublets.
    let mut uvws = [0.0; 3];
    let mut uvwd = [[0.0; 3]; 3];
    for k in 0..3 {
        uvws[k] = r1[k] * ai1 + r2[k] * ai2;

        let rr1 = (r1[k] + r2[k]) / r1eps - r1[k] * (rdr + rcsq) / r1eps3 - r2[k] / r2eps;
        let rr2 = (r1[k] + r2[k]) / r2eps - r2[k] * (rdr + rcsq) / r2eps3 - r1[k] / r1eps;

        let rrt = 2.0 * r1[k] * (r2sq - rdr) + 2.0 * r2[k] * (r1sq - rdr);

        let aj1 = (rr1 - ai1 * rrt) / den;
        let aj2 = (rr2 - ai2 * rrt) / den;

        for j in 0..3 {
            uvwd[k][j] = -aj1 * r1[j] - aj2 * r2[j];
        }

        uvwd[k][k] = uvwd[k][k] - ai1 - ai2;
    }

    let source = Vec3::new(uvws[0] * PI4INV / beta, uvws[1] * PI4INV, uvws[2] * PI4INV);
    for d in &mut uvwd[0] {
        *d = *d * PI4INV / beta;
    }
    for d in uvwd[1..].iter_mut().flatten() {
        *d *= PI4INV;
    }
    SourceDoubletVelocity {
        source,
        doublet: uvwd,
    }
}

/// Source and doublet strength of one body-line segment for one unit
/// freestream component (AVL's `SRC_U(L,IU)` and `DBL_U(1:3,L,IU)`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SegmentStrength {
    /// Source strength.
    pub source: f64,
    /// Doublet strength along x, y and z.
    pub doublet: [f64; 3],
}

/// One body's source+doublet line: nodes, body radius at each node, and the
/// strengths of each segment (from node `l` to `l + 1`) per unit freestream
/// component.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BodyLine {
    /// Node positions (AVL's `RL`).
    pub nodes: Vec<Vec3>,
    /// Body radius at each node (AVL's `RADL`).
    pub radii: Vec<f64>,
    /// `strengths[l][iu]`: segment `l`, unit component `iu`. Entries past
    /// the last segment are ignored, as in AVL.
    pub strengths: Vec<Vec<SegmentStrength>>,
}

/// The velocity at each point per unit freestream component, induced by the
/// source+doublet lines of all `bodies`: entry `i * nu + iu` is AVL's
/// `WC_U(1:3, i, iu)`.
///
/// `beta` = sqrt(1 - Mach^2). Each segment gets a core: `srcore` times the
/// segment's mean radius (rms of its end radii) when `srcore` > 0, otherwise
/// `srcore` times its length (so 0 gives no core).
///
/// With image `planes`, each segment also acts through its mirror image in
/// y = `ysym` (weighted by `iysym`), in z = `zsym` (weighted by `izsym`) and,
/// with both, in both (weighted by their product); a doublet's component
/// normal to the mirror plane changes sign in the image.
// Ported from AVL 3.52 aic.f: VSRD
pub fn vsrd(
    beta: f64,
    planes: &ImagePlanes,
    srcore: f64,
    bodies: &[BodyLine],
    points: &[Vec3],
    nu: usize,
) -> Vec<Vec3> {
    let lines = SourceLines::new(beta, planes, srcore, bodies, nu);
    let mut w = vec![Vec3::ZERO; points.len() * nu];
    if nu > 0 {
        for (row, &p) in w.chunks_mut(nu).zip(points) {
            lines.fill_row(p, row);
        }
    }
    w
}

/// [`vsrd`] with the points computed in parallel with `rayon`. Each point's
/// velocities are summed by the same code in the same order as in [`vsrd`],
/// so the result is bit-identical to it.
pub fn vsrd_par(
    beta: f64,
    planes: &ImagePlanes,
    srcore: f64,
    bodies: &[BodyLine],
    points: &[Vec3],
    nu: usize,
) -> Vec<Vec3> {
    let lines = SourceLines::new(beta, planes, srcore, bodies, nu);
    let mut w = vec![Vec3::ZERO; points.len() * nu];
    if nu > 0 {
        w.par_chunks_mut(nu)
            .zip(points.par_iter())
            .for_each(|(row, &p)| lines.fill_row(p, row));
    }
    w
}

/// One segment of a body line, with its core size, as [`vsrd`] uses it.
struct Segment<'a> {
    n1: Vec3,
    n2: Vec3,
    rcore: f64,
    strengths: &'a [SegmentStrength],
}

/// The inputs of [`vsrd`] that every point shares: all bodies' segments in
/// AVL's order (body by body, nose to tail).
struct SourceLines<'a> {
    beta: f64,
    planes: &'a ImagePlanes,
    segments: Vec<Segment<'a>>,
}

impl<'a> SourceLines<'a> {
    fn new(
        beta: f64,
        planes: &'a ImagePlanes,
        srcore: f64,
        bodies: &'a [BodyLine],
        nu: usize,
    ) -> Self {
        let mut segments = Vec::new();
        for body in bodies {
            for l in 0..body.nodes.len().saturating_sub(1) {
                let (n1, n2) = (body.nodes[l], body.nodes[l + 1]);
                let (r1, r2) = (body.radii[l], body.radii[l + 1]);
                let ravg = (0.5 * (r2 * r2 + r1 * r1)).sqrt();
                let dx = n2.x - n1.x;
                let dy = n2.y - n1.y;
                let dz = n2.z - n1.z;
                let rlavg = (dx * dx + dy * dy + dz * dz).sqrt();
                let rcore = if srcore > 0.0 {
                    srcore * ravg
                } else {
                    srcore * rlavg
                };
                segments.push(Segment {
                    n1,
                    n2,
                    rcore,
                    strengths: &body.strengths[l][..nu],
                });
            }
        }
        Self {
            beta,
            planes,
            segments,
        }
    }

    /// The velocities at point `p` per unit component (`row[iu]`), summed
    /// over the segments in order, each one's real segment before its images.
    fn fill_row(&self, p: Vec3, row: &mut [Vec3]) {
        let planes = self.planes;
        let fysym = f64::from(planes.iysym);
        let fzsym = f64::from(planes.izsym);
        let yoff = 2.0 * planes.ysym;
        let zoff = 2.0 * planes.zsym;
        // Mirror images of a segment's ends.
        let my = |n: Vec3| Vec3::new(n.x, yoff - n.y, n.z);
        let mz = |n: Vec3| Vec3::new(n.x, n.y, zoff - n.z);
        let mut acc = vec![[0.0f64; 3]; row.len()];
        for seg in &self.segments {
            let (n1, n2, rcore) = (seg.n1, seg.n2, seg.rcore);
            // Influence of the real segment.
            let v = srdvelc(p, n1, n2, self.beta, rcore);
            let vs = [v.source.x, v.source.y, v.source.z];
            for (out, s) in acc.iter_mut().zip(seg.strengths) {
                for k in 0..3 {
                    out[k] = out[k]
                        + vs[k] * s.source
                        + v.doublet[k][0] * s.doublet[0]
                        + v.doublet[k][1] * s.doublet[1]
                        + v.doublet[k][2] * s.doublet[2];
                }
            }
            // An image: the doublet signs `sd` and the weight `f`.
            let mut image = |a: Vec3, b: Vec3, sd: [f64; 3], f: f64| {
                let v = srdvelc(p, a, b, self.beta, rcore);
                let vs = [v.source.x, v.source.y, v.source.z];
                for (out, s) in acc.iter_mut().zip(seg.strengths) {
                    for k in 0..3 {
                        out[k] += (vs[k] * s.source
                            + sd[0] * v.doublet[k][0] * s.doublet[0]
                            + sd[1] * v.doublet[k][1] * s.doublet[1]
                            + sd[2] * v.doublet[k][2] * s.doublet[2])
                            * f;
                    }
                }
            };
            if planes.iysym != 0 {
                image(my(n1), my(n2), [1.0, -1.0, 1.0], fysym);
            }
            if planes.izsym != 0 {
                image(mz(n1), mz(n2), [1.0, 1.0, -1.0], fzsym);
                if planes.iysym != 0 {
                    image(my(mz(n1)), my(mz(n2)), [1.0, -1.0, -1.0], fysym * fzsym);
                }
            }
        }
        for (out, [x, y, z]) in row.iter_mut().zip(acc) {
            *out = Vec3::new(x, y, z);
        }
    }
}

/// AVL's pi in SRDSET (`DATA PI / 3.14159265 /`).
#[allow(clippy::approx_constant)] // deliberately AVL's truncated value, not `PI`
const SRDSET_PI: f64 = 3.14159265;

/// The number of unit flow components SRDSET sets strengths for: x, y, z
/// freestream, then rotations about x, y, z (about `xyzref`).
pub const UNIT_COMPONENTS: usize = 6;

/// Set every segment's source and doublet strengths for the 6 unit flow
/// components (`strengths[l][iu]`, one entry per node; the last node's stays
/// zero), from the body lines' nodes and radii.
///
/// A segment's source is the change of its cross-section area times the
/// flow along it; its doublet is twice its mean area times its length times
/// the flow across it. With `iysym = 1`, a body whose first node has
/// y <= 0.001 * BLEN lies on the symmetry plane and gets half its area (its
/// image adds the rest). AVL measures BLEN from the first node to the node
/// one past the body's last: the next body's first node, or for the last
/// body an unused entry, which is x = 0 in a freshly started AVL. VOLAR keeps
/// that rule.
// Ported from AVL 3.52 aic.f: SRDSET
pub fn srdset(beta: f64, xyzref: Vec3, iysym: i32, bodies: &mut [BodyLine]) {
    let next_x: Vec<f64> = (0..bodies.len())
        .map(|b| bodies.get(b + 1).map_or(0.0, |n| n.nodes[0].x))
        .collect();
    srdset_after(beta, xyzref, iysym, bodies, &next_x);
}

/// The body lines of a [`BodyLayout`] (from `volar_geom::body::build_bodies`)
/// with their SRDSET strengths, each body's BLEN read from the node slot
/// after it exactly as AVL reads it: the next body's first node, the stray
/// node BDUPL leaves after an image body, or x = 0 past the last slot.
pub fn srdset_layout(beta: f64, xyzref: Vec3, iysym: i32, layout: &BodyLayout) -> Vec<BodyLine> {
    let mut lines: Vec<BodyLine> = layout
        .bodies
        .iter()
        .map(|b| {
            let nodes = &layout.nodes[b.first_node..b.first_node + b.n_nodes];
            BodyLine {
                nodes: nodes.iter().map(|n| n.point).collect(),
                radii: nodes.iter().map(|n| n.radius).collect(),
                strengths: Vec::new(),
            }
        })
        .collect();
    let after_x: Vec<f64> = layout
        .bodies
        .iter()
        .map(|b| {
            layout
                .nodes
                .get(b.first_node + b.n_nodes)
                .map_or(0.0, |n| n.point.x)
        })
        .collect();
    srdset_after(beta, xyzref, iysym, &mut lines, &after_x);
    lines
}

/// [`srdset`] with `after_x[b]`, the x of the node slot after body `b`'s
/// last node (AVL's `RL(1, LFRST + NL)`), given.
///
/// # Panics
/// If `after_x` is shorter than `bodies`.
pub fn srdset_after(beta: f64, xyzref: Vec3, iysym: i32, bodies: &mut [BodyLine], after_x: &[f64]) {
    assert!(after_x.len() >= bodies.len(), "one after_x per body");
    for (body, &x_after) in bodies.iter_mut().zip(after_x) {
        let nodes = &body.nodes;
        let radii = &body.radii;
        let mut strengths = vec![[SegmentStrength::default(); UNIT_COMPONENTS]; nodes.len()];
        if let Some(first) = nodes.first() {
            // Check for a body on the y-symmetry plane.
            let blen = (x_after - first.x).abs();
            let sdfac = if iysym == 1 && first.y <= 0.001 * blen {
                // The body's y-image will be added on, so use only half the area.
                0.5
            } else {
                1.0
            };
            for l in 0..nodes.len() - 1 {
                let (n1, n2) = (nodes[l], nodes[l + 1]);
                let drl = [(n2.x - n1.x) / beta, n2.y - n1.y, n2.z - n1.z];
                let drlmag = (drl[0] * drl[0] + drl[1] * drl[1] + drl[2] * drl[2]).sqrt();
                let drlmi = if drlmag == 0.0 { 0.0 } else { 1.0 / drlmag };
                // Unit vector along the segment.
                let esl = [drl[0] * drlmi, drl[1] * drlmi, drl[2] * drlmi];

                let (r1, r2) = (radii[l], radii[l + 1]);
                let adel = SRDSET_PI * (r2 * r2 - r1 * r1) * sdfac;
                let aavg = SRDSET_PI * 0.5 * (r2 * r2 + r1 * r1) * sdfac;

                let rlref = [
                    0.5 * (n2.x + n1.x) - xyzref.x,
                    0.5 * (n2.y + n1.y) - xyzref.y,
                    0.5 * (n2.z + n1.z) - xyzref.z,
                ];

                // The freestream and rotation components.
                for (iu, st) in strengths[l].iter_mut().enumerate() {
                    let mut urel = [0.0; 3];
                    if iu < 3 {
                        urel[iu] = 1.0;
                    } else {
                        let mut wrot = [0.0; 3];
                        wrot[iu - 3] = 1.0;
                        // CROSS(RLREF, WROT, UREL)
                        urel = [
                            rlref[1] * wrot[2] - rlref[2] * wrot[1],
                            rlref[2] * wrot[0] - rlref[0] * wrot[2],
                            rlref[0] * wrot[1] - rlref[1] * wrot[0],
                        ];
                    }
                    urel[0] /= beta;

                    // U.es, and the velocity in the normal plane, U - (U.es) es.
                    let us = urel[0] * esl[0] + urel[1] * esl[1] + urel[2] * esl[2];
                    let un = [
                        urel[0] - us * esl[0],
                        urel[1] - us * esl[1],
                        urel[2] - us * esl[2],
                    ];

                    // Total source and doublet strength of the segment.
                    st.source = adel * us;
                    st.doublet = [
                        aavg * un[0] * drlmag * 2.0,
                        aavg * un[1] * drlmag * 2.0,
                        aavg * un[2] * drlmag * 2.0,
                    ];
                }
            }
        }
        body.strengths = strengths.into_iter().map(|s| s.to_vec()).collect();
    }
}
