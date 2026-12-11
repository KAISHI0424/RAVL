//! Wake-lag derivatives (improvement plan Wave A, feature A): the pieces
//! that split the lattice's normalwash by the surface that induced it, so
//! a downstream surface can see an upstream surface's downwash one
//! convection time late. RAVL's own model, not in AVL; every result here
//! is an option on top of AVL's quasi-steady derivatives.

use crate::aic::Aic;
use ravl_geom::mesh::Mesh;

/// The normalwash `aic` and the circulation `gam` give at every control
/// point: row `i` of `AICN` times `gam`, summed in vortex order.
#[must_use]
pub fn normalwash(aic: &Aic, gam: &[f64]) -> Vec<f64> {
    assert_eq!(gam.len(), aic.n, "one circulation per vortex");
    (0..aic.n)
        .map(|i| aic.row(i).iter().zip(gam).map(|(a, g)| a * g).sum())
        .collect()
}

/// [`normalwash`] split by the surface that induced it: entry `[s][i]` is
/// the normalwash at control point `i` from the vortices of surface `s`
/// (`mesh.surfaces[s]`, images and `YDUPLICATE` copies as the mesh holds
/// them). Summed over the surfaces it gives [`normalwash`] to round-off;
/// a mesh of one surface gives it bit for bit.
#[must_use]
pub fn surface_normalwash(mesh: &Mesh, aic: &Aic, gam: &[f64]) -> Vec<Vec<f64>> {
    assert_eq!(gam.len(), aic.n, "one circulation per vortex");
    mesh.surfaces
        .iter()
        .map(|s| {
            let cols = s.first_vortex..s.first_vortex + s.n_span * s.n_chord;
            (0..aic.n)
                .map(|i| {
                    aic.row(i)[cols.clone()]
                        .iter()
                        .zip(&gam[cols.clone()])
                        .map(|(a, g)| a * g)
                        .sum()
                })
                .collect()
        })
        .collect()
}
