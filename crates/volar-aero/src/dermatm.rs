//! AVL's mixed-axis derivative matrix (the `SM` command, DERMATM): the
//! forces and the rotation rates are about the stability axes, as in the
//! ST output, and the moments about the body axes.
//!
//! - Lift, side force and drag by alpha, beta, `p'b/2V`, `qc/2V`,
//!   `r'b/2V` and by each control and design variable are DERMATS's own
//!   ([`crate::dermats::force_derivatives`]).
//! - The moments are `CMTOT`'s components as they are, not turned by
//!   alpha, so roll and yaw have no alpha term of their own (DERMATS's
//!   `CRSAX_A`, `CNSAX_A`). Roll and yaw carry AVL's `DIR`.
//! - The neutral point is DERMATS's (pitch is the same about both axes).
//!   The spiral parameter `Clb Cnr / (Clr Cnb)` uses the body-axis roll
//!   and yaw here, so it is another number than the ST output's at
//!   nonzero angle of attack.

use crate::dermats::{
    ForceDerivatives, MomentDerivatives, StabilityRates, StabilitySummary, VariableDerivative,
    derive, derive_raw, force_derivatives, neutral_point, signed, spiral_parameter,
};
use crate::freestream::Freestream;
use crate::sfforc::{LoadsDeriv, References};
use crate::totals::Totals;
use crate::unit::UNITS;

/// DERMATM's matrix.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyMomentDerivatives {
    /// `CLa` ... `CDr`: the stability-axis forces, as in the ST output.
    pub forces: ForceDerivatives,
    /// `Cla` ... `Cnr`: the body-axis moments `DIR*CMTOT(1)`, `CMTOT(2)`,
    /// `DIR*CMTOT(3)` by alpha, beta and the stability-axis rates.
    pub moments: MomentDerivatives,
    /// By each control deflection: `CLTOT_D`, `CYTOT_D`, `CDTOT_D`, then
    /// the body-axis moments `DIR*CMTOT_D(1)`, `CMTOT_D(2)`,
    /// `DIR*CMTOT_D(3)` in the fields `roll`, `pitch`, `yaw`.
    pub controls: Vec<VariableDerivative>,
    /// By each design variable, likewise (`_G`).
    pub designs: Vec<VariableDerivative>,
    /// The neutral point, and the spiral parameter of the body-axis
    /// moments.
    pub summary: StabilitySummary,
}

