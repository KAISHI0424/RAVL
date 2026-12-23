//! AVL's body-axis derivative listing (the `SB` command, "Geometry-axis
//! derivatives" in the output): the sensitivities of the body-axis force
//! and moment coefficients to the body-axis velocities u, v, w, the rates
//! p, q, r, the controls and the design variables.
//!
//! Nothing is solved here: AERO's totals already hold `CFTOT_U`,
//! `CMTOT_U` and the control and design sensitivities. DERMATB only
//! gives them the listing's signs and scales.
//!
//! - The velocities u, v, w are the aircraft's, so they are minus the
//!   freestream components `VINF`: every velocity derivative gets a minus.
//! - The rates are made dimensionless as `pb/2V`, `qc/2V`, `rb/2V`.
//! - `dir` is AVL's `DIR`: -1 for the standard axes (x forward, z down,
//!   the default) and +1 for the geometry axes (x aft, z up). Turning
//!   the axes flips x and z, so an entry gets `dir` once for each of its
//!   force (or moment) component and its variable that lies on x or z;
//!   two flips cancel.

use crate::sfforc::{LoadsDeriv, References};
use crate::totals::Totals;

/// The six body-axis coefficients' sensitivity to one variable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyAxisDeriv {
    /// x force `CX`.
    pub cx: f64,
    /// y force `CY`.
    pub cy: f64,
    /// z force `CZ`.
    pub cz: f64,
    /// x moment `Cl`.
    pub cl: f64,
    /// y moment `Cm`.
    pub cm: f64,
    /// z moment `Cn`.
    pub cn: f64,
}

impl BodyAxisDeriv {
    /// The six values in the listing's row order: CX, CY, CZ, Cl, Cm, Cn.
    #[must_use]
    pub fn rows(&self) -> [f64; 6] {
        [self.cx, self.cy, self.cz, self.cl, self.cm, self.cn]
    }
}

/// The body-axis derivative matrix of the `SB` command.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyAxisDerivatives {
    /// By the axial, sideslip and normal velocities u, v, w (`CXu` ...
    /// `Cnw`).
    pub velocity: [BodyAxisDeriv; 3],
    /// By the roll, pitch and yaw rates `pb/2V`, `qc/2V`, `rb/2V` (`CXp`
    /// ... `Cnr`).
    pub rate: [BodyAxisDeriv; 3],
    /// By each control deflection (`CXd*` ... `Cnd*`).
    pub controls: Vec<BodyAxisDeriv>,
    /// By each design variable (`CXg*` ... `Cng*`).
    pub designs: Vec<BodyAxisDeriv>,
}

/// `dir` for a component on x or z, 1 for one on y (index 1).
fn flip(component: usize, dir: f64) -> f64 {
    if component == 1 { 1.0 } else { dir }
}

