//! Slender bodies as AVL's `MAKEBODY` builds them (`amake.f`): source-line
//! nodes and radii along a body's thread line.

use crate::Vec3;
use crate::airfoil::Camber;
use crate::interp::akima;
use crate::mesh::{Body, BodyNode};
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
    BodyNodes {
        nodes: body_nodes_at(thread, &xpt, scale, translate),
        capped_from,
    }
}

/// Body nodes at the given fractions of the thread line's x range (0 the
/// nose, 1 the tail), placed as [`body_nodes`] places each of its nodes,
/// with no limit on the count (task T662: `volar stl` bodies at a chosen
/// resolution). [`body_nodes`] is this at its spaced fractions.
///
/// # Panics
/// If the thread line has no points.
// Ported from AVL 3.52 amake.f: MAKEBODY (node placement, one node)
pub fn body_nodes_at(
    thread: &Camber,
    fractions: &[f64],
    scale: [f64; 3],
    translate: [f64; 3],
) -> Vec<BodyNode> {
    let (xbod, ybod, tbod) = (&thread.x, &thread.y, &thread.t);
    let nbod = xbod.len();
    fractions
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
        .collect()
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

/// The longest body name AVL keeps (`CHARACTER*40 BTITLE`).
pub const BODY_NAME_LIMIT: usize = 40;

/// A body's `YDUPLICATE` image, from [`bdupl`].
#[derive(Debug, Clone, PartialEq)]
pub struct BodyImage {
    /// The image's name: the body's name, trailing blanks removed, then
    /// " (YDUP)", cut to [`BODY_NAME_LIMIT`] bytes as AVL's `BTITLE` cuts it
    /// (so a long name loses the suffix), trailing blanks removed.
    pub name: String,
    /// The body's nodes mirrored in y = `ydupl`, same radii.
    pub nodes: Vec<BodyNode>,
    /// The body's length, area and volume, copied.
    pub size: BodySize,
    /// AVL writes one node more than the image has (`DO IVB = 1, NVB+1`):
    /// the mirror of the image's first node, which is in the next node slot.
    /// It belongs to no body, but it moves every later body's first node one
    /// slot on, and SRDSET's body-length test reads it (see
    /// `volar_aero::srdset`). `None` for a body without nodes: for `Nbody`
    /// 0, AVL then still fills one slot by mirroring that slot in place,
    /// which [`build_bodies`] adds; for a negative `Nbody`, none.
    pub stray_node: Option<BodyNode>,
}

/// The image of a body (`name`, `nodes`, `size`) mirrored in the plane
/// y = `ydupl`, as AVL's `BDUPL` builds it for `YDUPLICATE`: y becomes
/// `-y + 2 ydupl`, x, z and the radius are kept.
// Ported from AVL 3.52 amake.f: BDUPL
pub fn bdupl(name: &str, nodes: &[BodyNode], size: BodySize, ydupl: f64) -> BodyImage {
    let mut full = format!("{} (YDUP)", name.trim_end_matches(' '));
    if full.len() > BODY_NAME_LIMIT {
        let mut cut = BODY_NAME_LIMIT;
        while !full.is_char_boundary(cut) {
            cut -= 1;
        }
        full.truncate(cut);
    }
    let yoff = 2.0 * ydupl;
    let mirror = |n: &BodyNode| BodyNode {
        point: Vec3::new(n.point.x, -n.point.y + yoff, n.point.z),
        radius: n.radius,
    };
    let image: Vec<BodyNode> = nodes.iter().map(mirror).collect();
    let stray_node = image.first().map(mirror);
    BodyImage {
        name: full.trim_end_matches(' ').to_string(),
        nodes: image,
        size,
        stray_node,
    }
}

/// One body as the `.avl` file gives it, for [`build_bodies`].
#[derive(Debug, Clone, Copy)]
pub struct BodySpec<'a> {
    /// The body's name (`BODY` line).
    pub name: &'a str,
    /// `Nbody`: number of source-line nodes asked for, as written (AVL
    /// keeps a negative one as `NL`; it builds no nodes then).
    pub n_body: i32,
    /// `Bspace`: node spacing.
    pub b_space: f64,
    /// `SCALE` factors.
    pub scale: [f64; 3],
    /// `TRANSLATE` offsets.
    pub translate: [f64; 3],
    /// `YDUPLICATE` plane, if the body is mirrored.
    pub y_duplicate: Option<f64>,
    /// The thread line from its `BFILE` ([`crate::airfoil::body_thread_line`]),
    /// or `None` for a body without a usable shape.
    pub thread: Option<&'a Camber>,
}

