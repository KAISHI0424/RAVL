//! Closed triangle mesh of a slender body for STL export (task T283).
//!
//! AVL models a body as a source line with a radius at each node
//! ([`crate::body`]). For a CFD mesher VOLAR turns that into a closed surface
//! of revolution: a ring of `n_around` points in the y-z plane around each
//! node (`point + r (0, cos phi, sin phi)`), quads between neighbouring rings
//! split into two triangles, and each end closed by a fan to one point on the
//! axis (or, where the end radius is 0, or within [`END_POINT_TOLERANCE`]
//! of the length, the rings meet in that point
//! directly). Triangles face outward (positive enclosed volume).
//!
//! Each ring is a regular polygon, so the mesh volume is exactly
//! `n sin(2 pi / n) / (2 pi)` times AVL's cone-sum volume (`VOLBDY`): the
//! solid between two rings is a prismatoid with similar, parallel ends.

use crate::mesh::BodyNode;
use std::f64::consts::PI;
use volar_io::stl::Triangle;
use volar_math::Portable;

/// Why a body cannot be meshed.
#[derive(Debug, Clone, PartialEq)]
pub enum BodyMeshError {
    /// Fewer than 2 nodes.
    TooFewNodes(usize),
    /// Fewer than 3 points around.
    TooFewAround(usize),
    /// A radius that is negative or not finite (0-based node and radius).
    BadRadius { node: usize, radius: f64 },
    /// A radius of 0 between the ends, which would pinch the surface into
    /// two touching parts (0-based node).
    InteriorPinch { node: usize },
    /// Two nodes, both of radius 0: nothing to mesh.
    Flat,
    /// Two neighbouring nodes at the same x, or nodes not in x order: the
    /// rings would cross (0-based index of the second node).
    NotIncreasing { node: usize },
}

impl std::fmt::Display for BodyMeshError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooFewNodes(n) => write!(f, "a body needs at least 2 nodes, not {n}"),
            Self::TooFewAround(n) => write!(f, "a ring needs at least 3 points, not {n}"),
            Self::BadRadius { node, radius } => {
                write!(
                    f,
                    "node {node} has radius {radius}: not a finite number >= 0"
                )
            }
            Self::InteriorPinch { node } => {
                write!(f, "node {node} has radius 0 between the body's ends")
            }
            Self::Flat => write!(f, "both nodes have radius 0"),
            Self::NotIncreasing { node } => {
                write!(f, "node {node} is not aft of the node before it")
            }
        }
    }
}

impl std::error::Error for BodyMeshError {}

/// The factor between a regular `n`-gon's area and its circle's:
/// `n sin(2 pi / n) / (2 pi)`.
pub fn polygon_factor(n: usize) -> f64 {
    let n = n as f64;
    n * (2.0 * PI / n).psin() / (2.0 * PI)
}

/// An end node whose radius is at most this fraction of the body's length
/// (tail x less nose x) is meshed as a point (task T653). AVL's sample
/// `sub.avl` ends its hull with a radius of about 1e-16 (rounding noise of
/// the radius from the shape's area), whose ring of 16 points rounds to one
/// point in single-precision STL.
pub const END_POINT_TOLERANCE: f64 = 1e-12;

/// The closed, outward-facing triangle mesh of a body with these source-line
/// `nodes` (nose to tail, x increasing), with `n_around` points per ring.
/// An end radius within [`END_POINT_TOLERANCE`] of the length is a point.
pub fn body_mesh(nodes: &[BodyNode], n_around: usize) -> Result<Vec<Triangle>, BodyMeshError> {
    let n = nodes.len();
    if n < 2 {
        return Err(BodyMeshError::TooFewNodes(n));
    }
    if n_around < 3 {
        return Err(BodyMeshError::TooFewAround(n_around));
    }
    for (i, b) in nodes.iter().enumerate() {
        if !(b.radius.is_finite() && b.radius >= 0.0) {
            return Err(BodyMeshError::BadRadius {
                node: i,
                radius: b.radius,
            });
        }
        if b.radius == 0.0 && i != 0 && i != n - 1 {
            return Err(BodyMeshError::InteriorPinch { node: i });
        }
        if i > 0
            && b.point.x.partial_cmp(&nodes[i - 1].point.x) != Some(std::cmp::Ordering::Greater)
        {
            return Err(BodyMeshError::NotIncreasing { node: i });
        }
    }
    let end_tol = END_POINT_TOLERANCE * (nodes[n - 1].point.x - nodes[0].point.x);
    let mut ends = [nodes[0], nodes[n - 1]];
    for e in &mut ends {
        if e.radius <= end_tol {
            e.radius = 0.0;
        }
    }
    let mut owned;
    let nodes = if ends[0] != nodes[0] || ends[1] != nodes[n - 1] {
        owned = nodes.to_vec();
        owned[0] = ends[0];
        owned[n - 1] = ends[1];
        &owned[..]
    } else {
        nodes
    };
    if n == 2 && nodes[0].radius == 0.0 && nodes[1].radius == 0.0 {
        return Err(BodyMeshError::Flat);
    }
    // Unit directions around the ring, computed once so every ring and both
    // triangles of a quad share bit-identical corners.
    let dirs: Vec<(f64, f64)> = (0..n_around)
        .map(|j| {
            let phi = 2.0 * PI * j as f64 / n_around as f64;
            (phi.pcos(), phi.psin())
        })
        .collect();
    let ring = |b: &BodyNode| -> Vec<[f64; 3]> {
        dirs.iter()
            .map(|&(c, s)| {
                [
                    b.point.x,
                    b.point.y + b.radius * c,
                    b.point.z + b.radius * s,
                ]
            })
            .collect()
    };
    let axis = |b: &BodyNode| [b.point.x, b.point.y, b.point.z];
    let mut tris = Vec::new();
    // phi turns from +y to +z (right-handed about +x). A side quad with
    // corners a = p0[j], b = p0[k] at the fore ring and c = p1[j],
    // d = p1[k] at the aft ring faces outward as (a, d, c) and (a, b, d).
    for w in nodes.windows(2) {
        let (r0, r1) = (w[0].radius, w[1].radius);
        let (p0, p1) = (ring(&w[0]), ring(&w[1]));
        for j in 0..n_around {
            let k = (j + 1) % n_around;
            match (r0 == 0.0, r1 == 0.0) {
                (true, true) => unreachable!("checked above"),
                (true, false) => tris.push(Triangle::new(axis(&w[0]), p1[k], p1[j])),
                (false, true) => tris.push(Triangle::new(p0[j], p0[k], axis(&w[1]))),
                (false, false) => {
                    tris.push(Triangle::new(p0[j], p1[k], p1[j]));
                    tris.push(Triangle::new(p0[j], p0[k], p1[k]));
                }
            }
        }
    }
    // Flat end caps where the end radius is not 0: (axis, p[k], p[j]) faces
    // -x at the nose, (axis, p[j], p[k]) faces +x at the tail.
    let (nose, tail) = (&nodes[0], &nodes[n - 1]);
    if nose.radius > 0.0 {
        let p = ring(nose);
        for j in 0..n_around {
            tris.push(Triangle::new(axis(nose), p[(j + 1) % n_around], p[j]));
        }
    }
    if tail.radius > 0.0 {
        let p = ring(tail);
        for j in 0..n_around {
            tris.push(Triangle::new(axis(tail), p[j], p[(j + 1) % n_around]));
        }
    }
    Ok(tris)
}
