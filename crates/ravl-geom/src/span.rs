//! Spanwise layout of a surface's strips, as AVL's `MAKESURF` places them.

use crate::Vec3;
use crate::spacing::spacer;

/// Arc length of each section's leading edge along the surface's trace in
/// the y-z plane, from the first section (`YZLEN`). x does not enter.
// Ported from AVL 3.52 amake.f: MAKESURF (lines 101-107, YZLEN)
pub fn section_arc_lengths(xyzles: &[Vec3]) -> Vec<f64> {
    let mut out = Vec::with_capacity(xyzles.len());
    if xyzles.is_empty() {
        return out;
    }
    out.push(0.0);
    for w in xyzles.windows(2) {
        let dy = w[1].y - w[0].y;
        let dz = w[1].z - w[0].z;
        let last = out[out.len() - 1];
        out.push(last + (dy * dy + dz * dz).sqrt());
    }
    out
}

/// A surface's spanwise nodes, in arc length along the y-z trace.
#[derive(Debug, Clone, PartialEq)]
pub struct SpanNodes {
    /// Strip edges (`YPT`): one more than the strips.
    pub edges: Vec<f64>,
    /// Strip control points (`YCP`): one per strip.
    pub control_points: Vec<f64>,
    /// The edge each section sits on, as an index into `edges`
    /// (`IPTLOC - 1`).
    pub section_edge: Vec<usize>,
}

/// The spanwise nodes when the surface gives no `Nspanwise` (or 0): each
/// interval between sections `i` and `i + 1` gets its own `nspans[i]` strips,
/// spaced by [`spacer`] with `sspaces[i]` over `2 n + 1` points (edges at the
/// odd points, control points at the even ones), from `yzlen[i]` to
/// `yzlen[i + 1]` ([`section_arc_lengths`]). The last section's entries are
/// not used. Each interval starts from the previous section's edge, not from
/// its own arc length: an interval with no strips leaves its next section on
/// the same edge as the one before, and the later strips move in by the
/// skipped interval's length, as in AVL. With a positive sine part in `sspaces[i]`, the
/// interval's last edge falls about 4.5e-11 of its length short of the next
/// section (see [`spacer`]), as in AVL.
///
/// AVL reads a negative `Nspan` too and then writes outside its arrays; RAVL
/// takes counts as `usize`, so that case is the caller's to refuse.
///
/// # Panics
/// If `nspans` or `sspaces` is shorter than `yzlen` minus one.
// Ported from AVL 3.52 amake.f: MAKESURF (lines 112-150, NVS1 = 0)
pub fn span_nodes_by_section(yzlen: &[f64], nspans: &[usize], sspaces: &[f64]) -> SpanNodes {
    let nsec = yzlen.len();
    let mut edges = Vec::new();
    let mut control_points = Vec::new();
    let mut section_edge = Vec::with_capacity(nsec);
    if nsec == 0 {
        return SpanNodes {
            edges,
            control_points,
            section_edge,
        };
    }
    edges.push(yzlen[0]);
    section_edge.push(0);
    for isec in 0..nsec - 1 {
        let dyzlen = yzlen[isec + 1] - yzlen[isec];
        let nvint = nspans[isec];
        let base = edges[edges.len() - 1];
        if nvint > 0 {
            let fspace = spacer(2 * nvint + 1, sspaces[isec]);
            for n in 1..=nvint {
                control_points.push(base + dyzlen * fspace[2 * n - 1]);
                edges.push(base + dyzlen * fspace[2 * n]);
            }
        }
        section_edge.push(edges.len() - 1);
    }
    SpanNodes {
        edges,
        control_points,
        section_edge,
    }
}
