//! AVL's spanwise shear and bending moment (the `VM` command, `OUTVM` in
//! getvm.f): each surface's spanloading integrated from the tip inward.

use ravl_geom::mesh::Mesh;

use crate::sfforc::References;

/// One station of a surface's shear and bending-moment curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShearStation {
    /// `2Y/Bref`: the station's y over the half span.
    pub y: f64,
    /// `Vz/(q*Sref)`: the shear.
    pub shear: f64,
    /// `Mx/(q*Bref*Sref)`: the bending moment, with the sign that makes
    /// an upward load positive on either side.
    pub moment: f64,
}

/// One surface's shear and bending moment.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceShear {
    /// `2Ymin/Bref`: the smallest y of the surface's leading bound legs.
    pub y_min: f64,
    /// `2Ymax/Bref`.
    pub y_max: f64,
    /// The inboard edge of the first strip.
    pub root: ShearStation,
    /// One station per strip, at the strip's leading-edge y, in strip
    /// order.
    pub strips: Vec<ShearStation>,
    /// The outboard edge of the last strip: zero shear and moment.
    pub tip: ShearStation,
}

/// OUTVM's curves of every surface from the strips' spanloading `cnc`
/// (`CNC`, one per strip of `mesh`).
///
/// The loads are summed with the trapezoid rule from the last strip of a
/// surface to its first, in steps of the mean of two neighbouring strip
/// widths (the first step is half the last strip's width, with no load at
/// the tip). The root values add half a step more, and AVL takes that
/// step's length from the last pair of strips rather than from the first
/// strip's own width; RAVL keeps that. The moment is about the y of each
/// station, not about the centre line.
///
/// # Panics
/// If `cnc` does not hold one value per strip.
// Ported from AVL 3.52 getvm.f: OUTVM
#[must_use]
pub fn shear_bending(mesh: &Mesh, cnc: &[f64], refs: References) -> Vec<SurfaceShear> {
    assert_eq!(cnc.len(), mesh.strips.len(), "one CNC per strip");
    let (sref, bref) = (refs.sref, refs.bref);
    mesh.surfaces
        .iter()
        .map(|surface| {
            let j1 = surface.first_strip;
            let jn = j1 + surface.n_span;
            let strips = &mesh.strips[j1..jn];

            let (mut y_min, mut y_max) = (1.0e10f64, -1.0e10f64);
            for strip in strips {
                let v = &mesh.vortices[strip.first_vortex];
                y_min = y_min.min(v.left.y).min(v.right.y);
                y_max = y_max.max(v.left.y).max(v.right.y);
            }

            let (mut cnc_last, mut bm_last, mut w_last, mut v_last) = (0.0, 0.0, 0.0, 0.0);
            let mut dy = 0.0;
            let mut curve = vec![(0.0, 0.0); strips.len()];
            for (jj, strip) in strips.iter().enumerate().rev() {
                let c = cnc[j1 + jj];
                dy = 0.5 * (strip.width + w_last);
                let v = v_last + 0.5 * (c + cnc_last) * dy;
                let bm = bm_last + 0.5 * (v + v_last) * dy;
                curve[jj] = (v, bm);
                v_last = v;
                bm_last = bm;
                cnc_last = c;
                w_last = strip.width;
            }
            let v_root = v_last + cnc_last * 0.5 * dy;
            let bm_root = bm_last + 0.5 * (v_root + v_last) * 0.5 * dy;

            let (first, last) = (&strips[0], &strips[strips.len() - 1]);
            let (y_root, y_tip) = if surface.reflected {
                (first.le_right.y, last.le_left.y)
            } else {
                (first.le_left.y, last.le_right.y)
            };
            let dir = if y_min + y_max < 0.0 { -1.0 } else { 1.0 };
            let station = |y: f64, v: f64, bm: f64| ShearStation {
                y: 2.0 * y / bref,
                shear: v / sref,
                moment: dir * bm / sref / bref,
            };
            SurfaceShear {
                y_min: 2.0 * y_min / bref,
                y_max: 2.0 * y_max / bref,
                root: station(y_root, v_root, bm_root),
                strips: strips
                    .iter()
                    .zip(&curve)
                    .map(|(s, (v, bm))| station(s.le.y, *v, *bm))
                    .collect(),
                tip: station(y_tip, 0.0, 0.0),
            }
        })
        .collect()
}
