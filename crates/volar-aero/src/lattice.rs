//! The vortex lattice of an assembled [`Mesh`] in the form the influence
//! routines take: the arrays AVL's `SETUP` passes to `VVOR` (T310).
//!
//! `SETUP` calls `VVOR` twice: with the control points `RC` (for the
//! normalwash AIC matrix) and with the bound-vortex midpoints `RV` (for
//! the bound-leg velocities), both tagged with their vortex's component
//! `LVCOMP`. The horseshoes are `RV1`, `RV2`, `LVCOMP` and `CHORDV`.

use volar_geom::mesh::Mesh;

use crate::influence::{FieldPoint, Horseshoe};

/// The horseshoes `RV1`, `RV2`, `LVCOMP`, `CHORDV` of every vortex element,
/// in AVL's order.
// Ported from AVL 3.52 asetup.f: SETUP (the VVOR arguments)
pub fn horseshoes(mesh: &Mesh) -> Vec<Horseshoe> {
    mesh.vortices
        .iter()
        .map(|v| Horseshoe {
            a: v.left,
            b: v.right,
            component: v.component,
            chord: v.strip_chord,
        })
        .collect()
}

/// The control points `RC` with their components `LVCOMP`: the field points
/// of the normalwash AIC matrix.
// Ported from AVL 3.52 asetup.f: SETUP (the first VVOR call)
pub fn control_points(mesh: &Mesh) -> Vec<FieldPoint> {
    mesh.vortices
        .iter()
        .map(|v| FieldPoint {
            r: v.control_point,
            component: v.component,
        })
        .collect()
}

/// The bound-vortex midpoints `RV` with their components `LVCOMP`: the field
/// points of the bound-leg velocity matrix.
// Ported from AVL 3.52 asetup.f: SETUP (the second VVOR call)
pub fn bound_points(mesh: &Mesh) -> Vec<FieldPoint> {
    mesh.vortices
        .iter()
        .map(|v| FieldPoint {
            r: v.center,
            component: v.component,
        })
        .collect()
}
