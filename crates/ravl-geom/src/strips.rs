//! A surface's spanwise strips, as AVL's `MAKESURF` builds them from the
//! spanwise nodes ([`crate::span`]) and the placed sections
//! ([`crate::placement`]), before the chordwise vortices.

use ravl_io::avl::{SPAN_VORTEX_LIMIT, Surface};

use crate::Vec3;
use crate::placement::{PlacedInterval, Placement, SectionInput, place_interval};
use crate::span::{SpanNodes, SpanSpacingStop, by_section, section_arc_lengths, uniform};

/// One spanwise strip of a surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strip {
    /// Leading edge at the strip's first edge (`RLE1`).
    pub le1: Vec3,
    /// Leading edge at the strip's second edge (`RLE2`).
    pub le2: Vec3,
    /// Leading edge at the strip's control point (`RLE`).
    pub le: Vec3,
    /// Chord at the first edge (`CHORD1`).
    pub chord1: f64,
    /// Chord at the second edge (`CHORD2`).
    pub chord2: f64,
    /// Chord at the control point (`CHORD`).
    pub chord: f64,
    /// Strip width in the y-z plane (`WSTRIP`).
    pub width: f64,
    /// Leading-edge sweep slope of the strip's section interval: dx/dwidth
    /// (`TANLE`).
    pub tan_le: f64,
    /// Trailing-edge sweep slope of the interval (`TANTE`).
    pub tan_te: f64,
    /// Incidence at the first edge, radians (`AINC1`).
    pub ainc1: f64,
    /// Incidence at the second edge, radians (`AINC2`).
    pub ainc2: f64,
    /// Incidence at the control point, radians (`AINC`).
    pub ainc: f64,
}

/// The spanwise nodes of `surface`, as `MAKESURF` sets them: the sections'
/// y-z arc lengths from their leading edges as written (before `SCALE` and
/// `TRANSLATE`, as in AVL), then with no surface `Nspanwise` (or 0) each
/// interval's own `Nspan` and `Sspace` (0 and 0 when the section gives none),
/// otherwise the surface's `Nspanwise` (capped at [`SPAN_VORTEX_LIMIT`], as
/// AVL caps it with its "Increase KSMAX" message) and `Sspace`.
///
/// The edges and control points sit in AVL's overlapping arrays: with
/// exactly 500 strips the first control point is the last edge, as in AVL
/// (see `span.rs`).
///
/// # Errors
/// AVL's stop when two sections land on the same node
/// ([`crate::span::span_nodes_uniform`]).
// Ported from AVL 3.52 amake.f: MAKESURF (lines 89-226: NVS capped at KSMAX, YZLEN, YPT/YCP/IPTLOC)
pub fn surface_span_nodes(surface: &Surface) -> Result<SpanNodes, SpanSpacingStop> {
    let xyzles: Vec<Vec3> = surface
        .sections
        .iter()
        .map(|c| Vec3::new(c.xle[0], c.xle[1], c.xle[2]))
        .collect();
    let yzlen = section_arc_lengths(&xyzles);
    match surface.span.as_ref().filter(|s| s.n_span != 0) {
        Some(span) => uniform(
            &yzlen,
            span.n_span.min(SPAN_VORTEX_LIMIT),
            span.s_space,
            true,
        ),
        None => {
            let (nspans, sspaces): (Vec<usize>, Vec<f64>) = surface
                .sections
                .iter()
                .map(|c| {
                    c.span.as_ref().map_or((0, 0.0), |s| {
                        (usize::try_from(s.n_span).unwrap_or(0), s.s_space)
                    })
                })
                .unzip();
            Ok(by_section(&yzlen, &nspans, &sspaces, true))
        }
    }
}

/// The strips of one section interval: from edge `nodes.section_edge[isec]`
/// to edge `nodes.section_edge[isec + 1]`, each strip's edges and control
/// point placed by their fractions of the interval's arc length between the
/// placed sections. The incidence at each place comes from the interpolated
/// `chord sin` and `chord cos` (an `atan2`), not from interpolating the
/// angles, as in AVL.
///
/// # Panics
/// If `isec + 1` is not a section of `nodes`.
// Ported from AVL 3.52 amake.f: MAKESURF (lines 334-385: strips of a section interval)
pub fn interval_strips(iv: &PlacedInterval, nodes: &SpanNodes, isec: usize) -> Vec<Strip> {
    let (iptl, iptr) = (nodes.section_edge[isec], nodes.section_edge[isec + 1]);
    let ypt = &nodes.edges;
    let (l, r) = (iv.left, iv.right);
    let lerp = |f: f64| {
        Vec3::new(
            (1.0 - f) * l.le.x + f * r.le.x,
            (1.0 - f) * l.le.y + f * r.le.y,
            (1.0 - f) * l.le.z + f * r.le.z,
        )
    };
    let chord = |f: f64| (1.0 - f) * l.chord + f * r.chord;
    let ainc = |f: f64| {
        let chsin = l.chsin + f * (r.chsin - l.chsin);
        let chcos = l.chcos + f * (r.chcos - l.chcos);
        chsin.atan2(chcos)
    };
    let span = ypt[iptr] - ypt[iptl];
    let tan_le = (r.le.x - l.le.x) / iv.width;
    let tan_te = (r.le.x + r.chord - l.le.x - l.chord) / iv.width;
    (iptl..iptr.max(iptl))
        .map(|ipt1| {
            let f1 = (ypt[ipt1] - ypt[iptl]) / span;
            let f2 = (ypt[ipt1 + 1] - ypt[iptl]) / span;
            let fc = (nodes.control_points[ipt1] - ypt[iptl]) / span;
            Strip {
                le1: lerp(f1),
                le2: lerp(f2),
                le: lerp(fc),
                chord1: chord(f1),
                chord2: chord(f2),
                chord: chord(fc),
                width: (f2 - f1).abs() * iv.width,
                tan_le,
                tan_te,
                ainc1: ainc(f1),
                ainc2: ainc(f2),
                ainc: ainc(fc),
            }
        })
        .collect()
}

/// Every strip of `surface` (not its `YDUPLICATE` image), root to tip, as
/// `MAKESURF` builds them.
///
/// # Errors
/// AVL's stop on the spanwise spacing ([`surface_span_nodes`]).
pub fn surface_strips(surface: &Surface) -> Result<Vec<Strip>, SpanSpacingStop> {
    let nodes = surface_span_nodes(surface)?;
    let p = Placement::of_surface(surface);
    let secs = SectionInput::of_surface(surface);
    Ok(secs
        .windows(2)
        .enumerate()
        .flat_map(|(isec, w)| interval_strips(&place_interval(&p, &w[0], &w[1]), &nodes, isec))
        .collect())
}