/// DERMATM's matrix from AERO's totals `t` at the freestream `fs` and
/// rates `rates` ([`crate::dermats::stability_rates`], built with the
/// same `dir`). `dir` is AVL's axis sign `DIR`; `xref` is `XYZREF(1)`.
///
/// The Trefftz-plane rows (`CDffd*`, `ed*`) are
/// [`crate::tpforc::FarField`]'s own `d` and `g`. AVL's machine-readable
/// listing leaves the `CDg*` row out of the design block (the screen
/// listing has it); the value is here.
// Ported from AVL 3.52 aoutput.f: DERMATM
#[must_use]
pub fn body_moment_derivatives(
    t: &Totals,
    fs: &Freestream,
    rates: &StabilityRates,
    dir: f64,
    xref: f64,
    refs: References,
) -> BodyMomentDerivatives {
    let u = &t.derivs.u;
    let cl_u: [f64; UNITS] = std::array::from_fn(|k| u[k].cl);
    let cr_u: [f64; UNITS] = std::array::from_fn(|k| u[k].cm.x);
    let cm_u: [f64; UNITS] = std::array::from_fn(|k| u[k].cm.y);
    let cn_u: [f64; UNITS] = std::array::from_fn(|k| u[k].cm.z);
    let cl_al = derive_raw(&cl_u, Some(t.loads.cl_a), fs, rates).alpha;
    let cm_al = derive_raw(&cm_u, None, fs, rates).alpha;
    let cr = derive_raw(&cr_u, None, fs, rates);
    let cn = derive_raw(&cn_u, None, fs, rates);
    let variable = |x: &LoadsDeriv| VariableDerivative {
        cl: x.cl,
        cy: x.cy,
        cd: x.cd,
        roll: dir * x.cm.x,
        pitch: x.cm.y,
        yaw: dir * x.cm.z,
    };
    BodyMomentDerivatives {
        forces: force_derivatives(t, fs, rates, refs),
        moments: MomentDerivatives {
            cl: signed(derive(&cr_u, None, fs, rates, refs), dir),
            cm: derive(&cm_u, None, fs, rates, refs),
            cn: signed(derive(&cn_u, None, fs, rates, refs), dir),
        },
        controls: t.derivs.d.iter().map(variable).collect(),
        designs: t.derivs.g.iter().map(variable).collect(),
        summary: StabilitySummary {
            neutral_point: neutral_point(xref, refs.cref, cm_al, cl_al),
            spiral: spiral_parameter(cr.beta, cr.r, cn.beta, cn.r),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dermats::{moment_derivatives, stability_rates, stability_summary};
    use crate::freestream::vinfab;
    use crate::sfforc::{Derivs, Loads};
    use proptest::prelude::*;
    use volar_geom::Vec3;
    use volar_math::Portable;

    const REFS: References = References {
        sref: 9.0,
        cref: 0.75,
        bref: 10.0,
    };

    /// One variable's sensitivities in the order AVL's names have: CLTOT,
    /// CYTOT, CDTOT, CMTOT(1), CMTOT(2), CMTOT(3).
    fn one(v: &[f64; 6]) -> LoadsDeriv {
        LoadsDeriv {
            // DERMATM reads none of the body-axis force sensitivities.
            cf: Vec3::new(1e9, -1e9, 1e9),
            cm: Vec3::new(v[3], v[4], v[5]),
            cl: v[0],
            cd: v[2],
            cy: v[1],
        }
    }

    /// Totals with the given sensitivities and `CLTOT_A`, `CDTOT_A`; the
    /// moments themselves are large, so a row that read them (as the ST
    /// listing's roll and yaw do) would show.
    fn totals(u: [[f64; 6]; 6], d: &[[f64; 6]], g: &[[f64; 6]], own: [f64; 2]) -> Totals {
        Totals {
            loads: Loads {
                cm: Vec3::new(1e6, 1e6, 1e6),
                cl_a: own[0],
                cd_a: own[1],
                ..Loads::ZERO
            },
            cdv: 0.0,
            derivs: Derivs {
                u: std::array::from_fn(|k| one(&u[k])),
                d: d.iter().map(one).collect(),
                g: g.iter().map(one).collect(),
            },
        }
    }

    /// Distinct, exactly representable numbers: variable `k`, quantity `l`.
    fn numbered(k: usize, l: usize) -> f64 {
        (8 * k + l + 1) as f64 / 64.0
    }

    /// DERMATM's WRITE statements, row by row (CL, CY, CD, roll, pitch,
    /// yaw): whether the printed value carries `DIR` (`D`) or not (`N`).
    /// The same six letters hold for the alpha and beta line, the rate
    /// line and the control and design lines.
    const PRINTED_WITH_DIR: [char; 6] = ['N', 'N', 'N', 'D', 'N', 'D'];
    /// Whether a row adds its own alpha term (`CLTOT_A`, `CDTOT_A`): the
    /// moments have none here.
    const OWN_ALPHA: [Option<usize>; 6] = [Some(0), None, Some(1), None, None, None];

    /// The rows of a result in the listing's order.
    fn state_rows(m: &BodyMomentDerivatives) -> [[f64; 5]; 6] {
        [
            m.forces.cl,
            m.forces.cy,
            m.forces.cd,
            m.moments.cl,
            m.moments.cm,
            m.moments.cn,
        ]
        .map(|d| [d.alpha, d.beta, d.p, d.q, d.r])
    }

    fn variable_rows(v: &VariableDerivative) -> [f64; 6] {
        [v.cl, v.cy, v.cd, v.roll, v.pitch, v.yaw]
    }

    /// DERMATM's formulas written out as in the Fortran, for one row.
    #[allow(clippy::too_many_arguments)]
    fn fortran_row(
        x_u: [f64; 6],
        x_a: f64,
        vinf_a: [f64; 3],
        vinf_b: [f64; 3],
        wrot_rx: [f64; 3],
        wrot_rz: [f64; 3],
        wrot_a: [f64; 3],
        print_dir: f64,
    ) -> [f64; 5] {
        let al = x_u[0] * vinf_a[0]
            + x_u[3] * wrot_a[0]
            + x_u[1] * vinf_a[1]
            + x_u[4] * wrot_a[1]
            + x_u[2] * vinf_a[2]
            + x_u[5] * wrot_a[2]
            + x_a;
        let be = x_u[0] * vinf_b[0] + x_u[1] * vinf_b[1] + x_u[2] * vinf_b[2];
        let rx = x_u[3] * wrot_rx[0] + x_u[5] * wrot_rx[2];
        let ry = x_u[4];
        let rz = x_u[5] * wrot_rz[2] + x_u[3] * wrot_rz[0];
        [
            print_dir * al,
            print_dir * be,
            print_dir * rx * 2.0 / REFS.bref,
            print_dir * ry * 2.0 / REFS.cref,
            print_dir * rz * 2.0 / REFS.bref,
        ]
    }

    #[test]
    fn every_row_has_avls_formula_sign_and_scale() {
        let u: [[f64; 6]; 6] = std::array::from_fn(|k| std::array::from_fn(|l| numbered(k, l)));
        let d: Vec<[f64; 6]> = (6..8)
            .map(|k| std::array::from_fn(|l| numbered(k, l)))
            .collect();
        let g: Vec<[f64; 6]> = (8..11)
            .map(|k| std::array::from_fn(|l| numbered(k, l)))
            .collect();
        let own = [0.375, -0.625];
        let t = totals(u, &d, &g, own);
        let (alpha, beta) = (0.3f64, -0.1f64);
        let wrot = Vec3::new(0.02, -0.01, 0.03);
        let fs = vinfab(alpha, beta);
        for dir in [-1.0, 1.0] {
            let rates = stability_rates(wrot, alpha, dir);
            let m = body_moment_derivatives(&t, &fs, &rates, dir, 0.25, REFS);
            // DERMATM's own set-up of the rates.
            let (ca, sa) = (alpha.pcos(), alpha.psin());
            let rx = (wrot.x * ca + wrot.z * sa) * dir;
            let rz = (wrot.z * ca - wrot.x * sa) * dir;
            let wrot_rx = [ca * dir, 0.0, sa * dir];
            let wrot_rz = [-sa * dir, 0.0, ca * dir];
            let wrot_a = [-rx * sa - rz * ca, 0.0, -rz * sa + rx * ca];
            let va = [fs.v_alpha.x, fs.v_alpha.y, fs.v_alpha.z];
            let vb = [fs.v_beta.x, fs.v_beta.y, fs.v_beta.z];
            let got = state_rows(&m);
            for row in 0..6 {
                let x_u: [f64; 6] = std::array::from_fn(|k| u[k][row]);
                let x_a = OWN_ALPHA[row].map_or(0.0, |i| own[i]);
                let print_dir = if PRINTED_WITH_DIR[row] == 'D' {
                    dir
                } else {
                    1.0
                };
                let want = fortran_row(x_u, x_a, va, vb, wrot_rx, wrot_rz, wrot_a, print_dir);
                for c in 0..5 {
                    let scale = want[c].abs().max(1.0);
                    assert!(
                        (got[row][c] - want[c]).abs() <= 4.0 * f64::EPSILON * scale,
                        "dir {dir} row {row} column {c}: {} vs {}",
                        got[row][c],
                        want[c]
                    );
                }
            }
            // Controls and design variables: the totals' own values.
            assert_eq!((m.controls.len(), m.designs.len()), (2, 3));
            for (v, raw) in m.controls.iter().zip(&d).chain(m.designs.iter().zip(&g)) {
                for (row, value) in variable_rows(v).iter().enumerate() {
                    let f = if PRINTED_WITH_DIR[row] == 'D' {
                        dir
                    } else {
                        1.0
                    };
                    assert_eq!(*value, f * raw[row], "dir {dir} row {row}");
                }
            }
        }
    }

    #[test]
    fn a_few_entries_written_out() {
        // No rotation, no angles: VINF_A = (0, 0, 1), VINF_B = (0, -1, 0),
        // WROT_RX = DIR (1, 0, 0), WROT_RZ = DIR (0, 0, 1).
        let u: [[f64; 6]; 6] = std::array::from_fn(|k| std::array::from_fn(|l| numbered(k, l)));
        let t = totals(u, &[[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]], &[], [0.5, 0.25]);
        let fs = vinfab(0.0, 0.0);
        let m = body_moment_derivatives(
            &t,
            &fs,
            &stability_rates(Vec3::ZERO, 0.0, -1.0),
            -1.0,
            0.25,
            REFS,
        );
        // CLa = CLTOT_U(3) + CLTOT_A; CDa = CDTOT_U(3) + CDTOT_A; CYa = CYTOT_U(3).
        assert_eq!(m.forces.cl.alpha, numbered(2, 0) + 0.5);
        assert_eq!(m.forces.cd.alpha, numbered(2, 2) + 0.25);
        assert_eq!(m.forces.cy.alpha, numbered(2, 1));
        // Cla = DIR*CMTOT_U(1,3); Cma = CMTOT_U(2,3); Clb = -DIR*CMTOT_U(1,2).
        assert_eq!(m.moments.cl.alpha, -numbered(2, 3));
        assert_eq!(m.moments.cm.alpha, numbered(2, 4));
        assert_eq!(m.moments.cl.beta, numbered(1, 3));
        // Clp = DIR*(CMTOT_U(1,4)*DIR)*2/BREF; Clq = DIR*CMTOT_U(1,5)*2/CREF;
        // Cmq = CMTOT_U(2,5)*2/CREF; Cnr = CMTOT_U(3,6)*2/BREF; CLr = DIR*CLTOT_U(6)*2/BREF.
        assert_eq!(m.moments.cl.p, numbered(3, 3) * 2.0 / 10.0);
        assert_eq!(m.moments.cl.q, -numbered(4, 3) * 2.0 / 0.75);
        assert_eq!(m.moments.cm.q, numbered(4, 4) * 2.0 / 0.75);
        assert_eq!(m.moments.cn.r, numbered(5, 5) * 2.0 / 10.0);
        assert_eq!(m.forces.cl.r, -numbered(5, 0) * 2.0 / 10.0);
        // The control column: CLd, CYd, CDd, DIR*CMTOT_D(1), CMTOT_D(2), DIR*CMTOT_D(3).
        assert_eq!(
            variable_rows(&m.controls[0]),
            [1.0, 2.0, 3.0, -4.0, 5.0, -6.0]
        );
        // XNP = XYZREF(1) - CREF*CM_AL/CL_AL.
        let (cm_al, cl_al) = (numbered(2, 4), numbered(2, 0) + 0.5);
        assert_eq!(m.summary.neutral_point, Some(0.25 - 0.75 * cm_al / cl_al));
        // BB = CR_BE*CN_RZ / (CR_RZ*CN_BE), per unit rate and without DIR
        // on the moments: CR_BE = -CMTOT_U(1,2), CN_RZ = DIR*CMTOT_U(3,6),
        // CR_RZ = DIR*CMTOT_U(1,6), CN_BE = -CMTOT_U(3,2).
        let bb = (-numbered(1, 3) * -numbered(5, 5)) / (-numbered(5, 3) * -numbered(1, 5));
        assert_eq!(m.summary.spiral, Some(bb));
    }

    #[test]
    fn the_two_end_numbers_can_be_missing() {
        let mut u = [[0.0; 6]; 6];
        // A yawing moment from sideslip and a rolling moment from yaw
        // rate whose product is just at AVL's limit: no spiral parameter.
        u[1][5] = -0.01;
        u[5][3] = 0.01;
        let fs = vinfab(0.0, 0.0);
        let rates = stability_rates(Vec3::ZERO, 0.0, -1.0);
        let m =
            body_moment_derivatives(&totals(u, &[], &[], [0.0; 2]), &fs, &rates, -1.0, 0.0, REFS);
        // No lift slope either.
        assert_eq!((m.summary.neutral_point, m.summary.spiral), (None, None));
        assert_eq!(m.summary.file_values(), (-1.0e30, -1.0e30));
        u[5][3] = 0.011;
        u[2][0] = 5.0;
        let m =
            body_moment_derivatives(&totals(u, &[], &[], [0.0; 2]), &fs, &rates, -1.0, 0.0, REFS);
        assert_eq!(m.summary.neutral_point, Some(0.0));
        assert_eq!(m.summary.spiral, Some(0.0));
    }

    fn six() -> impl Strategy<Value = [f64; 6]> {
        proptest::array::uniform6(-50.0f64..50.0)
    }

    proptest! {
        /// The ST listing's moments are these turned by alpha: roll and
        /// yaw about the stability axes are `Cl cos + Cn sin` and
        /// `Cn cos - Cl sin` of the body-axis ones (the printed values
        /// carry `DIR` in both listings), plus, for alpha only, the
        /// turn's own change with alpha. Forces, pitch and the neutral
        /// point are the same in both.
        #[test]
        fn the_st_moments_are_these_turned_by_alpha(
            u in proptest::array::uniform6(six()),
            d in proptest::collection::vec(six(), 0..4),
            own in proptest::array::uniform2(-5.0f64..5.0),
            alpha in -0.5f64..0.5,
            beta in -0.5f64..0.5,
            w in proptest::array::uniform3(-0.1f64..0.1),
            dir in prop_oneof![Just(-1.0f64), Just(1.0f64)],
        ) {
            let mut t = totals(u, &d, &[], own);
            t.loads.cm = Vec3::new(0.3, -0.7, 0.2);
            let fs = vinfab(alpha, beta);
            let rates = stability_rates(Vec3::new(w[0], w[1], w[2]), alpha, dir);
            let m = body_moment_derivatives(&t, &fs, &rates, dir, 0.4, REFS);
            let st = moment_derivatives(&t, &fs, &rates, alpha, dir, REFS);
            prop_assert_eq!(m.forces, crate::dermats::force_derivatives(&t, &fs, &rates, REFS));
            prop_assert_eq!(m.moments.cm, st.cm);
            let (ca, sa) = (alpha.pcos(), alpha.psin());
            let rows = state_rows(&m);
            let st_rows = [st.cl, st.cn].map(|x| [x.alpha, x.beta, x.p, x.q, x.r]);
            let size = rows[3].iter().chain(&rows[5]).fold(1.0f64, |a, x| a.max(x.abs()));
            // The printed moments: DIR on roll and yaw.
            let (l, n) = (dir * t.loads.cm.x, dir * t.loads.cm.z);
            for c in 0..5 {
                let own = if c == 0 { [-l * sa + n * ca, -n * sa - l * ca] } else { [0.0; 2] };
                let roll = rows[3][c] * ca + rows[5][c] * sa + own[0];
                let yaw = rows[5][c] * ca - rows[3][c] * sa + own[1];
                prop_assert!((roll - st_rows[0][c]).abs() <= 1e-13 * size, "roll {c}");
                prop_assert!((yaw - st_rows[1][c]).abs() <= 1e-13 * size, "yaw {c}");
            }
            let (st_controls, _) = crate::dermats::variable_derivatives(&t, alpha, dir);
            for (a, b) in m.controls.iter().zip(&st_controls) {
                prop_assert_eq!((a.cl, a.cy, a.cd, a.pitch), (b.cl, b.cy, b.cd, b.pitch));
                prop_assert!((a.roll * ca + a.yaw * sa - b.roll).abs() <= 1e-13 * 100.0);
                prop_assert!((a.yaw * ca - a.roll * sa - b.yaw).abs() <= 1e-13 * 100.0);
            }
            let end = stability_summary(&t, &fs, &rates, alpha, 0.4, REFS);
            prop_assert_eq!(m.summary.neutral_point, end.neutral_point);
        }

        /// At zero angle of attack the two listings' spiral parameters
        /// are the same number.
        #[test]
        fn at_zero_alpha_the_spiral_parameter_is_the_st_listings(
            u in proptest::array::uniform6(six()),
            beta in -0.5f64..0.5,
            dir in prop_oneof![Just(-1.0f64), Just(1.0f64)],
        ) {
            let t = totals(u, &[], &[], [0.0; 2]);
            let fs = vinfab(0.0, beta);
            let rates = stability_rates(Vec3::ZERO, 0.0, dir);
            let m = body_moment_derivatives(&t, &fs, &rates, dir, 0.0, REFS);
            let end = stability_summary(&t, &fs, &rates, 0.0, 0.0, REFS);
            prop_assert_eq!(m.summary.spiral, end.spiral);
        }
    }
}
