//! Velocity induced by a body's source and doublet line segments (AVL's
//! slender-body model).

use ravl_geom::Vec3;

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