/// DERMATB's matrix from AERO's totals `t`; `dir` is AVL's `DIR` (see
/// [`crate::AxisOptions::dir`]).
// Ported from AVL 3.52 aoutput.f: DERMATB
#[must_use]
pub fn body_axis_derivatives(t: &Totals, dir: f64, refs: References) -> BodyAxisDerivatives {
    // One variable's six values; `sign(l)` is the factor of component l.
    let column = |x: &LoadsDeriv, sign: &dyn Fn(usize) -> f64, scale: Option<f64>| {
        let cf = [x.cf.x, x.cf.y, x.cf.z];
        let cm = [x.cm.x, x.cm.y, x.cm.z];
        let one = |v: f64, l: usize| match scale {
            // AVL writes `DIR*CFTOT_U(l,k)*2.0/BREF`.
            Some(len) => sign(l) * v * 2.0 / len,
            None => sign(l) * v,
        };
        BodyAxisDeriv {
            cx: one(cf[0], 0),
            cy: one(cf[1], 1),
            cz: one(cf[2], 2),
            cl: one(cm[0], 0),
            cm: one(cm[1], 1),
            cn: one(cm[2], 2),
        }
    };
    let u = &t.derivs.u;
    let rate_length = [refs.bref, refs.cref, refs.bref];
    let variable = |x: &LoadsDeriv| column(x, &|l| flip(l, dir), None);
    BodyAxisDerivatives {
        velocity: std::array::from_fn(|k| column(&u[k], &|l| -(flip(l, dir) * flip(k, dir)), None)),
        rate: std::array::from_fn(|k| {
            column(
                &u[3 + k],
                &|l| flip(l, dir) * flip(k, dir),
                Some(rate_length[k]),
            )
        }),
        controls: t.derivs.d.iter().map(variable).collect(),
        designs: t.derivs.g.iter().map(variable).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sfforc::{Derivs, Loads};
    use proptest::prelude::*;
    use volar_geom::Vec3;

    const REFS: References = References {
        sref: 9.0,
        cref: 0.75,
        bref: 10.0,
    };

    /// Totals whose sensitivities are the given numbers, in the order
    /// CF(1..3), CM(1..3) for each variable.
    fn totals(u: [[f64; 6]; 6], d: &[[f64; 6]], g: &[[f64; 6]]) -> Totals {
        let one = |v: &[f64; 6]| LoadsDeriv {
            cf: Vec3::new(v[0], v[1], v[2]),
            cm: Vec3::new(v[3], v[4], v[5]),
            // DERMATB reads none of the stability-axis sensitivities.
            cl: 1e9,
            cd: -1e9,
            cy: 1e9,
        };
        Totals {
            loads: Loads::ZERO,
            cdv: 0.0,
            derivs: Derivs {
                u: std::array::from_fn(|k| one(&u[k])),
                d: d.iter().map(one).collect(),
                g: g.iter().map(one).collect(),
            },
        }
    }

    /// Distinct, exactly representable numbers: variable `k`, row `l`.
    fn numbered(k: usize, l: usize) -> f64 {
        (8 * k + l + 1) as f64 / 64.0
    }

    /// DERMATB's WRITE statements, line by line: which entries carry
    /// `DIR` (`D`) and which do not (`N`), by row CX, CY, CZ (and the same
    /// for Cl, Cm, Cn) and column u, v, w (and p, q, r).
    const STATE_PATTERN: [[char; 3]; 3] = [['N', 'D', 'N'], ['D', 'N', 'D'], ['N', 'D', 'N']];
    /// The same for a control or design column.
    const VARIABLE_PATTERN: [char; 3] = ['D', 'N', 'D'];

    #[test]
    fn every_entry_has_avls_sign_and_scale() {
        let u: [[f64; 6]; 6] = std::array::from_fn(|k| std::array::from_fn(|l| numbered(k, l)));
        let d: Vec<[f64; 6]> = (6..8)
            .map(|k| std::array::from_fn(|l| numbered(k, l)))
            .collect();
        let g: Vec<[f64; 6]> = (8..11)
            .map(|k| std::array::from_fn(|l| numbered(k, l)))
            .collect();
        let t = totals(u, &d, &g);
        for dir in [-1.0, 1.0] {
            let factor = |c: char| if c == 'D' { dir } else { 1.0 };
            let m = body_axis_derivatives(&t, dir, REFS);
            let lengths = [REFS.bref, REFS.cref, REFS.bref];
            for k in 0..3 {
                let (vel, rate) = (m.velocity[k].rows(), m.rate[k].rows());
                for row in 0..6 {
                    let f = factor(STATE_PATTERN[row % 3][k]);
                    assert_eq!(vel[row], -f * u[k][row], "dir {dir} velocity {k} row {row}");
                    assert_eq!(
                        rate[row],
                        f * u[3 + k][row] * 2.0 / lengths[k],
                        "dir {dir} rate {k} row {row}"
                    );
                }
            }
            assert_eq!((m.controls.len(), m.designs.len()), (2, 3));
            for (got, raw) in m.controls.iter().zip(&d).chain(m.designs.iter().zip(&g)) {
                for (row, value) in got.rows().iter().enumerate() {
                    let f = factor(VARIABLE_PATTERN[row % 3]);
                    assert_eq!(*value, f * raw[row], "dir {dir} row {row}");
                }
            }
        }
    }

    #[test]
    fn a_few_entries_written_out() {
        let u: [[f64; 6]; 6] = std::array::from_fn(|k| std::array::from_fn(|l| numbered(k, l)));
        let t = totals(u, &[[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]], &[]);
        let m = body_axis_derivatives(&t, -1.0, REFS);
        // CXu = -CFTOT_U(1,1); CXv = -DIR*CFTOT_U(1,2); CYv = -CFTOT_U(2,2).
        assert_eq!(m.velocity[0].cx, -numbered(0, 0));
        assert_eq!(m.velocity[1].cx, numbered(1, 0));
        assert_eq!(m.velocity[1].cy, -numbered(1, 1));
        // Cmw = -DIR*CMTOT_U(2,3); Cnw = -CMTOT_U(3,3).
        assert_eq!(m.velocity[2].cm, numbered(2, 4));
        assert_eq!(m.velocity[2].cn, -numbered(2, 5));
        // Clp = CMTOT_U(1,4)*2/BREF; Cmq = CMTOT_U(2,5)*2/CREF;
        // Clq = DIR*CMTOT_U(1,5)*2/CREF; Cnr = CMTOT_U(3,6)*2/BREF.
        assert_eq!(m.rate[0].cl, numbered(3, 3) * 2.0 / 10.0);
        assert_eq!(m.rate[1].cm, numbered(4, 4) * 2.0 / 0.75);
        assert_eq!(m.rate[1].cl, -numbered(4, 3) * 2.0 / 0.75);
        assert_eq!(m.rate[2].cn, numbered(5, 5) * 2.0 / 10.0);
        // CXd = DIR*CFTOT_D(1); CYd = CFTOT_D(2); Cnd = DIR*CMTOT_D(3).
        assert_eq!(m.controls[0].rows(), [-1.0, 2.0, -3.0, -4.0, 5.0, -6.0]);
        assert!(m.designs.is_empty());
        // In the geometry axes only the velocities' minus is left.
        let geo = body_axis_derivatives(&t, 1.0, REFS);
        assert_eq!(geo.controls[0].rows(), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(geo.velocity[1].cx, -numbered(1, 0));
        assert_eq!(geo.rate[1].cl, numbered(4, 3) * 2.0 / 0.75);
    }

    fn six() -> impl Strategy<Value = [f64; 6]> {
        proptest::array::uniform6(-50.0f64..50.0)
    }

    proptest! {
        /// The standard axes are the geometry axes turned half a turn
        /// about y: each entry changes sign once for its row's axis and
        /// once for its variable's axis, when that axis is x or z.
        #[test]
        fn the_standard_axes_are_the_geometry_axes_turned_about_y(
            u in proptest::array::uniform6(six()),
            d in proptest::collection::vec(six(), 0..4),
            g in proptest::collection::vec(six(), 0..3),
        ) {
            let t = totals(u, &d, &g);
            let std_axes = body_axis_derivatives(&t, -1.0, REFS);
            let geo = body_axis_derivatives(&t, 1.0, REFS);
            let turn = |axis: usize| if axis == 1 { 1.0 } else { -1.0 };
            for k in 0..3 {
                for row in 0..6 {
                    let f = turn(row % 3) * turn(k);
                    prop_assert_eq!(std_axes.velocity[k].rows()[row], f * geo.velocity[k].rows()[row]);
                    prop_assert_eq!(std_axes.rate[k].rows()[row], f * geo.rate[k].rows()[row]);
                }
            }
            for (a, b) in std_axes.controls.iter().zip(&geo.controls)
                .chain(std_axes.designs.iter().zip(&geo.designs))
            {
                for row in 0..6 {
                    prop_assert_eq!(a.rows()[row], turn(row % 3) * b.rows()[row]);
                }
            }
            prop_assert_eq!(std_axes.controls.len(), d.len());
            prop_assert_eq!(std_axes.designs.len(), g.len());
        }

        /// The listing is linear in the totals: doubling them doubles
        /// every entry exactly.
        #[test]
        fn the_matrix_is_linear_in_the_totals(
            u in proptest::array::uniform6(six()),
            d in proptest::collection::vec(six(), 0..3),
            dir in prop_oneof![Just(-1.0f64), Just(1.0f64)],
        ) {
            let twice = |v: &[f64; 6]| v.map(|x| 2.0 * x);
            let d2: Vec<[f64; 6]> = d.iter().map(twice).collect();
            let a = body_axis_derivatives(&totals(u, &d, &[]), dir, REFS);
            let b = body_axis_derivatives(&totals(u.map(|v| twice(&v)), &d2, &[]), dir, REFS);
            for k in 0..3 {
                for row in 0..6 {
                    prop_assert_eq!(b.velocity[k].rows()[row], 2.0 * a.velocity[k].rows()[row]);
                    prop_assert_eq!(b.rate[k].rows()[row], 2.0 * a.rate[k].rows()[row]);
                }
            }
            for (x, y) in a.controls.iter().zip(&b.controls) {
                prop_assert_eq!(y.rows(), x.rows().map(|v| 2.0 * v));
            }
        }
    }
}
