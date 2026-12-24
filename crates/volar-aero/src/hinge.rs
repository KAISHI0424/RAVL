//! AVL's control-surface hinge moments (`CHINGE` in SFFORC, aero.f): the
//! moment of each bound-leg force about the strip's hinge line, weighted
//! by the vortex's control gain.

use volar_geom::Vec3;
use volar_geom::mesh::Mesh;

use crate::sfforc::{References, VortexForce};
use crate::unit::{UNITS, cross};

/// One control's hinge moment `CHINGE(l)`, referred to `SREF*CREF`, and
/// its sensitivities.
#[derive(Debug, Clone, PartialEq)]
pub struct HingeMoment {
    /// `CHINGE(l)`.
    pub value: f64,
    /// `CHINGE_U(l, 1..6)`.
    pub u: [f64; UNITS],
    /// `CHINGE_D(l, n)` for every control n.
    pub d: Vec<f64>,
    /// `CHINGE_G(l, n)` for every design variable n.
    pub g: Vec<f64>,
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

/// SFFORC's hinge moments of every control (`NCONTROL` of them), summed
/// over every vortex of every surface in AVL's order (surfaces outside
/// the total loads included; AERO neither doubles nor zeroes them for a
/// y symmetry plane). For vortex `i` on strip `j` and control `l`:
/// `CHINGE(l) += ((RV(i) - PHINGE(j,l)) x FGAM(i)) . VHINGE(j,l) *
/// DCONTROL(i,l) / (SREF*CREF)`, and the same with `FGAM_U`, `FGAM_D`,
/// `FGAM_G` for the sensitivities. Vortices off the control (gain 0) add
/// zeros. The trailing-leg forces add nothing (AVL's code for that is
/// commented out).
///
/// # Panics
/// If `forces` does not hold one entry per vortex, or a strip's hinge data
/// or a vortex's gains do not cover every control.
// Ported from AVL 3.52 aero.f: SFFORC (hinge moments)
#[must_use]
pub fn hinge_moments(mesh: &Mesh, forces: &[VortexForce], refs: References) -> Vec<HingeMoment> {
    assert_eq!(forces.len(), mesh.vortices.len(), "one force per vortex");
    let nc = mesh.n_controls;
    let nd = forces.first().map_or(mesh.n_designs, |f| f.force_g.len());
    let mut out = vec![
        HingeMoment {
            value: 0.0,
            u: [0.0; UNITS],
            d: vec![0.0; nc],
            g: vec![0.0; nd],
        };
        nc
    ];
    for strip in &mesh.strips {
        assert_eq!(strip.hinges.len(), nc, "hinge data for every control");
        let k = strip.first_vortex..strip.first_vortex + strip.n_vortices;
        for (v, f) in mesh.vortices[k.clone()].iter().zip(&forces[k]) {
            for ((h, hinge), gain) in out.iter_mut().zip(&strip.hinges).zip(&v.control_gain) {
                let p = hinge.point;
                let rh = Vec3::new(v.center.x - p.x, v.center.y - p.y, v.center.z - p.z);
                let dfac = gain / (refs.sref * refs.cref);
                let m = |fg: Vec3| dot(cross(rh, fg), hinge.axis) * dfac;
                h.value += m(f.force);
                for (x, fu) in h.u.iter_mut().zip(&f.force_u) {
                    *x += m(*fu);
                }
                for (x, fd) in h.d.iter_mut().zip(&f.force_d) {
                    *x += m(*fd);
                }
                for (x, fg) in h.g.iter_mut().zip(&f.force_g) {
                    *x += m(*fg);
                }
            }
        }
    }
    out
}