/// All bodies of a file laid out as AVL lays them out, from [`build_bodies`].
#[derive(Debug, Clone, PartialEq)]
pub struct BodyLayout {
    /// The bodies in AVL's order: each body, then its image if it has one.
    pub bodies: Vec<Body>,
    /// All node slots AVL fills (`RL`, `RADL` up to `NLNODE`), including the
    /// stray node after each image body ([`BodyImage::stray_node`]), which
    /// belongs to no body.
    pub nodes: Vec<BodyNode>,
    /// The bodies whose `Nbody` was over [`BODY_NODE_LIMIT`]: (index into
    /// `bodies`, `Nbody` asked for).
    pub capped: Vec<(usize, usize)>,
}

/// Build every body of a file as AVL's `INPUT` does, body by body in file
/// order: its nodes ([`body_nodes`]) and size ([`body_size`]), then, with
/// `YDUPLICATE`, its image ([`bdupl`]) right after it, followed by the
/// image's stray node. Node indices (`first_node`) are AVL's `LFRST - 1`.
///
/// A body with `Nbody` 0 or less gets no nodes and zero length, area and
/// volume (MAKEBODY's loops do not run; its length is a node slot minus
/// itself). Its image (`BDUPL`, `DO IVB = 1, NVB+1`) still writes one slot
/// for `Nbody` 0: the slot after the last node, mirrored in place, which in
/// a fresh AVL holds zeros, so the stray node is (0, 2 `ydupl`, 0) with
/// radius 0. For a negative `Nbody` the loop does not run and there is no
/// stray node (T259).
///
/// A body without a shape gets its `Nbody` nodes all at the `TRANSLATE`
/// point with radius 0 (NaN if scale y times scale z is negative, from
/// MAKEBODY's square root) (and so zero length, area and volume). That is what
/// AVL 3.52 gives in its scenarios (`b23`, `b24`), but AVL actually reads an
/// empty thread line there (`NBOD = 0`), so its result depends on left-over
/// memory; VOLAR fixes it at this value.
pub fn build_bodies(specs: &[BodySpec]) -> BodyLayout {
    let mut out = BodyLayout {
        bodies: Vec::new(),
        nodes: Vec::new(),
        capped: Vec::new(),
    };
    for spec in specs {
        let n_body = usize::try_from(spec.n_body).unwrap_or(0);
        let made = match spec.thread {
            Some(t) => body_nodes(t, n_body, spec.b_space, spec.scale, spec.translate),
            None => {
                let (s, d) = (spec.scale, spec.translate);
                let node = BodyNode {
                    point: Vec3::new(d[0] + s[0] * 0.0, d[1], d[2] + s[2] * 0.0),
                    radius: (s[1] * s[2]).sqrt() * 0.5 * 0.0,
                };
                BodyNodes {
                    nodes: vec![node; n_body.min(BODY_NODE_LIMIT)],
                    capped_from: (n_body > BODY_NODE_LIMIT).then_some(n_body),
                }
            }
        };
        if let Some(n) = made.capped_from {
            out.capped.push((out.bodies.len(), n));
        }
        let size = body_size(&made.nodes);
        out.bodies.push(Body {
            name: spec.name.to_string(),
            first_node: out.nodes.len(),
            n_nodes: made.nodes.len(),
            length: size.length,
            surface_area: size.surface_area,
            volume: size.volume,
            stray_after: false,
        });
        out.nodes.extend_from_slice(&made.nodes);
        if let Some(y) = spec.y_duplicate {
            let img = bdupl(spec.name, &made.nodes, size, y);
            let image = out.bodies.len();
            out.bodies.push(Body {
                name: img.name,
                first_node: out.nodes.len(),
                n_nodes: img.nodes.len(),
                length: img.size.length,
                surface_area: img.size.surface_area,
                volume: img.size.volume,
                stray_after: false,
            });
            out.nodes.extend_from_slice(&img.nodes);
            // Nbody 0: BDUPL mirrors the empty next slot in place.
            let empty = BodyNode {
                point: Vec3::ZERO,
                radius: 0.0,
            };
            let stray = img.stray_node.or_else(|| {
                (spec.n_body == 0).then(|| BodyNode {
                    point: Vec3::new(empty.point.x, -empty.point.y + 2.0 * y, empty.point.z),
                    radius: empty.radius,
                })
            });
            out.bodies[image].stray_after = stray.is_some();
            out.nodes.extend(stray);
        }
    }
    out
}
