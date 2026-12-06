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
/// takes counts as `usize`, and its parser refuses such a surface (T222).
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

/// AVL stops building a surface whose `Nspanwise` is too small for its
/// sections: two neighbouring sections land on the same spanwise node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpanSpacingStop {
    /// The section AVL names (1-based, `ISEC`).
    pub section: usize,
}

impl SpanSpacingStop {
    /// AVL's two lines for it, `surface` being the surface's name.
    pub fn avl_message(&self, surface: &str) -> String {
        format!(
            "*** Cannot adjust spanwise spacing at section{:>3}, on surface {}\n\
             *** Insufficient number of spanwise vortices to work with",
            self.section,
            surface.trim_end_matches(' ')
        )
    }
}

/// The spanwise nodes when the surface gives `Nspanwise` (`nvs`, not 0):
/// `nvs` strips spaced by [`spacer`] with `sspace` over the whole span
/// `yzlen[0]..yzlen[last]` ([`section_arc_lengths`]), then each interior
/// section is put on its nearest edge (the first one on a tie) and the
/// edges and control points on either side are stretched linearly so that
/// the section's edge lies exactly on it, as AVL "fudges" them so that
/// controls never straddle a strip.
///
/// When two neighbouring sections land on the same edge AVL stops
/// ([`SpanSpacingStop`]); that is always so for a negative `nvs` with 3 or
/// more sections. A negative `nvs` with 2 sections gives no strips (AVL then
/// loads the surface with 0 strips); its `section_edge` is `[0, 0]` here
/// (AVL's `IPTLOC(2)` is `nvs + 1`, which no strip uses).
// Ported from AVL 3.52 amake.f: MAKESURF (lines 152-226, NVS1 not 0)
pub fn span_nodes_uniform(
    yzlen: &[f64],
    nvs: i32,
    sspace: f64,
) -> Result<SpanNodes, SpanSpacingStop> {
    let nsec = yzlen.len();
    let n = usize::try_from(nvs).unwrap_or(0);
    let mut ypt = vec![0.0; n + 1];
    let mut ycp = vec![0.0; n];
    if nsec == 0 {
        return Ok(SpanNodes {
            edges: Vec::new(),
            control_points: Vec::new(),
            section_edge: Vec::new(),
        });
    }
    let (y0, span) = (yzlen[0], yzlen[nsec - 1] - yzlen[0]);
    ypt[0] = y0;
    if n > 0 {
        let fspace = spacer(2 * n + 1, sspace);
        for ivs in 1..=n {
            ycp[ivs - 1] = y0 + span * fspace[2 * ivs - 1];
            ypt[ivs] = y0 + span * fspace[2 * ivs];
        }
    }
    // IPTLOC, 1-based as in AVL; NPT = NVS + 1 may be 0 or negative.
    let npt = i64::from(nvs) + 1;
    let mut iptloc = vec![1i64; nsec];
    for isec in 1..nsec.saturating_sub(1) {
        let mut yptloc = 1.0e9;
        for ipt in 1..=npt.max(0) as usize {
            let yptdel = (yzlen[isec] - ypt[ipt - 1]).abs();
            if yptdel < yptloc {
                yptloc = yptdel;
                iptloc[isec] = ipt as i64;
            }
        }
    }
    iptloc[0] = 1;
    iptloc[nsec - 1] = npt;
    // Fudge the nodes onto the interior sections.
    for isec in 1..nsec.saturating_sub(1) {
        for (from, to, left) in [(isec - 1, isec, true), (isec, isec + 1, false)] {
            let (ipt1, ipt2) = (iptloc[from], iptloc[to]);
            if ipt1 == ipt2 {
                return Err(SpanSpacingStop { section: isec + 1 });
            }
            // Both are edges 1..=NPT here: interior ones from the search,
            // the ends 1 and NPT >= 2 (a smaller NPT has stopped above).
            let (i1, i2) = (ipt1 as usize - 1, ipt2 as usize - 1);
            let ypt1 = ypt[i1];
            let (base, yscale) = if left {
                (
                    yzlen[isec - 1],
                    (yzlen[isec] - yzlen[isec - 1]) / (ypt[i2] - ypt[i1]),
                )
            } else {
                (yzlen[isec], (ypt[i2] - yzlen[isec]) / (ypt[i2] - ypt[i1]))
            };
            for y in &mut ypt[i1..i2] {
                *y = base + yscale * (*y - ypt1);
            }
            for y in &mut ycp[i1..i2] {
                *y = base + yscale * (*y - ypt1);
            }
        }
    }
    let section_edge = iptloc
        .iter()
        .map(|&i| usize::try_from(i - 1).unwrap_or(0))
        .collect();
    Ok(SpanNodes {
        edges: ypt,
        control_points: ycp,
        section_edge,
    })
}
