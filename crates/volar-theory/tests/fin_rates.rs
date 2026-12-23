//! T450: the vertical fin's rate derivatives against Etkin's fin
//! formulas (Etkin & Reid, *Dynamics of Flight*, sec. 5.7-5.8): the fin
//! as a side-force `CY_β,f` acting at arm `l_f` behind and `z_f` above
//! the reference point, with the rates turned into a local sideslip
//! `β = (r l_f − p z_f)/V`-type sum:
//! `CY_p = 2 CY_β,f z_f/b`, `Cn_p = −2 CY_β,f l_f z_f/b²`,
//! `Cl_p = 2 CY_β,f (z_f/b)²`, `CY_r = −2 CY_β,f l_f/b`,
//! `Cl_r = −2 CY_β,f l_f z_f/b²`, `Cn_r = 2 CY_β,f (l_f/b)²`.
//!
//! A rectangular fin (chord 0.6, height 1, root on the wing plane) at
//! arms 2, 3, 4 behind the reference point (`l_f/b` = 1/3, 1/2, 2/3)
//! of a rectangular wing (AR 6, span `b` = 6), alone and on the wing.
//! The fin's share is the derivative with the fin minus without; the
//! arms are the lattice's own, `l_f = −Cn_β,f b/CY_β,f`,
//! `z_f = Cl_β,f b/CY_β,f`.
//!
//! Findings:
//! - Fin alone: `CY_p` and `Cn_p` follow the formulas exactly (1e-10:
//!   a linear sideslip along the fin's height has the force and centre of
//!   the uniform one); `Cl_p` is 14.8% above, the fin's own roll damping
//!   about its mid-height.
//! - `CY_r` and `Cn_r` are 9-20% above the formulas, the more so for
//!   short arms: the yaw rate also curves the flow along the fin's chord
//!   (the fin's own `CL_q`, T446), which acts like an arm `0.6 c_f`
//!   longer: `CY_r/formula − 1` times `l_f` is constant to 0.1%; `Cn_r`
//!   follows `1 + Δ/l_f + κ/l_f²` with the same Δ and `κ` ≈ 0.056 (the
//!   fin's own damping about its quarter chord).
//! - On the wing: the rolling wing's sidewash reverses the fin's `CY_p`
//!   (+0.0045 against −0.036 alone) and its `Cn_p`, and nearly cancels
//!   its `Cl_p`; the yaw-rate shares hardly change (`CY_r` within 0.1%).
//!   The formulas, which leave the sidewash out, miss `CY_p` in sign.
//! - The row's 10% therefore fails for `CY_r`, `Cn_r` at short arms, for
//!   `Cl_p`, and for every roll-rate share on the wing.

use std::path::Path;

use volar_aero::{
    ForceDerivatives, MomentDerivatives, OperatingPoint, force_derivatives, moment_derivatives,
    references, solve, stability_rates, vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const B: f64 = 6.0;
const FIN_CHORD: f64 = 0.6;

/// Wing and/or fin (quarter chord `l` behind the reference point).
fn file(l: f64, wing: bool, fin: bool) -> String {
    let mut s = format!("F\n0.0\n0 0 0.0\n6.0 1.0 {B}\n0.25 0.0 0.0\n");
    if wing {
        s += "SURFACE\nWing\n8 1.0 24 -2.0\nYDUPLICATE\n0.0\n\
              SECTION\n0.0 0.0 0.0 1.0 0.0\nSECTION\n0.0 3.0 0.0 1.0 0.0\n";
    }
    if fin {
        let x = 0.25 + l - FIN_CHORD / 4.0;
        s += &format!(
            "SURFACE\nFin\n8 1.0 16 1.0\n\
             SECTION\n{x} 0.0 0.0 {FIN_CHORD} 0.0\nSECTION\n{x} 0.0 1.0 {FIN_CHORD} 0.0\n"
        );
    }
    s
}

fn derivatives(text: &str) -> (ForceDerivatives, MomentDerivatives) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, 0.0, -1.0);
    let refs = references(&f.header);
    let v = vinfab(0.0, 0.0);
    (
        force_derivatives(&s.totals, &v, &rates, refs),
        moment_derivatives(&s.totals, &v, &rates, 0.0, -1.0, refs),
    )
}

