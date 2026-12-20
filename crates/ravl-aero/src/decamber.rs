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

/// A section's lift curve in its linear range (T1035): the slope per
/// radian and the zero-lift angle (radians), as the decambering residual
/// turns a lattice lift coefficient into an effective angle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiftCurve {
    /// `dcl/dalpha`, per radian.
    pub slope: f64,
    /// The angle of zero lift, radians.
    pub zero_lift: f64,
}

/// Why a polar gives no lift curve or a strip no residual.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DecamberError {
    /// The polar's lift never changes sign between two rows (or has fewer
    /// than two rows): no zero-lift angle.
    NoZeroLift,
    /// The two rows around zero lift have the same lift (no slope).
    FlatLiftCurve,
    /// Strip `strip`'s effective angle (degrees) lies outside its polar's
    /// alpha range.
    OutsidePolar {
        /// The strip, from 0.
        strip: usize,
        /// The effective angle, degrees.
        alpha: f64,
        /// The polar's first and last alpha, degrees.
        range: (f64, f64),
    },
}

impl std::fmt::Display for DecamberError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoZeroLift => write!(f, "the polar's lift does not cross zero between two rows"),
            Self::FlatLiftCurve => write!(f, "the polar's lift curve is flat at zero lift"),
            Self::OutsidePolar {
                strip,
                alpha,
                range,
            } => write!(
                f,
                "strip {}: effective alpha {alpha} deg is outside its polar's range {} to {} deg",
                strip + 1,
                range.0,
                range.1
            ),
        }
    }
}

impl std::error::Error for DecamberError {}

impl LiftCurve {
    /// The lift curve of a polar set (alpha in degrees, as polar files
    /// hold it): the slope of the first pair of neighbouring rows whose
    /// lift changes sign (or touches zero), per radian, and the angle where
    /// the straight line between them gives zero lift.
    ///
    /// # Errors
    /// [`DecamberError::NoZeroLift`] when no such pair exists,
    /// [`DecamberError::FlatLiftCurve`] when the pair's lifts are equal.
    pub fn from_set(set: &ravl_io::polar::PolarSet) -> Result<Self, DecamberError> {
        let k = (1..set.cl.len())
            .find(|&k| set.cl[k - 1] * set.cl[k] <= 0.0)
            .ok_or(DecamberError::NoZeroLift)?;
        let (a0, a1) = (set.alpha[k - 1].to_radians(), set.alpha[k].to_radians());
        let (c0, c1) = (set.cl[k - 1], set.cl[k]);
        if c1 == c0 {
            return Err(DecamberError::FlatLiftCurve);
        }
        let slope = (c1 - c0) / (a1 - a0);
        Ok(Self {
            slope,
            zero_lift: a0 - c0 / slope,
        })
    }

    /// The effective angle (radians) of a strip whose lattice lift
    /// coefficient is `cl_lattice` with decambering `delta` (radians):
    /// `cl_lattice / slope + zero_lift - delta` (Mukherjee and
    /// Gopalarathnam: the angle the section sees once the decambering is
    /// taken off the lattice's camber).
    #[must_use]
    pub fn effective_alpha(&self, cl_lattice: f64, delta: f64) -> f64 {
        cl_lattice / self.slope + self.zero_lift - delta
    }
}

/// One strip's decambering data (T1035): its lift curve and its polar.
#[derive(Debug, Clone, PartialEq)]
pub struct StripSection {
    /// The linear range's lift curve.
    pub curve: LiftCurve,
    /// The section's polar (alpha in degrees).
    pub polar: ravl_io::polar::PolarSet,
}

impl StripSection {
    /// A strip section with the polar's own lift curve
    /// ([`LiftCurve::from_set`]).
    ///
    /// # Errors
    /// As [`LiftCurve::from_set`].
    pub fn new(polar: ravl_io::polar::PolarSet) -> Result<Self, DecamberError> {
        Ok(Self {
            curve: LiftCurve::from_set(&polar)?,
            polar,
        })
    }
}

/// The decambering residual of every strip (T1035, plan D2): lattice lift
/// coefficient minus the polar's lift at the strip's effective angle,
/// `cl_lattice[i] - cl_polar(effective_alpha(cl_lattice[i], delta[i]))`.
/// A strip without a section (`None`) is not decambered: its residual is
/// zero.
///
/// # Errors
/// [`DecamberError::OutsidePolar`] for the first strip whose effective
/// angle lies outside its polar.
///
/// # Panics
/// If the three slices differ in length.
pub fn residuals(
    cl_lattice: &[f64],
    delta: &[f64],
    sections: &[Option<StripSection>],
) -> Result<Vec<f64>, DecamberError> {
    assert_eq!(cl_lattice.len(), delta.len(), "one delta per strip");
    assert_eq!(cl_lattice.len(), sections.len(), "one section per strip");
    cl_lattice
        .iter()
        .zip(delta)
        .zip(sections)
        .enumerate()
        .map(|(strip, ((&cl, &d), s))| {
            let Some(s) = s else { return Ok(0.0) };
            let alpha = s.curve.effective_alpha(cl, d).to_degrees();
            let p = s
                .polar
                .at_alpha(alpha)
                .map_err(|e| DecamberError::OutsidePolar {
                    strip,
                    alpha,
                    range: (e.first, e.last),
                })?;
            Ok(cl - p.cl)
        })
        .collect()
}
