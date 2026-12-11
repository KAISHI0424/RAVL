//! Velocities at the control points and bound-vortex midpoints at a flight
//! state (AVL's `VELSUM`, T082).
//!
//! `SETUP` keeps two velocity matrices: `WC_GAM`, the velocity each unit
//! horseshoe induces at each control point `RC` (the matrix the normalwash
//! AIC is dotted from), and `WV_GAM`, the same at each bound-leg midpoint
//! `RV` (the second `VVOR` call, which skips a horseshoe's own bound leg).
//! `VELSUM` sums them against the circulation of [`crate::gamsum()`]:
//!
//! - `VC = WC_GAM . GAM`, `VV = WV_GAM . GAM` (horseshoe velocities), and
//!   the same sums over `GAM_U`, `GAM_D`, `GAM_G`;
//! - `WCSRD`, `WVSRD`: the bodies' velocities at the state, from their unit
//!   velocities `WCSRD_U`, `WVSRD_U` ([`crate::body_setup::body_velocities`]);
//! - `WC = VC + WCSRD`, `WV = VV + WVSRD`; the unit sensitivities add the
//!   bodies' unit velocities, the control and design ones do not.
//!
//! Every sum runs over `j` in order from zero, as AVL's loops do.

use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use rayon::prelude::*;

use crate::body_setup::BodyVelocities;
use crate::gamsum::{Circulation, Flow};
use crate::influence::{CoreSize, ImagePlanes, vvor_par};
use crate::lattice::{bound_points, control_points, horseshoes};
use crate::unit::{UNITS, UnitSolutions};

/// `SETUP`'s velocity matrices: entry `i * n + j` is the velocity unit
/// horseshoe `j` induces at field point `i`.
#[derive(Debug, Clone, PartialEq)]
pub struct VelocityMatrices {
    /// The number of vortex elements (`NVOR`).
    pub n: usize,
    /// `WC_GAM`: at the control points `RC`.
    pub at_control: Vec<Vec3>,
    /// `WV_GAM`: at the bound-leg midpoints `RV`.
    pub at_bound: Vec<Vec3>,
}

/// The [`VelocityMatrices`] of `mesh` at Prandtl-Glauert factor `beta`
/// (rows in parallel, bit-identical to a serial run).
// Ported from AVL 3.52 asetup.f: SETUP (the VVOR calls for WC_GAM and WV_GAM)
pub fn velocity_matrices(
    mesh: &Mesh,
    beta: f64,
    planes: &ImagePlanes,
    core: &CoreSize,
) -> VelocityMatrices {
    let hs = horseshoes(mesh);
    VelocityMatrices {
        n: hs.len(),
        at_control: vvor_par(beta, planes, core, &hs, &control_points(mesh), false),
        at_bound: vvor_par(beta, planes, core, &hs, &bound_points(mesh), true),
    }
}

/// One velocity at the control point (`WC...`) and one at the bound-leg
/// midpoint (`WV...`) per vortex element.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PointVelocities {
    /// At the control points `RC`.
    pub control: Vec<Vec3>,
    /// At the bound-leg midpoints `RV`.
    pub bound: Vec<Vec3>,
}

/// `VELSUM`'s results.
#[derive(Debug, Clone, PartialEq)]
pub struct Velocities {
    /// `WC`, `WV`: the total velocity, horseshoes plus bodies.
    pub total: PointVelocities,
    /// `WCSRD`, `WVSRD`: the bodies' part (zero without bodies).
    pub bodies: PointVelocities,
    /// `WC_U`, `WV_U` per unit (freestream x, y, z, rotation x, y, z).
    pub unit: [PointVelocities; UNITS],
    /// `WC_D`, `WV_D` per control variable.
    pub control: Vec<PointVelocities>,
    /// `WC_G`, `WV_G` per design variable.
    pub design: Vec<PointVelocities>,
    /// `VC`, `VV`: the horseshoes' part alone (SFFORC's far-field forces
    /// use `VV`).
    pub horseshoes: PointVelocities,
    /// `VC_U`, `VV_U`: the horseshoes' part per unit.
    pub horseshoes_unit: [PointVelocities; UNITS],
}

/// `sum_j W(i, j) * g(j)` per field point `i`, component by component from
/// zero in `j` order.
fn sum_rows(w: &[Vec3], n: usize, g: &[f64]) -> Vec<Vec3> {
    assert_eq!(g.len(), n, "one circulation per vortex");
    if n == 0 {
        return Vec::new();
    }
    w.par_chunks(n)
        .map(|row| {
            let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
            for (a, c) in row.iter().zip(g) {
                x += a.x * c;
                y += a.y * c;
                z += a.z * c;
            }
            Vec3::new(x, y, z)
        })
        .collect()
}

/// `WCSRD_U(K,I,1)*VINF(1) + ... + WCSRD_U(K,I,6)*WROT(3)`, left to right.
fn at_state(units: &[Vec3], flow: &Flow) -> Vec3 {
    let w = [
        flow.vinf.x,
        flow.vinf.y,
        flow.vinf.z,
        flow.wrot.x,
        flow.wrot.y,
        flow.wrot.z,
    ];
    let comp = |f: fn(&Vec3) -> f64| {
        let mut s = f(&units[0]) * w[0];
        for u in 1..UNITS {
            s += f(&units[u]) * w[u];
        }
        s
    };
    Vec3::new(comp(|v| v.x), comp(|v| v.y), comp(|v| v.z))
}

