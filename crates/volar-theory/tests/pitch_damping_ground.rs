//! T2098: pitch damping of a wing-tail pair near the ground.
//!
//! The pair of T2094 (flat AR 8 wing of chord 0.25 and span 2; flat AR 4
//! tail of chord 0.2 and span 0.8, its quarter chord 4.2 wing chords
//! behind the wing's, one wing chord above the wing), over AVL's ground
//! plane at wing h/c 0.25 and 1 and in free air, at α = 0, reference
//! point at the wing's quarter chord. AVL's `Cm_q` and `CL_q` (stability
//! axes, per `q c/2V`) of the pair against:
//! - the sum of the wing alone and the tail alone at the same places
//!   (the interference left out: the wing's rate-induced load changes
//!   the downwash at the tail);
//! - Etkin's estimate `Cm_q ≈ Cm_q,w − 2 a_t V_H l_t/c`,
//!   `CL_q ≈ CL_q,w + 2 a_t V_H`, with the tail-alone slope `a_t`
//!   (on the tail's area) at its height.
//!
//! Findings:
//! - The ground raises the pair's damping: `Cm_q` −39.24 in free air,
//!   −40.83 at h/c 1 (×1.040) and −42.75 at 0.25 (×1.089); `CL_q` 14.83,
//!   15.67 and 18.04. The wing alone gains more (`CL_q` ×1.58 at 0.25)
//!   than the tail, which sits 1.25 wing chords up (`a_t` ×1.05).
//! - The sum of the parts is 3.4% above the pair's `Cm_q` in free air,
//!   1.7% at h/c 1 and 0.6% at 0.25 (`CL_q` 0.6%, 1.0%, 0.3% below): the
//!   wing's rate-induced load sends extra downwash to the tail, and the
//!   ground cuts that downwash as it cuts the α downwash (T2088).
//! - Etkin's estimate is 6.3%, 7.8% and 8.7% below `Cm_q` (`CL_q` 7.0%,
//!   7.2%, 5.9%): it leaves out the tail's own damping about its
//!   quarter chord (T416, T445). The row's 5% and 10% hold.

use std::path::Path;

use volar_aero::{
    OperatingPoint, force_derivatives, moment_derivatives, references, solve, stability_rates,
    vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const C_W: f64 = 0.25;
const C_T: f64 = 0.2;
const B_T: f64 = 0.8;
const X_T: f64 = 1.0;
const ZT: f64 = 1.0;
const NC: usize = 8;

/// `(CL_α, CL_q, Cm_q)` at α = 0 with the wing and/or the tail, ground
/// `hc` wing chords below the wing (None: free air).
fn derivatives(hc: Option<f64>, wing: bool, tail: bool) -> (f64, f64, f64) {
    let header = match hc {
        Some(h) => format!("0 1 {}", -h * C_W),
        None => "0 0 0.0".to_string(),
    };
    let w = format!(
        "SURFACE\nWing\n{NC} 0.0 24 -2.0\nYDUPLICATE\n0.0\nSECTION\n0.0 0.0 0.0 {C_W} 0.0\nSECTION\n0.0 1.0 0.0 {C_W} 0.0\n"
    );
    let t = format!(
        "SURFACE\nTail\n{NC} 0.0 12 -2.0\nYDUPLICATE\n0.0\nSECTION\n{X_T} 0.0 {z} {C_T} 0.0\nSECTION\n{X_T} {} {z} {C_T} 0.0\n",
        B_T / 2.0,
        z = ZT * C_W
    );
    let text = format!(
        "WT\n0.0\n{header}\n{} {C_W} 2.0\n{} 0.0 0.0\n{}{}",
        2.0 * C_W,
        0.25 * C_W,
        if wing { w.as_str() } else { "" },
        if tail { t.as_str() } else { "" }
    );
    let f = parse_avl(&text).unwrap();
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
    let fd = force_derivatives(&s.totals, &v, &rates, refs);
    let md = moment_derivatives(&s.totals, &v, &rates, 0.0, -1.0, refs);
    (fd.cl.alpha, fd.cl.q, md.cm.q)
}

#[test]
fn pitch_damping_near_the_ground() {
    let (s_w, s_t) = (2.0 * C_W, B_T * C_T);
    let arm = (X_T + C_T / 4.0 - C_W / 4.0) / C_W;
    // (h/c, Cm_q, parts, Etkin, CL_q, parts, Etkin)
    let want = [
        (
            Some(0.25),
            [-42.7497, -43.0125, -39.0299, 18.0434, 17.9829, 16.9792],
        ),
        (
            Some(1.0),
            [-40.8258, -41.5097, -37.6382, 15.6741, 15.5188, 14.5408],
        ),
        (
            None,
            [-39.2407, -40.5600, -36.7732, 14.8261, 14.7442, 13.7870],
        ),
    ];
    for (hc, w) in want {
        let (_, clq, cmq) = derivatives(hc, true, true);
        let (_, clq_w, cmq_w) = derivatives(hc, true, false);
        let (cla_t, clq_t, cmq_t) = derivatives(hc, false, true);
        let a_t = cla_t * s_w / s_t;
        let v_h = s_t * arm / s_w;
        let (etkin_m, etkin_l) = (cmq_w - 2.0 * a_t * v_h * arm, clq_w + 2.0 * a_t * v_h);
        println!(
            "h/c {hc:?}: Cm_q {cmq:.4} (parts {:.4}, Etkin {etkin_m:.4}), CL_q {clq:.4} (parts {:.4}, Etkin {etkin_l:.4}); wing alone Cm_q {cmq_w:.4} CL_q {clq_w:.4}; tail a_t {a_t:.4}",
            cmq_w + cmq_t,
            clq_w + clq_t
        );
        let got = [cmq, cmq_w + cmq_t, etkin_m, clq, clq_w + clq_t, etkin_l];
        for (g, w) in got.iter().zip(w) {
            assert!((g - w).abs() < 1e-3 * w.abs(), "{hc:?}: {got:?}");
        }
        // The row: the parts within 5%, Etkin within 10%.
        for (whole, part, est) in [(got[0], got[1], got[2]), (got[3], got[4], got[5])] {
            assert!((part / whole - 1.0).abs() < 0.05, "{hc:?}");
            assert!((est / whole - 1.0).abs() < 0.1, "{hc:?}");
        }
    }
}
