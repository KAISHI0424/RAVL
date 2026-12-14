//! Apparent (added) mass and inertia of the lifting surfaces, for unit air
//! density (AVL's `APPGET`).
//!
//! Each strip acts as a flat plate moving along its normal `(0, ENSY, ENSZ)`:
//! its apparent mass is that of the circle on the chord perpendicular to the
//! mid-chord spanwise line, `pi/4 c_perp` per unit span, times the strip
//! area. The inertia sums the mass about the strip's half-chord point
//! (`r x n`) and the plate's own pitching inertia `pi/4 c_perp^3 / 64` about
//! the spanwise axis. Image strips count like any other strip.

use crate::Vec3;
use crate::mesh::Mesh;

/// Apparent mass and inertia sums for unit air density (`AMASS`, `AINER`),
/// already scaled by `UNITL**3` and `UNITL**5`. Indices are body axes
/// `[k][l]` (x aft, y right, z up), as AVL's `AMASS(K,L)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ApparentMass {
    /// Apparent mass tensor divided by air density (`AMASS`).
    pub mass: [[f64; 3]; 3],
    /// Apparent inertia tensor divided by air density (`AINER`).
    pub inertia: [[f64; 3]; 3],
}

/// `x**3` as gfortran evaluates it (`(x*x)*x`).
fn pow3(x: f64) -> f64 {
    x * x * x
}

/// `x**5` as gfortran evaluates it (`((x*x)*x)*(x*x)`).
fn pow5(x: f64) -> f64 {
    (x * x * x) * (x * x)
}

/// The apparent mass and inertia of `mesh`'s strips for unit air density,
/// with the length unit `unitl` (`UNITL`, 1 when no mass file sets it).
/// A strip whose edges have the same leading edge and chord keeps its
/// unnormalised (zero) spanwise vector, as AVL does; zero-width strips
/// (NaN width and chord, see `Mesh`) make every sum NaN, as in AVL.
// Ported from AVL 3.52 amass.f: APPGET
pub fn apparent_mass(mesh: &Mesh, unitl: f64) -> ApparentMass {
    let pi = 4.0 * 1.0f64.atan();
    let (l3, l5) = (pow3(unitl), pow5(unitl));
    let mut mass = [[0.0; 3]; 3];
    let mut inertia = [[0.0; 3]; 3];
    for s in &mesh.strips {
        let cr = s.chord;
        let sr = s.chord * s.width;
        let un = [0.0, s.trefftz_normal_y, s.trefftz_normal_z];
        let mut us = [
            s.le_right.x - s.le_left.x + 0.5 * (s.chord_right - s.chord_left),
            s.le_right.y - s.le_left.y,
            s.le_right.z - s.le_left.z,
        ];
        let umag = (us[0] * us[0] + us[1] * us[1] + us[2] * us[2]).sqrt();
        if umag > 0.0 {
            for u in &mut us {
                *u /= umag;
            }
        }
        let rm = Vec3::new(s.le.x + 0.5 * cr, s.le.y, s.le.z);
        let rxun = rm.cross(Vec3::new(un[0], un[1], un[2]));
        let rxun = [rxun.x, rxun.y, rxun.z];
        let cperp = cr * (us[1] * un[2] - us[2] * un[1]);
        let appm = sr * 0.25 * pi * cperp;
        let appi = sr * 0.25 * pi * pow3(cperp) / 64.0;
        for k in 0..3 {
            for l in 0..3 {
                mass[k][l] += appm * un[k] * un[l] * l3;
                inertia[k][l] =
                    inertia[k][l] + appm * rxun[k] * rxun[l] * l5 + appi * us[k] * us[l] * l5;
            }
        }
    }
    ApparentMass { mass, inertia }
}