fn add(a: &[Vec3], b: &[Vec3]) -> Vec<Vec3> {
    a.iter()
        .zip(b)
        .map(|(p, q)| Vec3::new(p.x + q.x, p.y + q.y, p.z + q.z))
        .collect()
}

/// AVL's `VELSUM`: the velocities at the circulation `circ` and flow `flow`
/// (the state [`crate::gamsum::gamsum`] was summed at). `bodies` holds the
/// bodies' unit velocities, or `None` without bodies (AVL's are then zero,
/// and are added all the same).
///
/// # Panics
/// If the matrices and the circulation disagree on the vortex count, or
/// `bodies` does not hold six entries per vortex.
// Ported from AVL 3.52 asetup.f: VELSUM
pub fn velsum(
    m: &VelocityMatrices,
    circ: &Circulation,
    bodies: Option<&BodyVelocities>,
    flow: &Flow,
) -> Velocities {
    let n = m.n;
    let zeros = BodyVelocities {
        at_control: vec![Vec3::ZERO; n * UNITS],
        at_bound: vec![Vec3::ZERO; n * UNITS],
    };
    let b = bodies.unwrap_or(&zeros);
    assert_eq!(b.at_control.len(), n * UNITS, "six WCSRD_U per vortex");
    assert_eq!(b.at_bound.len(), n * UNITS, "six WVSRD_U per vortex");
    let hv = |g: &[f64]| PointVelocities {
        control: sum_rows(&m.at_control, n, g),
        bound: sum_rows(&m.at_bound, n, g),
    };
    let srd = PointVelocities {
        control: b
            .at_control
            .chunks(UNITS)
            .map(|u| at_state(u, flow))
            .collect(),
        bound: b
            .at_bound
            .chunks(UNITS)
            .map(|u| at_state(u, flow))
            .collect(),
    };
    let v = hv(&circ.gam);
    let total = PointVelocities {
        control: add(&v.control, &srd.control),
        bound: add(&v.bound, &srd.bound),
    };
    let hv_unit: [PointVelocities; UNITS] = std::array::from_fn(|u| hv(&circ.gam_u[u]));
    let unit = std::array::from_fn(|u| {
        let vu = &hv_unit[u];
        let pick = |all: &[Vec3]| -> Vec<Vec3> { (0..n).map(|i| all[i * UNITS + u]).collect() };
        PointVelocities {
            control: add(&vu.control, &pick(&b.at_control)),
            bound: add(&vu.bound, &pick(&b.at_bound)),
        }
    });
    Velocities {
        total,
        bodies: srd,
        unit,
        control: circ.gam_d.iter().map(|g| hv(g)).collect(),
        design: circ.gam_g.iter().map(|g| hv(g)).collect(),
        horseshoes: v,
        horseshoes_unit: hv_unit,
    }
}

/// The velocities of the unit solutions, summed once per geometry: entry
/// `unit[u]` is `WC_GAM . GAM_U_0(u)` at the control points and
/// `WV_GAM . GAM_U_0(u)` at the bound-leg midpoints, and `control[n][u]`,
/// `design[n][u]` the same for `GAM_U_D`, `GAM_U_G`. Velocity is linear
/// in circulation, so `VELSUM`'s horseshoe velocities at any state are
/// sums of these with the deflections and the flow (improvement plan B2a;
/// not in AVL, which sums `WC_GAM` against the state's circulation each
/// time).
#[derive(Debug, Clone, PartialEq)]
pub struct UnitVelocities {
    /// Per unit, from `GAM_U_0`.
    pub unit: [PointVelocities; UNITS],
    /// Per control variable and unit, from `GAM_U_D`.
    pub control: Vec<[PointVelocities; UNITS]>,
    /// Per design variable and unit, from `GAM_U_G`.
    pub design: Vec<[PointVelocities; UNITS]>,
}

/// [`UnitVelocities`] of the velocity matrices `m` and the unit solutions
/// `sol` (each sum as [`velsum`]'s, rows in parallel).
///
/// # Panics
/// If the matrices and the solutions disagree on the vortex count.
#[must_use]
pub fn unit_velocities(m: &VelocityMatrices, sol: &UnitSolutions) -> UnitVelocities {
    let n = m.n;
    let hv = |g: &[f64]| PointVelocities {
        control: sum_rows(&m.at_control, n, g),
        bound: sum_rows(&m.at_bound, n, g),
    };
    let per_unit =
        |g: &[Vec<f64>; UNITS]| -> [PointVelocities; UNITS] { std::array::from_fn(|u| hv(&g[u])) };
    UnitVelocities {
        unit: per_unit(&sol.g0),
        control: sol.gd.iter().map(per_unit).collect(),
        design: sol.gg.iter().map(per_unit).collect(),
    }
}
