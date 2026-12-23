//! Closed section outlines for lofting (task T124).
//!
//! A [`SectionShape`] keeps the upper and lower surface points at each
//! station. [`closed_outline`] joins them into one closed polygon in the
//! section's `(x, z)` plane (x aft along the chord, z up): from the
//! trailing edge forward along the upper surface to the leading edge, then
//! back along the lower surface. With x to the right and z up that runs
//! counter-clockwise (positive area). The polygon closes implicitly from
//! its last point back to its first: across the trailing-edge gap for a
//! blunt trailing edge, or with no gap for a sharp one, whose single
//! trailing-edge point is the first point only. A leading edge where both
//! surfaces meet is one point too, so no point appears twice. Points within
//! [`THICKNESS_TOLERANCE`] of each other meet.
//!
//! The points are AVL's (see [`SectionShape`]): a NACA section's camber
//! height ahead of the maximum camber is AVL's, not the published one, unless
//! the shape comes from [`crate::section::solid_shape`], as the exported
//! solids' do (task T2571).

use crate::section::SectionShape;

/// Thickness (as a fraction of chord) at or below which a section counts
/// as flat, and below whose negative a section counts as crossed. Airfoil
/// files that give only a camber line (the sample `d81.avl`'s `d8f*c.dat`)
/// come out of AVL's camber-line extraction with thickness noise of about
/// 1e-17 of either sign.
pub const THICKNESS_TOLERANCE: f64 = 1e-12;

/// A closed section outline, counter-clockwise in the `(x, z)` plane.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    /// The points, trailing edge (upper) first, then forward over the
    /// upper surface, then aft under the lower one. The last point joins
    /// the first; it is never repeated.
    pub points: Vec<[f64; 2]>,
    /// Whether the trailing edge is blunt: the upper and lower surfaces end
    /// at different points, joined by the closing edge.
    pub blunt_trailing_edge: bool,
}

/// Why a section shape has no closed outline.
#[derive(Debug, Clone, PartialEq)]
pub enum OutlineError {
    /// The thickness is zero everywhere (a flat section, within
    /// [`THICKNESS_TOLERANCE`]): no area.
    NoThickness,
    /// Negative thickness (beyond [`THICKNESS_TOLERANCE`]) at this station:
    /// the surfaces cross.
    NegativeThickness { station: usize },
    /// The surfaces touch at this station between the leading and trailing
    /// edges, which would pinch the outline into two loops.
    Pinched { station: usize },
    /// Two outline points coincide (indices into the outline, first < second).
    RepeatedPoint { first: usize, second: usize },
    /// Two edges of the outline cross or touch: edge `i` runs from point `i`
    /// to the next one (first < second). Strongly cambered, thin sections
    /// can fold over where the surfaces are offset normal to the camber line.
    SelfIntersecting { first: usize, second: usize },
}

impl std::fmt::Display for OutlineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OutlineError::NoThickness => write!(f, "section has no thickness"),
            OutlineError::NegativeThickness { station } => {
                write!(f, "negative thickness at station {}", station + 1)
            }
            OutlineError::Pinched { station } => {
                write!(
                    f,
                    "upper and lower surfaces touch at station {}",
                    station + 1
                )
            }
            OutlineError::RepeatedPoint { first, second } => {
                write!(
                    f,
                    "outline points {} and {} coincide",
                    first + 1,
                    second + 1
                )
            }
            OutlineError::SelfIntersecting { first, second } => {
                write!(f, "outline edges {} and {} cross", first + 1, second + 1)
            }
        }
    }
}

impl std::error::Error for OutlineError {}

