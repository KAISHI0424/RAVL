//! Velocities at points off the configuration (AVL's off-body flow
//! survey, OPER's `OB`): `OBAIC`'s influence matrices at given points and
//! `OBVELSUM`'s sums at a solution.

use volar_geom::Vec3;
use volar_geom::mesh::Mesh;

use crate::body::{BodyLine, UNIT_COMPONENTS, vsrd_par};
use crate::gamsum::Flow;
use crate::influence::{CoreSize, FieldPoint, ImagePlanes, vvor_par};
use crate::lattice::horseshoes;
use crate::velsum::{at_state, sum_rows};

/// `NOBMAX`: the most points AVL's survey holds.
pub const MAX_POINTS: usize = 1000;

/// `VOB_GAM` and `WOBSRD_U`: the velocity each unit horseshoe, and the
/// bodies at each unit flow component, induce at the survey's points.
#[derive(Debug, Clone, PartialEq)]
pub struct OffBodyMatrices {
    /// `VOB_GAM(1:3, i, j)` at `i * n + j`, `n` the vortex count.
    pub horseshoes: Vec<Vec3>,
    /// `WOBSRD_U(1:3, i, iu)` at `i * 6 + iu`.
    pub bodies: Vec<Vec3>,
    /// The vortex count.
    pub n: usize,
}

/// The velocities at one point of the survey, over the freestream speed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OffBodyVelocity {
    /// `VOB`: induced by the horseshoes.
    pub horseshoes: Vec3,
    /// `WOBSRD`: induced by the bodies.
    pub bodies: Vec3,
    /// `WOB`: the total, with the freestream. The rotation of the
    /// configuration is not in it, as in AVL: it is the velocity in axes
    /// that do not turn.
    pub total: Vec3,
}

/// The [`OffBodyMatrices`] of `mesh` at `points`. `beta` is sqrt(1 -
/// Mach^2), `lines` the bodies with their source and doublet strengths
/// ([`crate::body_lines`]) and `srcore` the source core factor.
///
/// AVL quirk kept: its `VVOR` uses the vortex cores meant for control
/// points whenever the number of points equals the number of vortices,
/// with point `i` taken as vortex `i`'s component.
// Ported from AVL 3.52 obsetup.f: OBAIC
#[must_use]
pub fn off_body_matrices(
    mesh: &Mesh,
    beta: f64,
    planes: &ImagePlanes,
    core: &CoreSize,
    srcore: f64,
    lines: &[BodyLine],
    points: &[Vec3],
) -> OffBodyMatrices {
    let vortices = horseshoes(mesh);
    let at: Vec<FieldPoint> = points
        .iter()
        .enumerate()
        .map(|(i, &r)| FieldPoint {
            r,
            component: vortices.get(i).map_or(0, |v| v.component),
        })
        .collect();
    OffBodyMatrices {
        horseshoes: vvor_par(beta, planes, core, &vortices, &at, false),
        bodies: vsrd_par(beta, planes, srcore, lines, points, UNIT_COMPONENTS),
        n: vortices.len(),
    }
}

/// The velocities at the points of `m` with the circulations `gam`
/// ([`crate::Prepared::circulations`]) in the flow `flow`.
///
/// # Panics
/// If `gam` does not hold one circulation per vortex of `m`.
// Ported from AVL 3.52 obsetup.f: OBVELSUM
#[must_use]
pub fn off_body_velocities(m: &OffBodyMatrices, gam: &[f64], flow: &Flow) -> Vec<OffBodyVelocity> {
    let points = m.bodies.len() / UNIT_COMPONENTS;
    let mut v = sum_rows(&m.horseshoes, m.n, gam);
    v.resize(points, Vec3::ZERO);
    v.into_iter()
        .zip(m.bodies.chunks(UNIT_COMPONENTS))
        .map(|(v, units)| {
            let b = at_state(units, flow);
            let f = flow.vinf;
            OffBodyVelocity {
                horseshoes: v,
                bodies: b,
                total: Vec3::new(v.x + b.x + f.x, v.y + b.y + f.y, v.z + b.z + f.z),
            }
        })
        .collect()
}