/// The fin's share `[CY_β, Cl_β, Cn_β, CY_p, Cl_p, Cn_p, CY_r, Cl_r, Cn_r]`.
fn fin_share(l: f64, wing: bool) -> [f64; 9] {
    let pick = |(f, m): (ForceDerivatives, MomentDerivatives)| {
        [
            f.cy.beta, m.cl.beta, m.cn.beta, f.cy.p, m.cl.p, m.cn.p, f.cy.r, m.cl.r, m.cn.r,
        ]
    };
    let with = pick(derivatives(&file(l, wing, true)));
    if !wing {
        return with;
    }
    let without = pick(derivatives(&file(l, true, false)));
    std::array::from_fn(|k| with[k] - without[k])
}

/// Etkin's `[CY_p, Cl_p, Cn_p, CY_r, Cl_r, Cn_r]` from the share's own
/// `CY_β` and arms.
fn formulas(s: &[f64; 9]) -> [f64; 6] {
    let cyb = s[0];
    let lf = -s[2] / cyb;
    let zf = s[1] / cyb;
    [
        2.0 * cyb * zf,
        2.0 * cyb * zf * zf,
        -2.0 * cyb * lf * zf,
        -2.0 * cyb * lf,
        -2.0 * cyb * lf * zf,
        2.0 * cyb * lf * lf,
    ]
}

#[test]
fn fin_rate_derivatives_against_etkin() {
    let mut deltas = Vec::new();
    let mut yaw = Vec::new();
    for l in [2.0, 3.0, 4.0] {
        let alone = fin_share(l, false);
        let f = formulas(&alone);
        let ratio = |k: usize| alone[k + 3] / f[k];
        // The fin alone acts at mid-height.
        assert!((alone[1] / alone[0] * B - 0.5).abs() < 1e-10, "{l}: z_f");
        // Roll-rate side force and yaw: exact.
        assert!((ratio(0) - 1.0).abs() < 1e-10, "{l}: CY_p {}", ratio(0));
        assert!((ratio(2) - 1.0).abs() < 1e-10, "{l}: Cn_p {}", ratio(2));
        // Roll damping: the fin's own about its mid-height on top.
        assert!((ratio(1) - 1.14757).abs() < 1e-4, "{l}: Cl_p {}", ratio(1));
        // Yaw rate: CY_r and Cl_r share one longer effective arm.
        assert!(
            (ratio(4) / ratio(3) - 1.0).abs() < 1e-9,
            "{l}: Cl_r {}",
            ratio(4)
        );
        let lf = -alone[2] / alone[0] * B;
        deltas.push((ratio(3) - 1.0) * lf);
        yaw.push((lf, ratio(5)));

        // On the wing: the rolling wing's sidewash.
        let on = fin_share(l, true);
        let g = formulas(&on);
        assert!(
            on[3] > 0.004 && alone[3] < -0.03,
            "{l}: CY_p {} {}",
            on[3],
            alone[3]
        );
        assert!(
            on[5] / g[2] < -0.13 && on[5] / g[2] > -0.15,
            "{l}: Cn_p {}",
            on[5] / g[2]
        );
        assert!((on[4] / g[1]).abs() < 0.04, "{l}: Cl_p {}", on[4] / g[1]);
        assert!(
            (on[6] / alone[6] - 1.0).abs() < 1e-3,
            "{l}: CY_r {} {}",
            on[6],
            alone[6]
        );
    }
    // CY_r/formula − 1 = Δ/l_f with Δ = 0.6 c_f at every arm.
    for d in &deltas {
        assert!((d / deltas[0] - 1.0).abs() < 1e-3, "{deltas:?}");
    }
    assert!((deltas[0] / FIN_CHORD - 0.6).abs() < 0.01, "{deltas:?}");
    // Cn_r/formula = 1 + Δ/l + κ/l²: the same Δ, κ the fin's own damping.
    let [(l1, r1), (l2, r2), (l3, r3)] = [yaw[0], yaw[1], yaw[2]];
    let kappa = ((r1 - 1.0) * l1 - (r3 - 1.0) * l3) / (1.0 / l1 - 1.0 / l3);
    let delta = (r1 - 1.0) * l1 - kappa / l1;
    assert!((delta / deltas[0] - 1.0).abs() < 2e-3, "{delta} {deltas:?}");
    assert!(kappa > 0.04 && kappa < 0.07, "{kappa}");
    let middle = 1.0 + delta / l2 + kappa / (l2 * l2);
    assert!((middle / r2 - 1.0).abs() < 1e-4, "{middle} {r2}");
}