impl Outline {
    /// Signed area (shoelace), positive for a counter-clockwise outline.
    pub fn signed_area(&self) -> f64 {
        let p = &self.points;
        let n = p.len();
        let twice: f64 = (0..n)
            .map(|i| {
                let (a, b) = (p[i], p[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum();
        0.5 * twice
    }
}

/// The closed outline of `shape` (see the module docs).
///
/// # Errors
/// [`OutlineError::NoThickness`] for a flat section,
/// [`OutlineError::NegativeThickness`] where the surfaces cross and
/// [`OutlineError::Pinched`] where they touch between the edges, and
/// [`OutlineError::RepeatedPoint`] or [`OutlineError::SelfIntersecting`]
/// where the polygon would not be simple.
pub fn closed_outline(shape: &SectionShape) -> Result<Outline, OutlineError> {
    let n = shape.stations();
    if shape.has_no_thickness() {
        return Err(OutlineError::NoThickness);
    }
    if let Some(station) = shape
        .thickness
        .iter()
        .position(|&t| t < -THICKNESS_TOLERANCE)
    {
        return Err(OutlineError::NegativeThickness { station });
    }
    let upper = |i: usize| [shape.x_upper[i], shape.z_upper[i]];
    let lower = |i: usize| [shape.x_lower[i], shape.z_lower[i]];
    if let Some(station) = (1..n - 1).find(|&i| upper(i) == lower(i)) {
        return Err(OutlineError::Pinched { station });
    }
    // An edge as thick as rounding noise is sharp: the camber-line
    // extraction gives a closed trailing edge upper and lower points an ulp
    // apart, either way round (task T2576). The loft joins them too
    // ([`crate::loft::EDGE_TOLERANCE`]).
    let one_point = |i: usize| {
        let (u, l) = (upper(i), lower(i));
        (u[0] - l[0]).abs() <= THICKNESS_TOLERANCE && (u[1] - l[1]).abs() <= THICKNESS_TOLERANCE
    };
    let sharp_le = one_point(0);
    let blunt_te = !one_point(n - 1);
    let mut points = Vec::with_capacity(2 * n);
    // Upper surface, trailing edge to leading edge.
    points.extend((0..n).rev().map(upper));
    // Lower surface, leading edge to trailing edge, without the points the
    // upper surface already gave.
    let first = usize::from(sharp_le);
    let last = if blunt_te { n } else { n - 1 };
    points.extend((first..last).map(lower));
    let n = points.len();
    for i in 0..n {
        if let Some(j) = (i + 1..n).find(|&j| points[i] == points[j]) {
            return Err(OutlineError::RepeatedPoint {
                first: i,
                second: j,
            });
        }
    }
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue; // the two edges at point 0 share it
            }
            if segments_meet(
                points[i],
                points[(i + 1) % n],
                points[j],
                points[(j + 1) % n],
            ) {
                return Err(OutlineError::SelfIntersecting {
                    first: i,
                    second: j,
                });
            }
        }
    }
    Ok(Outline {
        points,
        blunt_trailing_edge: blunt_te,
    })
}

/// Whether segments `ab` and `cd` cross or touch, collinear overlap
/// included, from the exact signs of the orientation products.
fn segments_meet(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let cross = |o: [f64; 2], p: [f64; 2], q: [f64; 2]| {
        (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0])
    };
    let within = |o: [f64; 2], p: [f64; 2], q: [f64; 2]| {
        q[0] >= o[0].min(p[0])
            && q[0] <= o[0].max(p[0])
            && q[1] >= o[1].min(p[1])
            && q[1] <= o[1].max(p[1])
    };
    let (d1, d2) = (cross(c, d, a), cross(c, d, b));
    let (d3, d4) = (cross(a, b, c), cross(a, b, d));
    let opposite = |u: f64, v: f64| (u > 0.0 && v < 0.0) || (u < 0.0 && v > 0.0);
    (opposite(d1, d2) && opposite(d3, d4))
        || (d1 == 0.0 && within(c, d, a))
        || (d2 == 0.0 && within(c, d, b))
        || (d3 == 0.0 && within(a, b, c))
        || (d4 == 0.0 && within(a, b, d))
}
