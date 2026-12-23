//! T2110: yaw damping of a wing-fin pair near the ground.
//!
//! The wing-fin pair of T2104 (flat AR 8 wing of span 2 and chord 0.25;
//! fin of chord 0.2 and height 0.3, its quarter chord 4.2 wing chords
//! behind the wing's, root in the wing's plane; one `COMPONENT`) over
//! AVL's ground plane at wing h/c 0.25 and 1 and in free air, at α = 0,
//! about the wing's quarter chord. AVL's `Cn_r` and `CY_r` (stability
//! axes, per `r b/2V`) against the sum of the wing alone and the fin
//! alone, and against Etkin's fin estimates `Cn_r ≈ −2 a_f V_V l_f/b`,
//! `CY_r ≈ 2 a_f V_V` (`V_V = S_f l_f/(S b)`, `a_f` the fin-alone slope
//! on its own area at its place, `l_f` from the reference point to the
//! fin's quarter chord).
//!
//! Findings:
//! - The ground raises the yaw damping as it raises the fin's slope:
//!   `Cn_r` −0.1309 in free air, ×1.0089 at h/c 1 and ×1.0467 at 0.25
//!   (the fin's `CY_β` ×1.0093 and ×1.0471, T2104). The flat wing at
//!   α = 0 has no yaw damping of its own, and the pair equals its parts
//!   to 0.02%.
//! - Etkin's estimates are 9.6% (`Cn_r`) and 10.1% (`CY_r`) below AVL at
//!   every height, likely because the fin feels the rate angle at its
//!   three-quarter chord, behind the quarter chord the arm is taken to
//!   (T2111 checks this). The row's 5% and 15% hold.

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
const X_F: f64 = 1.0;
const NC: usize = 8;

/// `(CY_β, CY_r, Cn_r)` (stability axes) with the wing and/or the fin,
/// ground `hc` wing chords below (None: free air).
fn derivatives(hc: Option<f64>, wing: bool, fin: bool) -> (f64, f64, f64) {
    let header = match hc {
        Some(h) => format!("0 1 {}", -h * C_W),
        None => "0 0 0.0".to_string(),
    };
    let w = format!(
        "SURFACE\nWing\n{NC} 0.0 24 -2.0\nCOMPONENT\n1\nYDUPLICATE\n0.0\nSECTION\n0.0 0.0 0.0 {C_W} 0.0\nSECTION\n0.0 1.0 0.0 {C_W} 0.0\n"
    );
    let f = format!(
        "SURFACE\nFin\n{NC} 0.0 16 1.0\nCOMPONENT\n1\nSECTION\n{X_F} 0.0 0.0 {C_F} 0.0\nSECTION\n{X_F} 0.0 {H_F} {C_F} 0.0\n"
    );
    let text = format!(
        "WF\n0.0\n{header}\n{} {C_W} 2.0\n{} 0.0 0.0\n{}{}",
        2.0 * C_W,
        0.25 * C_W,
        if wing { w.as_str() } else { "" },
        if fin { f.as_str() } else { "" }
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
fn yaw_damping_near_the_ground() {
    let (s, s_f, span) = (2.0 * C_W, C_F * H_F, 2.0);
    let l_f = X_F + C_F / 4.0 - C_W / 4.0;
    // (h/c, Cn_r, Etkin Cn_r, CY_r, Etkin CY_r)
    let want = [
        (Some(0.25), [-0.13699, -0.12382, 0.27878, 0.25077]),
        (Some(1.0), [-0.13205, -0.11935, 0.26881, 0.24172]),
        (None, [-0.13088, -0.11825, 0.26643, 0.23949]),
    ];
    for (hc, w) in want {
        let (_, cyr, cnr) = derivatives(hc, true, true);
        let (_, cyr_w, cnr_w) = derivatives(hc, true, false);
        let (cyb_f, cyr_f, cnr_f) = derivatives(hc, false, true);
        let a_f = cyb_f.abs() * s / s_f;
        let v_v = s_f * l_f / (s * span);
        let (etkin_n, etkin_y) = (-2.0 * a_f * v_v * l_f / span, 2.0 * a_f * v_v);
        println!(
            "h/c {hc:?}: Cn_r {cnr:.5} (parts {:.5}, Etkin {etkin_n:.5}), CY_r {cyr:.5} (parts {:.5}, Etkin {etkin_y:.5}); wing alone Cn_r {cnr_w:.6} CY_r {cyr_w:.6}; a_f {a_f:.4}",
            cnr_w + cnr_f,
            cyr_w + cyr_f
        );
        let got = [cnr, etkin_n, cyr, etkin_y];
        for (g, w) in got.iter().zip(w) {
            assert!((g - w).abs() < 2e-5, "{hc:?}: {got:?}");
        }
        assert!(cnr_w.abs() < 1e-9 && cyr_w.abs() < 1e-9, "{cnr_w} {cyr_w}");
        // The row: the parts within 5%, Etkin within 15%.
        assert!(
            ((cnr_w + cnr_f) / cnr - 1.0).abs() < 0.05
                && ((cyr_w + cyr_f) / cyr - 1.0).abs() < 0.05
        );
        assert!(
            (etkin_n / cnr - 1.0).abs() < 0.15 && (etkin_y / cyr - 1.0).abs() < 0.15,
            "{hc:?}"
        );
    }
}
