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

/// One upstream-downstream surface pair and its lag distances.
#[derive(Debug, Clone, PartialEq)]
pub struct LagPair {
    /// The upstream surface (index into `mesh.surfaces`).
    pub upstream: usize,
    /// The downstream surface.
    pub downstream: usize,
    /// Row-major, one row per control point of `downstream` and one
    /// column per vortex of `upstream`: how far the control point lies
    /// behind the vortex's bound-leg midpoint in x (`RC(1) - RV(1)`), 0
    /// where it does not lie behind.
    pub distance: Vec<f64>,
}

impl LagPair {
    /// The largest lag of the pair.
    #[must_use]
    pub fn max(&self) -> f64 {
        self.distance.iter().fold(0.0, |m: f64, d| m.max(*d))
    }
}

fn vortices(s: &ravl_geom::mesh::Surface) -> std::ops::Range<usize> {
    s.first_vortex..s.first_vortex + s.n_span * s.n_chord
}

/// The lag distances of every surface pair whose downwash arrives late:
/// surfaces `i != j` of different components (`COMPONENT`; a surface and
/// its `YDUPLICATE` image share one, and the lattice already couples the
/// parts of one component), with at least one control point of `j`
/// behind a bound vortex of `i`. A wing alone gives no pair; a wing and a
/// tail give the wing-to-tail pairs (each tail half from each wing half),
/// and a tail is never upstream of the wing ahead of it.
#[must_use]
pub fn lag_distances(mesh: &Mesh) -> Vec<LagPair> {
    let mut out = Vec::new();
    for (i, si) in mesh.surfaces.iter().enumerate() {
        for (j, sj) in mesh.surfaces.iter().enumerate() {
            if i == j || si.component == sj.component {
                continue;
            }
            let distance: Vec<f64> = vortices(sj)
                .flat_map(|k| {
                    let xc = mesh.vortices[k].control_point.x;
                    vortices(si).map(move |m| (xc, m))
                })
                .map(|(xc, m)| (xc - mesh.vortices[m].center.x).max(0.0))
                .collect();
            if distance.iter().any(|d| *d > 0.0) {
                out.push(LagPair {
                    upstream: i,
                    downstream: j,
                    distance,
                });
            }
        }
    }
    out
}
