//! The circulation and body strengths at a flight state, summed from the
//! unit solutions (AVL's `GAMSUM`, T081).
//!
//! For freestream `VINF` and rotation rate `WROT` (AVL's `WROT`, about
//! `XYZREF`), with control deflections `DELCON` and design values `DELDES`:
//!
//! - `GAM_U(i,u) = GAM_U_0(i,u) + sum_n GAM_U_D(i,u,n) DELCON(n)
//!   + sum_n GAM_U_G(i,u,n) DELDES(n)`;
//! - `GAM(i) = sum_u GAM_U(i,u) W(u)` with `W = (VINF, WROT)`;
//! - `GAM_D(i,n)`, `GAM_G(i,n)`: the same sum over `GAM_U_D`, `GAM_U_G`;
//! - each body segment's `SRC` and `DBL`: the same sum over `SRC_U`,
//!   `DBL_U`.
//!
//! Every sum adds its terms in AVL's order.

use volar_geom::Vec3;

use crate::body::{BodyLine, SegmentStrength};
use crate::unit::UNITS;

/// The flow of a flight state: `VINF` and `WROT`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flow {
    /// `VINF`: the freestream direction (unit speed).
    pub vinf: Vec3,
    /// `WROT`: the rotation rate.
    pub wrot: Vec3,
}

impl Flow {
    /// `(VINF(1..3), WROT(1..3))`.
    fn weights(&self) -> [f64; UNITS] {
        let (v, w) = (self.vinf, self.wrot);
        [v.x, v.y, v.z, w.x, w.y, w.z]
    }

    /// `x(1)*VINF(1) + x(2)*VINF(2) + ... + x(6)*WROT(3)`, left to right.
    fn dot(&self, x: [f64; UNITS]) -> f64 {
        let w = self.weights();
        let mut s = x[0] * w[0];
        for u in 1..UNITS {
            s += x[u] * w[u];
        }
        s
    }
}

/// The circulations at a flight state.
#[derive(Debug, Clone, PartialEq)]
pub struct Circulation {
    /// `GAM(i)`.
    pub gam: Vec<f64>,
    /// `GAM_U(i, u)`: `gam_u[u][i]`, the unit solutions at the state's
    /// deflections.
    pub gam_u: [Vec<f64>; UNITS],
    /// `GAM_D(i, n)`: `gam_d[n][i]`.
    pub gam_d: Vec<Vec<f64>>,
    /// `GAM_G(i, n)`: `gam_g[n][i]`.
    pub gam_g: Vec<Vec<f64>>,
}

/// AVL's `GAMSUM` for the vortices: `gam_u_0[u][i]` from
/// [`crate::unit::unit_solutions`], `gam_u_d[n][u][i]` from
/// [`crate::unit::control_unit_solutions`], `gam_u_g[n][u][i]` the design
/// derivatives (empty without design variables).
///
/// # Panics
/// If `delcon` / `deldes` are shorter than `gam_u_d` / `gam_u_g`.
// Ported from AVL 3.52 asetup.f: GAMSUM (vortex strengths)
pub fn gamsum(
    gam_u_0: &[Vec<f64>; UNITS],
    gam_u_d: &[[Vec<f64>; UNITS]],
    gam_u_g: &[[Vec<f64>; UNITS]],
    delcon: &[f64],
    deldes: &[f64],
    flow: &Flow,
) -> Circulation {
    assert!(delcon.len() >= gam_u_d.len(), "one DELCON per control");
    assert!(deldes.len() >= gam_u_g.len(), "one DELDES per design");
    let nvor = gam_u_0[0].len();
    let mut gam_u: [Vec<f64>; UNITS] = Default::default();
    for (u, out) in gam_u.iter_mut().enumerate() {
        *out = (0..nvor)
            .map(|i| {
                let mut g = gam_u_0[u][i];
                for (d, x) in gam_u_d.iter().zip(delcon) {
                    g += d[u][i] * x;
                }
                for (d, x) in gam_u_g.iter().zip(deldes) {
                    g += d[u][i] * x;
                }
                g
            })
            .collect();
    }
    let sum = |d: &[Vec<f64>; UNITS]| -> Vec<f64> {
        (0..nvor)
            .map(|i| flow.dot(std::array::from_fn(|u| d[u][i])))
            .collect()
    };
    Circulation {
        gam: sum(&gam_u),
        gam_d: gam_u_d.iter().map(sum).collect(),
        gam_g: gam_u_g.iter().map(sum).collect(),
        gam_u,
    }
}

/// AVL's `GAMSUM` for the bodies: each segment's source and doublet
/// strengths (`SRC`, `DBL`) at the flight state, per body line and node
/// (the last node's stays zero, as AVL's).
// Ported from AVL 3.52 asetup.f: GAMSUM (source and doublet strengths)
pub fn body_strengths(lines: &[BodyLine], flow: &Flow) -> Vec<Vec<SegmentStrength>> {
    lines
        .iter()
        .map(|line| {
            (0..line.nodes.len())
                .map(|l| match line.strengths.get(l) {
                    Some(s) if s.len() >= UNITS => SegmentStrength {
                        source: flow.dot(std::array::from_fn(|u| s[u].source)),
                        doublet: std::array::from_fn(|k| {
                            flow.dot(std::array::from_fn(|u| s[u].doublet[k]))
                        }),
                    },
                    _ => SegmentStrength::default(),
                })
                .collect()
        })
        .collect()
}
