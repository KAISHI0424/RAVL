//! T2121: a swept horizontal tail's rate arm.
//!
//! The tail of T2113 (flat, chord 0.2, span 0.8: aspect ratio 4; 8
//! chordwise vortices, 12 strips per half) swept 30° (constant chord, so
//! every chord line is swept 30°), in free air at α = 0, with the
//! quarter point of its mean chord (at a quarter of the span) 2, 4 and 8
//! tail chords behind the reference point; reference chord 0.25 and area
//! 0.5 as before. AVL's `CL_q` and `Cm_q` against Etkin's estimates
//! `CL_q ≈ 2 CL_α l_r/c`, `Cm_q ≈ −2 CL_α l_t l_r/c²` with the rate arm
//! `l_r` at the mean chord's three-quarter point (`l_t + c_t/2`, which
//! held within 1.8% unswept, T2113) and at its quarter point.
//!
//! Findings (printed by this test):
//!
//! | arm | `CL_q` | 3c/4 / AVL | `Cm_q` | 3c/4 / AVL | c/4 / AVL |
//! |---|---|---|---|---|---|
//! | 2 | 4.1964 | 1.0324 | −6.6838 | 1.0371 | 0.830 |
//! | 4 | 7.6623 | 1.0178 | −24.2905 | 1.0274 | 0.913 |
//! | 8 | 14.5942 | 1.0093 | −92.7768 | 1.0161 | 0.956 |
//!
//! Swept 30° (`CL_α` 1.08311 against 1.15560 unswept) the three-quarter
//! chord estimate overshoots `Cm_q` by 3.7%, 2.7% and 1.6%: the row's 3%
//! fails at arm 2 and holds at 4 and 8. The reason is plain in `CL_q`:
//! moving the reference point only adds `CL_α` times the shift (the
//! solve is linear), so `CL_q c/(2 CL_α) − l_t` is one length `d` for a
//! planform, whatever the arm. It is 0.5177 tail chords unswept (just aft
//! of the three-quarter point's 0.5) and 0.4215 swept 30°: the swept
//! tail's rate lift acts ahead of its mean chord's three-quarter point.
//! With `d` in place of `c_t/2`, the `CL_q` estimate holds at every arm.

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

/// `(CL_α, CL_q, Cm_q)` of the swept tail alone, its mean chord's
/// quarter point `arm` tail chords behind the reference point, swept
/// `sweep_deg` degrees.
fn derivatives(arm: f64, sweep_deg: f64) -> (f64, f64, f64) {
    let tan = sweep_deg.to_radians().tan();
    let x_t = 0.25 * C_W + arm * C_T - C_T / 4.0 - B_T / 4.0 * tan;
    let x_tip = x_t + B_T / 2.0 * tan;
    let text = format!(
        "T\n0.0\n0 0 0.0\n{} {C_W} 2.0\n{} 0.0 0.0\n\
         SURFACE\nTail\n{NC} 0.0 12 -2.0\nYDUPLICATE\n0.0\nSECTION\n{x_t} 0.0 0.0 {C_T} 0.0\nSECTION\n{x_tip} {} 0.0 {C_T} 0.0\n",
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
fn swept_tail_rate_arm() {
    // Unswept: the planform's rate offset d (T2113's tail).
    let (cla0, clq0, _) = derivatives(4.0, 0.0);
    let d0 = (clq0 * C_W / (2.0 * cla0) - 4.0 * C_T) / C_T;
    println!("unswept: CL_a {cla0:.5}, rate offset d {d0:.4} tail chords");
    assert!((d0 - 0.5177).abs() < 1e-4, "unswept d {d0}");
    // (arm, CL_q, Cm_q) measured with AVL's numbers, swept 30 degrees.
    let want = [
        (2.0, 4.1964, -6.6838),
        (4.0, 7.6623, -24.2905),
        (8.0, 14.5942, -92.7768),
    ];
    let mut offsets = vec![];
    for (arm, want_clq, want_cmq) in want {
        let (cla, clq, cmq) = derivatives(arm, 30.0);
        let l_t = arm * C_T;
        let est = |l_r: f64| (2.0 * cla * l_r / C_W, -2.0 * cla * l_t * l_r / (C_W * C_W));
        let (q_l, q_m) = est(l_t);
        let (t_l, t_m) = est(l_t + C_T / 2.0);
        let d = (clq * C_W / (2.0 * cla) - l_t) / C_T;
        println!(
            "arm {arm}: CL_a {cla:.5}, CL_q {clq:.4} (c/4 {q_l:.4}, 3c/4 {t_l:.4}: {:.4}), Cm_q {cmq:.4} (c/4 {q_m:.4}: {:.4}, 3c/4 {t_m:.4}: {:.4}), d {d:.4}",
            t_l / clq,
            q_m / cmq,
            t_m / cmq
        );
        assert!((cla - 1.08311).abs() < 1e-4, "CL_a {cla}");
        assert!((clq - want_clq).abs() < 1e-3, "CL_q {clq} at arm {arm}");
        assert!(
            (cmq - want_cmq).abs() < 1e-3 * want_cmq.abs(),
            "Cm_q {cmq} at arm {arm}"
        );
        // Measured gap (the row's 3% fails at arm 2): the three-quarter
        // chord estimate overshoots by less than 4%, and by more than at
        // the next longer arm.
        assert!(
            t_m / cmq > 1.0 && t_m / cmq < 1.04,
            "3c/4 Cm_q {t_m} vs {cmq}"
        );
        assert!(q_m / cmq < 0.96, "c/4 Cm_q {q_m} vs {cmq}");
        offsets.push(d);
    }
    // One offset for the planform, whatever the arm (linear solve).
    for d in &offsets {
        assert!((d - offsets[0]).abs() < 1e-9, "offsets {offsets:?}");
    }
    assert!((offsets[0] - 0.4215).abs() < 1e-4, "swept d {}", offsets[0]);
    assert!(offsets[0] < d0 - 0.05, "swept offset not ahead of unswept");
}
