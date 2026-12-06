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
