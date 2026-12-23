//! T2113: the horizontal tail's rate arm.
//!
//! The tail of T2098 alone (flat, chord 0.2, span 0.8: aspect ratio 4;
//! 8 equally spaced chordwise vortices, 12 strips per half) in free air,
//! its quarter chord 2, 4 and 8 tail chords behind the reference point,
//! at α = 0, with the wing's reference chord 0.25 and area 0.5. AVL's
//! `Cm_q` and `CL_q` (stability axes, per `q c/2V`) against Etkin's
//! estimates `CL_q ≈ 2 CL_α l_r/c`, `Cm_q ≈ −2 CL_α l_t l_r/c²` (`CL_α`
//! the tail's own slope on the reference area, `l_t` the arm to its
//! quarter chord) with the rate arm `l_r` at the tail's quarter chord and
//! at its three-quarter chord (as for the fin, T2111).
//!
//! Findings (printed by this test):
//!
//! | arm (tail chords) | `CL_q` | 3c/4 estimate / AVL | `Cm_q` | 3c/4 / AVL | c/4 / AVL |
//! |---|---|---|---|---|---|
//! | 2 | 4.6552 | 0.9930 | −7.5310 | 0.9821 | 0.786 |
//! | 4 | 8.3531 | 0.9961 | −26.7602 | 0.9950 | 0.884 |
//! | 8 | 15.7490 | 0.9979 | −100.7189 | 0.9987 | 0.940 |
//!
//! With the rate arm at the three-quarter chord, Etkin's estimates are
//! within 1.8% of AVL's at every arm (the row's 3% holds), closing in as
//! the arm grows; with the quarter-chord arm `Cm_q` is 21%, 12% and 6%
//! low, as for the fin (T2111).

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
const NC: usize = 8;

/// `(CL_α, CL_q, Cm_q)` of the tail alone, its quarter chord `arm` tail
/// chords behind the reference point.
fn derivatives(arm: f64) -> (f64, f64, f64) {
    let x_t = 0.25 * C_W + arm * C_T - C_T / 4.0;
    let text = format!(
        "T\n0.0\n0 0 0.0\n{} {C_W} 2.0\n{} 0.0 0.0\n\
         SURFACE\nTail\n{NC} 0.0 12 -2.0\nYDUPLICATE\n0.0\nSECTION\n{x_t} 0.0 0.0 {C_T} 0.0\nSECTION\n{x_t} {} 0.0 {C_T} 0.0\n",
        2.0 * C_W,
        0.25 * C_W,
        B_T / 2.0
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
fn tail_rate_arm() {
    // (arm, CL_q, Cm_q) measured with AVL's numbers.
    let want = [
        (2.0, 4.6552, -7.5310),
        (4.0, 8.3531, -26.7602),
        (8.0, 15.7490, -100.7189),
    ];
    for (arm, want_clq, want_cmq) in want {
        let (cla, clq, cmq) = derivatives(arm);
        let l_t = arm * C_T;
        let est = |l_r: f64| (2.0 * cla * l_r / C_W, -2.0 * cla * l_t * l_r / (C_W * C_W));
        let (q_l, q_m) = est(l_t);
        let (t_l, t_m) = est(l_t + C_T / 2.0);
        println!(
            "arm {arm}: CL_q {clq:.4} (c/4 {q_l:.4}, 3c/4 {t_l:.4}: {:.4}), Cm_q {cmq:.4} (c/4 {q_m:.4}, 3c/4 {t_m:.4}: {:.4})",
            t_l / clq,
            t_m / cmq
        );
        assert!((clq - want_clq).abs() < 1e-3, "CL_q {clq} at arm {arm}");
        assert!(
            (cmq - want_cmq).abs() < 1e-3 * want_cmq.abs().max(1.0),
            "Cm_q {cmq}"
        );
        // The row's band: the three-quarter-chord estimate within 3%.
        assert!((t_l / clq - 1.0).abs() < 0.03, "CL_q 3c/4 {t_l} vs {clq}");
        assert!((t_m / cmq - 1.0).abs() < 0.03, "Cm_q 3c/4 {t_m} vs {cmq}");
        // The quarter-chord arm is clearly short on Cm_q (5% or more).
        assert!(q_m / cmq < 0.95, "Cm_q c/4 {q_m} vs {cmq}");
    }
}
