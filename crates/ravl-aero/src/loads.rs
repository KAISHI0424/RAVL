//! Element loads for a structural (FEM) model: each vortex's bound-leg
//! force with its point of application, in geometry axes.
//!
//! The force is SFFORC's `FGAM` (`2 GAM (VEFF x G)`): the force per unit
//! dynamic pressure, so a load in newtons is `q` times it (with `q` in
//! pascals and the mesh in metres). It acts at the bound leg's midpoint
//! (`RV`), the point SFFORC takes its moments about. AVL's surface totals
//! are these forces summed, plus the viscous drag of strips with a drag
//! polar and, when `LTRFORCE` is on (not the default), the trailing legs'
//! forces; neither of those is an element load here.

use crate::sfforc::VortexForce;
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;

/// One vortex's load.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementLoad {
    /// The surface (as `Mesh::surfaces` counts them, images included).
    pub surface: usize,
    /// The strip, over the whole mesh.
    pub strip: usize,
    /// The vortex, over the whole mesh.
    pub vortex: usize,
    /// Where the force acts: the bound leg's midpoint (`RV`).
    pub point: Vec3,
    /// The force per unit dynamic pressure (`FGAM`), geometry axes.
    pub force: Vec3,
}

/// Each vortex's load from `forces` (one per vortex of `mesh`, from
/// [`crate::vortex_forces`] or [`crate::Prepared::vortex_forces`]), in
/// the mesh's vortex order.
///
/// # Panics
/// If `forces` does not hold one entry per vortex.
#[must_use]
pub fn element_loads(mesh: &Mesh, forces: &[VortexForce]) -> Vec<ElementLoad> {
    assert_eq!(forces.len(), mesh.vortices.len(), "one force per vortex");
    let mut out = Vec::with_capacity(forces.len());
    for surface in 0..mesh.surfaces.len() {
        for strip in mesh.surface_strips(surface) {
            for vortex in mesh.strip_vortices(strip) {
                out.push(ElementLoad {
                    surface,
                    strip,
                    vortex,
                    point: mesh.vortices[vortex].center,
                    force: forces[vortex].force,
                });
            }
        }
    }
    out
}

/// The sum of `loads`' forces and their moment about `about`
/// (`sum (point - about) x force`), both per unit dynamic pressure.
#[must_use]
pub fn resultant(loads: &[ElementLoad], about: [f64; 3]) -> (Vec3, Vec3) {
    let (mut f, mut m) = ([0.0; 3], [0.0; 3]);
    for l in loads {
        let r = [
            l.point.x - about[0],
            l.point.y - about[1],
            l.point.z - about[2],
        ];
        let g = [l.force.x, l.force.y, l.force.z];
        for k in 0..3 {
            f[k] += g[k];
        }
        m[0] += r[1] * g[2] - r[2] * g[1];
        m[1] += r[2] * g[0] - r[0] * g[2];
        m[2] += r[0] * g[1] - r[1] * g[0];
    }
    (Vec3::new(f[0], f[1], f[2]), Vec3::new(m[0], m[1], m[2]))
}

/// Why loads cannot be scaled to a dynamic pressure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScaleError {
    /// The dynamic pressure is negative, NaN or infinite.
    DynamicPressure(f64),
}

impl std::fmt::Display for ScaleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DynamicPressure(q) => write!(
                f,
                "dynamic pressure {q} is not a finite number of zero or more"
            ),
        }
    }
}

impl std::error::Error for ScaleError {}

/// `loads` at dynamic pressure `q`: each force times `q`, the points
/// kept. With `q` in pascals and the mesh in metres the forces are in
/// newtons; any consistent units work the same way.
///
/// # Errors
/// [`ScaleError::DynamicPressure`] for a negative, NaN or infinite `q`.
pub fn scaled(loads: &[ElementLoad], q: f64) -> Result<Vec<ElementLoad>, ScaleError> {
    if !(q.is_finite() && q >= 0.0) {
        return Err(ScaleError::DynamicPressure(q));
    }
    Ok(loads
        .iter()
        .map(|l| ElementLoad {
            force: Vec3::new(q * l.force.x, q * l.force.y, q * l.force.z),
            ..*l
        })
        .collect())
}
