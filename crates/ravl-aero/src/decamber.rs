//! Decambering's strip sensitivity matrix (T1034, improvement plan D1;
//! RAVL's own, not in AVL): how each strip's lattice lift coefficient
//! moves when another strip's camber changes, for the strip-size Newton
//! system of the decambering method (Mukherjee and Gopalarathnam).
//!
//! A strip's *camber change* `delta_j` (radians) turns the control-point
//! normals of strip `j`'s vortices about the strip's spanwise axis, to
//! first order: `dn = delta_j (s_j x n)`, as a design variable's incidence
//! gain turns them (`normal_control_g`). Each strip gets six unit
//! right-hand sides (GUCALC's freestream and rotation units, the bodies'
//! velocities included), all solved once per geometry with the setup's
//! stored LU factors ([`StripCamber::new`]). At a flight state the unit
//! circulations combine with the state's velocity as GAMSUM combines them,
//! and the strip lift coefficient from circulation, `cl_i = 2 sum(Gamma) /
//! chord_i` over strip `i`'s vortices (unit speed), is linear in the
//! circulation, so the matrix `d cl_i / d delta_j` gives any camber
//! vector's lift change exactly ([`StripCamber::matrix`]).

use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;

use crate::aic::Aic;
use crate::linsolve::{Lu, LuError};
use crate::unit::UNITS;

/// The change of strip `j`'s control-point normals per radian of camber
/// change: `s_j x n` for each of its vortices (`s_j` the strip's spanwise
/// unit vector, `n` the vortex's control-point normal), in vortex order.
#[must_use]
pub fn camber_normal(mesh: &Mesh, j: usize) -> Vec<Vec3> {
    let s = mesh.strips[j].spanwise;
    mesh.strip_vortices(j)
        .map(|i| {
            let n = mesh.vortices[i].normal_control;
            Vec3::new(
                s.y * n.z - s.z * n.y,
                s.z * n.x - s.x * n.z,
                s.x * n.y - s.y * n.x,
            )
        })
        .collect()
}

/// Each strip's lift coefficient from the circulation `gam` (one per
/// vortex): `2 sum(gam) / chord` over the strip's vortices, at unit
/// speed, in strip order.
#[must_use]
pub fn strip_cl_gamma(mesh: &Mesh, gam: &[f64]) -> Vec<f64> {
    assert_eq!(gam.len(), mesh.vortices.len(), "one circulation per vortex");
    mesh.strips
        .iter()
        .enumerate()
        .map(|(j, s)| {
            let sum: f64 = mesh.strip_vortices(j).map(|i| gam[i]).sum();
            2.0 * sum / s.chord
        })
        .collect()
}

/// The unit circulations of every strip's camber change (T1034): for strip
/// `j` and unit `u` (freestream x, y, z, rotation x, y, z), each vortex's
/// circulation per radian of strip `j`'s camber.
#[derive(Debug, Clone, PartialEq)]
pub struct StripCamber {
    units: Vec<[Vec<f64>; UNITS]>,
}

impl StripCamber {
    /// Solve the six unit right-hand sides of every strip's camber change
    /// with the factors `lu` of `aic` (one step of iterative refinement,
    /// as the unit solutions get), in parallel over the right-hand sides.
    /// `xyzref` and `bodies` (the bodies' velocities at the control
    /// points, six per vortex) as for the unit solutions.
    ///
    /// # Errors
    /// [`LuError`] when `lu` is not `aic`'s size.
    pub fn new(
        mesh: &Mesh,
        aic: &Aic,
        lu: &Lu,
        xyzref: [f64; 3],
        bodies: Option<&[Vec3]>,
    ) -> Result<Self, LuError> {
        use rayon::prelude::*;
        let n = mesh.vortices.len();
        let rhs: Vec<Vec<f64>> = (0..mesh.strips.len())
            .flat_map(|j| {
                let dn = camber_normal(mesh, j);
                let first = mesh.strips[j].first_vortex;
                (0..UNITS)
                    .map(move |u| {
                        let mut b = vec![0.0; n];
                        for (k, d) in dn.iter().enumerate() {
                            let i = first + k;
                            if !aic.lvnc[i] {
                                continue;
                            }
                            let v = crate::unit::unit_velocity(mesh, i, u, xyzref, bodies);
                            b[i] = -(d.x * v.x + d.y * v.y + d.z * v.z);
                        }
                        b
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        let solved: Vec<Vec<f64>> = rhs
            .par_iter()
            .map(|b| crate::unit::solve_refined(lu, aic, b))
            .collect::<Result<_, _>>()?;
        let mut it = solved.into_iter();
        let units = (0..mesh.strips.len())
            .map(|_| std::array::from_fn(|_| it.next().expect("six solutions per strip")))
            .collect();
        Ok(Self { units })
    }

    /// Strip `j`'s unit circulations (`[u][i]`).
    #[must_use]
    pub fn unit_gamma(&self, j: usize) -> &[Vec<f64>; UNITS] {
        &self.units[j]
    }

    /// Each vortex's circulation per radian of strip `j`'s camber at the
    /// state with freestream `vinf` and rotation `wrot` (GAMSUM's sum over
    /// the units, left to right).
    #[must_use]
    pub fn gamma(&self, j: usize, vinf: Vec3, wrot: Vec3) -> Vec<f64> {
        let w = [vinf.x, vinf.y, vinf.z, wrot.x, wrot.y, wrot.z];
        let g = &self.units[j];
        (0..g[0].len())
            .map(|i| {
                let mut s = g[0][i] * w[0];
                for u in 1..UNITS {
                    s += g[u][i] * w[u];
                }
                s
            })
            .collect()
    }

    /// The sensitivity matrix at the state (`vinf`, `wrot`): entry
    /// `[i][j]` is `d cl_i / d delta_j` ([`strip_cl_gamma`] of
    /// [`StripCamber::gamma`]), strips by strips.
    #[must_use]
    pub fn matrix(&self, mesh: &Mesh, vinf: Vec3, wrot: Vec3) -> Vec<Vec<f64>> {
        use rayon::prelude::*;
        let cols: Vec<Vec<f64>> = (0..self.units.len())
            .into_par_iter()
            .map(|j| strip_cl_gamma(mesh, &self.gamma(j, vinf, wrot)))
            .collect();
        (0..cols.len())
            .map(|i| cols.iter().map(|c| c[i]).collect())
            .collect()
    }
}
