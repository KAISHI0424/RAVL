//! Surface pressures on the thick outer mould line (OML), AVL's `CPOM`
//! (`aoml.f`).
//!
//! The vortex lattice gives the pressure difference between the upper and
//! the lower surface of the wing. The part both share, from the airfoil's
//! thickness, comes from a two-dimensional panel solution in each strip:
//! constant-source panels along the thickness (half the distance between
//! the two surfaces, the camber left out), mirrored below the chord line,
//! at zero incidence ([`thickness_pressures`]). The two surfaces' pressures
//! are then `Cpt + dCp / 2` above and `Cpt - dCp / 2` below.

use volar_geom::mesh::{AftNode, Mesh, Strip};

use crate::linsolve::Lu;

/// The velocity `[u, w]` a two-dimensional constant-source panel of unit
/// strength from `p1` to `p2` induces at `p` (points as `[x, z]`). On the
/// panel itself the normal part is half the strength, its sign the side's.
// Ported from AVL 3.52 aoml.f: SRCPANEL
#[must_use]
pub fn source_panel(p: [f64; 2], p1: [f64; 2], p2: [f64; 2]) -> [f64; 2] {
    let ([x, z], [x1, z1], [x2, z2]) = (p, p1, p2);
    // Panel coordinates, offset from endpoint 1 (keeps off atan's cut).
    let den = ((x2 - x1) * (x2 - x1) + (z2 - z1) * (z2 - z1)).sqrt();
    let cs = (x2 - x1) / den;
    let sn = (z2 - z1) / den;
    let xp = cs * (x - x1) + sn * (z - z1);
    let zp = -sn * (x - x1) + cs * (z - z1);
    let r1sq = xp * xp + zp * zp;
    let r2sq = (xp - den) * (xp - den) + zp * zp;
    let th1 = zp.atan2(xp);
    let th2 = zp.atan2(xp - den);
    let pi = std::f64::consts::PI;
    let up = (r1sq / r2sq).ln() / (4.0 * pi);
    let wp = (th2 - th1) / (2.0 * pi);
    [cs * up - sn * wp, sn * up + cs * wp]
}

fn node_x(a: &AftNode) -> f64 {
    a.xy[0]
}

fn node_lower(a: &AftNode) -> f64 {
    a.z_lower
}

fn node_upper(a: &AftNode) -> f64 {
    a.z_upper
}

/// The mean of a value over the two edges' nodes.
fn mid(n: &[AftNode; 2], f: fn(&AftNode) -> f64) -> f64 {
    0.5 * (f(&n[0]) + f(&n[1]))
}

/// The pressure coefficient from the airfoil's thickness at each vortex
/// element (`CPT`): the same on the upper and the lower surface, at zero
/// incidence and without compressibility. A strip whose panels have no
/// solution gets NaN, as AVL's division by zero gives.
///
/// The thickness is that of the strip's middle, the mean of its two edges,
/// taken in the x-z plane also on a surface with dihedral, as AVL keeps it.
// Ported from AVL 3.52 aoml.f: CPTHK
#[must_use]
pub fn thickness_pressures(mesh: &Mesh) -> Vec<f64> {
    let mut cpt = vec![0.0; mesh.vortices.len()];
    for strip in &mesh.strips {
        let r = strip.first_vortex..strip.first_vortex + strip.n_vortices;
        let nodes: Vec<&[AftNode; 2]> = mesh.vortices[r.clone()]
            .iter()
            .map(|v| &v.aft_nodes)
            .collect();
        cpt[r].copy_from_slice(&strip_thickness_pressures(strip, &nodes));
    }
    cpt
}

/// [`thickness_pressures`] of one strip, from its elements' aft nodes.
fn strip_thickness_pressures(strip: &Strip, nodes: &[&[AftNode; 2]]) -> Vec<f64> {
    let nvc = nodes.len();
    if nvc == 0 {
        return Vec::new();
    }
    let xle = 0.5 * (strip.le_left.x + strip.le_right.x);
    let zle = 0.5 * (strip.le_left.z + strip.le_right.z);
    let mut aic = vec![0.0; nvc * nvc];
    let mut bic = vec![0.0; nvc * nvc];
    let mut rhs = vec![0.0; nvc];
    let mut qsinf = vec![0.0; nvc];
    // The panels' ends on the thickness surface, from the leading edge.
    let mut ends = vec![[0.0, 0.0]];
    ends.extend(nodes.iter().map(|n| {
        let x = mid(n, node_x) - xle;
        let lo = mid(n, node_lower) - zle;
        let up = mid(n, node_upper) - zle;
        [x, 0.5 * (up - lo)]
    }));
    for ii in 0..nvc {
        let n = nodes[ii];
        // The control point (the panel's centre) and the panel's extent.
        let center = |f: fn(&AftNode) -> f64, le: f64| {
            if ii == 0 {
                0.5 * (le + 0.5 * (f(&n[0]) + f(&n[1]))) - le
            } else {
                let p = nodes[ii - 1];
                0.25 * (f(&p[0]) + f(&p[1]) + f(&n[0]) + f(&n[1])) - le
            }
        };
        let extent = |f: fn(&AftNode) -> f64, le: f64| {
            if ii == 0 {
                0.5 * (f(&n[0]) + f(&n[1])) - le
            } else {
                let p = nodes[ii - 1];
                0.5 * (f(&n[0]) - f(&p[0]) + f(&n[1]) - f(&p[1]))
            }
        };
        let x = center(node_x, xle);
        let z = 0.5 * (center(node_upper, zle) - center(node_lower, zle));
        let dx = extent(node_x, xle);
        let dz = 0.5 * (extent(node_upper, zle) - extent(node_lower, zle));
        // The panel's tangent and normal; the freestream is along x.
        let den = (dx * dx + dz * dz).sqrt();
        let (esx, esz) = (dx / den, dz / den);
        let (enx, enz) = (-esz, esx);
        rhs[ii] = enx;
        qsinf[ii] = esx;
        for jj in 0..nvc {
            let (p1, p2) = (ends[jj], ends[jj + 1]);
            let [u, w] = if jj == ii {
                // AVL's trick: a point just below its own panel would see
                // the other side's velocity.
                [0.5 * enx, 0.5 * enz]
            } else {
                source_panel([x, z], p1, p2)
            };
            let [ui, wi] = source_panel([x, z], [p1[0], -p1[1]], [p2[0], -p2[1]]);
            aic[ii * nvc + jj] = enx * u + enz * w + enx * ui + enz * wi;
            bic[ii * nvc + jj] = esx * u + esz * w + esx * ui + esz * wi;
        }
    }
    let solved = Lu::from_rows(nvc, &aic).and_then(|lu| lu.solve(&rhs));
    let Ok(source) = solved else {
        return vec![f64::NAN; nvc];
    };
    bic.chunks_exact(nvc)
        .zip(&qsinf)
        .map(|(b, &q)| {
            let qs = b.iter().zip(&source).fold(q, |s, (b, g)| s + b * -g);
            1.0 - qs * qs
        })
        .collect()
}
