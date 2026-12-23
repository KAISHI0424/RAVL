//! Circulation derivatives at a flight state (AVL's `GDCALC`, T316): the
//! controls' `GAM_D` and the design variables' `GAM_G` solved directly
//! from the state's `VINF` and `WROT`, instead of summed from the unit
//! solutions as `GAMSUM` does ([`crate::gamsum()`]).
//!
//! At a control point with a V.n equation the right-hand side is
//! `-ENC_Q . VQ`, with `VQ = VINF + (RC - XYZREF) x WROT` on a surface that
//! sees the freestream (`LVALBE`) and 0 on one that does not, plus the
//! bodies' unit velocities weighted by the state:
//! `WCSRD_U(:,i,1) VINF(1) + ... + WCSRD_U(:,i,6) WROT(3)`. The
//! `sum(Gamma) = 0` rows of no-wake surfaces get 0. `ENC_Q` is `ENC_D`
//! (T080) for a control and `ENC_G` (T315) for a design variable.
//!
//! AVL 3.52's `EXEC` calls `GDCALC` and then `GAMSUM`, which overwrites
//! `GAM_D` and `GAM_G` with the unit-solution sums; both give the same
//! circulations to round-off.

use volar_geom::Vec3;
use volar_geom::mesh::{Mesh, VortexElement};

use crate::aic::Aic;
use crate::gamsum::Flow;
use crate::linsolve::{Lu, LuError};
use crate::unit::{UNITS, cross, solve_refined};

/// GDCALC's right-hand side for control variable `n` (0-based):
/// `-ENC_D(:,i,n) . VQ` at every control point. `bodies` is `WCSRD_U`
/// (entry `i * 6 + u`, [`crate::body_setup::BodyVelocities::at_control`]),
/// or `None` without bodies.
///
/// # Panics
/// If `n` is not below the mesh's control count, or if `bodies` does not
/// hold six entries per vortex.
// Ported from AVL 3.52 asetup.f: GDCALC (the GAM_D right-hand side)
pub fn control_state_rhs(
    mesh: &Mesh,
    lvnc: &[bool],
    xyzref: [f64; 3],
    bodies: Option<&[Vec3]>,
    flow: &Flow,
    n: usize,
) -> Vec<f64> {
    assert!(n < mesh.n_controls, "control {n} of {}", mesh.n_controls);
    rhs_with(mesh, lvnc, xyzref, bodies, flow, |v| v.normal_control_d[n])
}

/// GDCALC's right-hand side for design variable `n` (0-based):
/// `-ENC_G(:,i,n) . VQ` at every control point (see
/// [`control_state_rhs`]).
///
/// # Panics
/// If `n` is not below the mesh's design-variable count, or as
/// [`control_state_rhs`].
// Ported from AVL 3.52 asetup.f: GDCALC (the GAM_G right-hand side)
pub fn design_state_rhs(
    mesh: &Mesh,
    lvnc: &[bool],
    xyzref: [f64; 3],
    bodies: Option<&[Vec3]>,
    flow: &Flow,
    n: usize,
) -> Vec<f64> {
    assert!(n < mesh.n_designs, "design {n} of {}", mesh.n_designs);
    rhs_with(mesh, lvnc, xyzref, bodies, flow, |v| v.normal_control_g[n])
}

/// GDCALC's `-DOT(ENC_Q(1,I,IQ), VQ)` for every control point.
fn rhs_with(
    mesh: &Mesh,
    lvnc: &[bool],
    xyzref: [f64; 3],
    bodies: Option<&[Vec3]>,
    flow: &Flow,
    normal: impl Fn(&VortexElement) -> Vec3,
) -> Vec<f64> {
    if let Some(b) = bodies {
        assert_eq!(
            b.len(),
            mesh.vortices.len() * UNITS,
            "six WCSRD_U per vortex"
        );
    }
    let (vinf, wrot) = (flow.vinf, flow.wrot);
    let weights = [vinf.x, vinf.y, vinf.z, wrot.x, wrot.y, wrot.z];
    mesh.vortices
        .iter()
        .zip(lvnc)
        .enumerate()
        .map(|(i, (v, &eq))| {
            if !eq {
                return 0.0;
            }
            let mut vq = if v.sees_freestream {
                let r = Vec3::new(
                    v.control_point.x - xyzref[0],
                    v.control_point.y - xyzref[1],
                    v.control_point.z - xyzref[2],
                );
                let vrot = cross(r, wrot);
                [vinf.x + vrot.x, vinf.y + vrot.y, vinf.z + vrot.z]
            } else {
                [0.0; 3]
            };
            // VQ(K) = VQ(K) + WCSRD_U(K,I,1)*VINF(1) + ... + WCSRD_U(K,I,6)*WROT(3),
            // left to right.
            if let Some(b) = bodies {
                let w = &b[i * UNITS..(i + 1) * UNITS];
                for (k, q) in vq.iter_mut().enumerate() {
                    for (wu, x) in w.iter().zip(weights) {
                        *q += [wu.x, wu.y, wu.z][k] * x;
                    }
                }
            }
            let e = normal(v);
            -(e.x * vq[0] + e.y * vq[1] + e.z * vq[2])
        })
        .collect()
}

/// GDCALC for the controls: `GAM_D`, entry `[n][j]` vortex `j`'s
/// circulation change per unit deflection of control variable `n` at the
/// flight state `flow` (LU, then one step of iterative refinement as
/// [`crate::unit::unit_solutions`]).
// Ported from AVL 3.52 asetup.f: GDCALC (BAKSUB of each GAM_D)
pub fn control_state_solutions(
    mesh: &Mesh,
    aic: &Aic,
    xyzref: [f64; 3],
    bodies: Option<&[Vec3]>,
    flow: &Flow,
) -> Result<Vec<Vec<f64>>, LuError> {
    let lu = Lu::from_rows(aic.n, &aic.matrix)?;
    (0..mesh.n_controls)
        .map(|n| {
            let b = control_state_rhs(mesh, &aic.lvnc, xyzref, bodies, flow, n);
            solve_refined(&lu, aic, &b)
        })
        .collect()
}

/// GDCALC for the design variables: `GAM_G`, entry `[n][j]` vortex `j`'s
/// circulation change per unit of design variable `n` at the flight state
/// `flow` (solved as [`control_state_solutions`]).
// Ported from AVL 3.52 asetup.f: GDCALC (BAKSUB of each GAM_G)
pub fn design_state_solutions(
    mesh: &Mesh,
    aic: &Aic,
    xyzref: [f64; 3],
    bodies: Option<&[Vec3]>,
    flow: &Flow,
) -> Result<Vec<Vec<f64>>, LuError> {
    let lu = Lu::from_rows(aic.n, &aic.matrix)?;
    (0..mesh.n_designs)
        .map(|n| {
            let b = design_state_rhs(mesh, &aic.lvnc, xyzref, bodies, flow, n);
            solve_refined(&lu, aic, &b)
        })
        .collect()
}
