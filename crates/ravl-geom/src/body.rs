//! Slender bodies as AVL's `MAKEBODY` builds them (`amake.f`): source-line
//! nodes and radii along a body's thread line.

use crate::Vec3;
use crate::airfoil::Camber;
use crate::interp::akima;
use crate::mesh::BodyNode;
use crate::spacing::spacer;

/// The most nodes AVL gives one body (`KLMAX` in `MAKEBODY`).
pub const BODY_NODE_LIMIT: usize = 101;

/// A body's source-line nodes, from [`body_nodes`].
#[derive(Debug, Clone, PartialEq)]
pub struct BodyNodes {
    /// The nodes, nose to tail (`RL`, `RADL`).
    pub nodes: Vec<BodyNode>,
    /// The `Nbody` asked for, if it was more than [`BODY_NODE_LIMIT`]: AVL
    /// then prints "MAKEBODY: Array overflow. Increase KLMAX to N" and uses
    /// the limit.
    pub capped_from: Option<usize>,
}

/// The source-line nodes of a body with thread line `thread` (from
/// [`crate::airfoil::body_thread_line`]), as AVL's `MAKEBODY` places them:
/// `n_body` nodes (at most [`BODY_NODE_LIMIT`]) spaced along the thread
/// line's x range by [`spacer`] with `b_space`, the end fractions pinned to 0
/// and 1. At each node the thread line's height and thickness come from
/// [`akima`], then the body's `scale` and `translate` are applied:
///
/// - x = translate.x + scale.x * x, y = translate.y, z = translate.z + scale.z * height;
/// - radius = sqrt(scale.y * scale.z) * thickness / 2 (NaN if the product is
///   negative, as in AVL).
///
/// With `n_body = 1` the single node sits at the tail (AVL pins the first
/// fraction to 0, then the last, the same one, to 1). `n_body = 0` gives no
/// nodes.
///
/// # Panics
/// If the thread line has no points.
// Ported from AVL 3.52 amake.f: MAKEBODY
pub fn body_nodes(
    thread: &Camber,
    n_body: usize,
    b_space: f64,
    scale: [f64; 3],
    translate: [f64; 3],
) -> BodyNodes {
    let capped_from = (n_body > BODY_NODE_LIMIT).then_some(n_body);
    let nvb = n_body.min(BODY_NODE_LIMIT);
    if nvb == 0 {
        return BodyNodes {
            nodes: Vec::new(),
            capped_from,
        };
    }
    let mut xpt = spacer(nvb, b_space);
    xpt[0] = 0.0;
    xpt[nvb - 1] = 1.0;
    let (xbod, ybod, tbod) = (&thread.x, &thread.y, &thread.t);
    let nbod = xbod.len();
    let nodes = xpt
        .iter()
        .map(|&f| {
            let xvb = xbod[0] + (xbod[nbod - 1] - xbod[0]) * f;
            let (yvb, _) = akima(xbod, ybod, xvb);
            let (tvb, _) = akima(xbod, tbod, xvb);
            BodyNode {
                point: Vec3::new(
                    translate[0] + scale[0] * xvb,
                    translate[1],
                    translate[2] + scale[2] * yvb,
                ),
                radius: (scale[1] * scale[2]).sqrt() * 0.5 * tvb,
            }
        })
        .collect();
    BodyNodes { nodes, capped_from }
}

/// A body's size, from [`body_size`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodySize {
    /// Length along x, from the first to the last node in x (`ELBDY`).
    pub length: f64,
    /// Surface area of the cones between the nodes (`SRFBDY`).
    pub surface_area: f64,
    /// Volume of the cones between the nodes (`VOLBDY`).
    pub volume: f64,
}

/// The length, surface area and volume of a body with these source-line
/// nodes, as AVL's `MAKEBODY` sums them: each pair of neighbouring nodes is a
/// truncated cone of length |dx| between the two radii. The length is the
/// nodes' x range. With fewer than 2 nodes everything is 0 (AVL reads the
/// first node's x, or for no nodes an unused array entry).
// Ported from AVL 3.52 amake.f: MAKEBODY
pub fn body_size(nodes: &[BodyNode]) -> BodySize {
    // Fortran: PI = 4.0*ATAN(1.0), exactly the f64 nearest pi.
    let pi = std::f64::consts::PI;
    let (mut volb, mut srfb) = (0.0, 0.0);
    let Some(first) = nodes.first() else {
        return BodySize {
            length: 0.0,
            surface_area: 0.0,
            volume: 0.0,
        };
    };
    let (mut xbmn, mut xbmx) = (first.point.x, first.point.x);
    for w in nodes.windows(2) {
        let (x0, x1) = (w[0].point.x, w[1].point.x);
        let dx = (x1 - x0).abs();
        let (r0, r1) = (w[0].radius, w[1].radius);
        let dvol = pi * dx * (r0 * r0 + r0 * r1 + r1 * r1) / 3.0;
        let ds = ((r0 - r1) * (r0 - r1) + dx * dx).sqrt();
        let dsrf = pi * ds * (r0 + r1);
        srfb += dsrf;
        volb += dvol;
        xbmn = xbmn.min(x0).min(x1);
        xbmx = xbmx.max(x0).max(x1);
    }
    BodySize {
        length: xbmx - xbmn,
        surface_area: srfb,
        volume: volb,
    }
}
