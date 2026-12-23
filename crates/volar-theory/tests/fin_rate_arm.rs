//! T2111: the fin's rate arm.
//!
//! The fin of T2110 alone (chord 0.2, height 0.3: aspect ratio 1.5) in
//! free air, its quarter chord 2, 4 and 8 fin chords behind the
//! reference point, at α = 0. AVL's `Cn_r` and `CY_r` (stability axes,
//! per `r b/2V`, `b` = 2) against Etkin's estimates with the yaw rate's
//! sideslip angle taken at the fin's quarter chord (`l_f`) and at its
//! three-quarter chord (`l_f + c_f/2`, where a lumped vortex's control
//! point sits): `Cn_r ≈ −2 a_f S_f l_f l_r/(S b²)`,
//! `CY_r ≈ 2 a_f S_f l_r/(S b)` with `l_r` the rate arm and `a_f` the
//! fin's own slope.
//!
//! Findings:
//! - The three-quarter chord is the right rate arm: with it Etkin's
//!   estimates are within 2.6%, 0.7% and 0.2% of AVL's `Cn_r` and 2.1%,
//!   1.2% and 0.6% of `CY_r` at arms of 2, 4 and 8 fin chords (the row's
//!   2% fails at arm 2, recorded); with the quarter chord they are 22%,
//!   12% and 6% low, in line with T2110's 9.6% at its arm of 4.9 fin
//!   chords.
//! - What is left at short arms falls as the arm grows, likely because
//!   the yaw rate also curves the flow along the fin's chord (a
//!   camber-like angle change of `r c/V` across it), which a single rate
//!   arm leaves out.

use std::path::Path;

use volar_aero::{
    OperatingPoint, force_derivatives, moment_derivatives, references, solve, stability_rates,
    vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const C_W: f64 = 0.25;
const C_F: f64 = 0.2;
const H_F: f64 = 0.3;
const NC: usize = 8;

/// `(CY_β, CY_r, Cn_r)` (stability axes) of the fin alone with its
/// quarter chord `arm` fin chords behind the reference point.
fn derivatives(arm: f64) -> (f64, f64, f64) {
    let header = "0 0 0.0";
    let x_f = 0.25 * C_W + arm * C_F - C_F / 4.0;
    let f = format!(
        "SURFACE\nFin\n{NC} 0.0 16 1.0\nCOMPONENT\n1\nSECTION\n{x_f} 0.0 0.0 {C_F} 0.0\nSECTION\n{x_f} 0.0 {H_F} {C_F} 0.0\n"
    );
    let text = format!(
        "F\n0.0\n{header}\n{} {C_W} 2.0\n{} 0.0 0.0\n{f}",
        2.0 * C_W,
        0.25 * C_W,
    );
    let file = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&file, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: file.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&file, &mesh, &op, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, 0.0, -1.0);
    let refs = references(&file.header);
    let v = vinfab(0.0, 0.0);
    let fd = force_derivatives(&s.totals, &v, &rates, refs);
    let md = moment_derivatives(&s.totals, &v, &rates, 0.0, -1.0, refs);
    (fd.cy.beta, fd.cy.r, md.cn.r)
}

#[test]
fn fin_rate_arm() {
    let (s, s_f, span) = (2.0 * C_W, C_F * H_F, 2.0);
    // (arm, Cn_r, CY_r, 3c/4 estimate over AVL for each)
    let want = [
        (2.0, -0.02489, 0.12391, 0.9745, 0.9786),
        (4.0, -0.08794, 0.22091, 0.9928, 0.9880),
        (8.0, -0.33046, 0.41493, 0.9981, 0.9936),
    ];
    let mut last = 0.0;
    for (arm, w_n, w_y, w_rn, w_ry) in want {
        let (cyb, cyr, cnr) = derivatives(arm);
        let a_f = cyb.abs() * s / s_f;
        let l_f = arm * C_F;
        let est = |l_r: f64| {
            (
                -2.0 * a_f * s_f * l_f * l_r / (s * span * span),
                2.0 * a_f * s_f * l_r / (s * span),
            )
        };
        let (q_n, q_y) = est(l_f);
        let (t_n, t_y) = est(l_f + C_F / 2.0);
        println!(
            "arm {arm}: Cn_r {cnr:.5} (c/4 {q_n:.5}, 3c/4 {t_n:.5}: {:.4}), CY_r {cyr:.5} (c/4 {q_y:.5}, 3c/4 {t_y:.5}: {:.4})",
            t_n / cnr,
            t_y / cyr
        );
        assert!(
            (cnr - w_n).abs() < 2e-5 && (cyr - w_y).abs() < 2e-5,
            "{arm}: {cnr} {cyr}"
        );
        assert!(
            (t_n / cnr - w_rn).abs() < 2e-4 && (t_y / cyr - w_ry).abs() < 2e-4,
            "{arm}"
        );
        // The three-quarter-chord arm within 3% (measured) and closing
        // with the arm; the quarter chord's further off.
        assert!(
            (t_n / cnr - 1.0).abs() < 0.03 && (t_y / cyr - 1.0).abs() < 0.03,
            "{arm}"
        );
        assert!(q_n / cnr < t_n / cnr && t_n / cnr > last, "{arm}");
        last = t_n / cnr;
    }
}
