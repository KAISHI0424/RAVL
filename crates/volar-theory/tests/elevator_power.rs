//! T453: elevator power against the tail-volume estimate (Etkin & Reid,
//! *Dynamics of Flight*, sec. 2.7: `Cm_δe = −a_t τ V_H`, `CL_δe = a_t τ
//! S_t/S`, with `a_t` the tail's lift slope on its own area, `τ` its
//! elevator effectiveness `CL_δ/CL_α` and `V_H = S_t l_t/(S c)`).
//!
//! The AR 6 wing and AR 5.3 tail of T445 (tail 0.3 and 0.6 wing chords
//! above the wing plane, arms `l_t/c` = 3, 4, 5 from the wing's quarter
//! chord, the reference point, to the tail's), with a full-span elevator
//! hinged at 70% of the tail chord. `a_t` and `τ` are the isolated
//! tail's (lattice: 4.048 per radian, `τ` = 0.638).
//!
//! Findings:
//! - `Cm_δe` is 1.9-3.1% above the estimate, the more for short arms.
//! - The tail alone at the same place explains it: its elevator load acts
//!   0.23 tail chords behind the tail's quarter chord (the flap's camber
//!   load sits aft), so the arm is longer by a fixed `Δ`:
//!   `Cm_δe/estimate − 1 = Δ/l_t`, constant over the arms to 0.1%.
//! - The wing adds lift: the elevator's load sends an upwash forward, so
//!   `CL_δe` is 5.5%, 3.2%, 2.0% above the tail's alone (0.3 c), falling
//!   with the arm; it acts near the reference point, so `Cm_δe` drops by
//!   only 0.2-0.4% against the tail alone.
//! - The tail's height (0.3 or 0.6 c) changes `Cm_δe` by under 0.1%.
//! - The row's 10% holds at every arm.

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const AR: f64 = 6.0;
/// Wing chord (span 2).
const C: f64 = 2.0 / AR;
const TAIL_CHORD: f64 = 0.15;
const TAIL_SEMISPAN: f64 = 0.4;

/// Wing and/or tail (leading edge at `xt`, height `h`, elevator hinged at
/// 70% chord); reference point at the wing's quarter chord.
fn file(xt: f64, h: f64, wing: bool) -> String {
    let mut s = format!(
        "T\n0.0\n0 0 0.0\n{} {C} 2.0\n{} 0.0 0.0\n",
        2.0 * C,
        C / 4.0
    );
    if wing {
        s += &format!(
            "SURFACE\nWing\n4 1.0 32 1.0\nYDUPLICATE\n0.0\n\
             SECTION\n0.0 0.0 0.0 {C} 0.0\nSECTION\n0.0 1.0 0.0 {C} 0.0\n"
        );
    }
    let control = "CONTROL\nelev 1.0 0.7 0.0 0.0 0.0 1.0\n";
    s += &format!(
        "SURFACE\nTail\n8 1.0 12 1.0\nYDUPLICATE\n0.0\n\
         SECTION\n{xt} 0.0 {h} {TAIL_CHORD} 0.0\n{control}\
         SECTION\n{xt} {TAIL_SEMISPAN} {h} {TAIL_CHORD} 0.0\n{control}"
    );
    s
}

/// `(CL, CL_δe, Cm_δe)` at α, per radian of elevator.
fn solve_at(text: &str, alpha: f64) -> (f64, f64, f64) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let k = 180.0 / PI;
    let d = &s.totals.derivs.d[0];
    (s.totals.loads.cl, d.cl * k, d.cm.y * k)
}

#[test]
fn elevator_power_against_tail_volume_estimate() {
    let s_w = 2.0 * C;
    let s_t = 2.0 * TAIL_SEMISPAN * TAIL_CHORD;
    // The isolated tail: a_t and τ.
    let (cl0, cld_t, _) = solve_at(&file(0.0, 0.0, false), 0.0);
    let (cl1, _, _) = solve_at(&file(0.0, 0.0, false), 0.01);
    let cla_t = (cl1 - cl0) / 0.01;
    let a_t = cla_t * s_w / s_t;
    let tau = cld_t / cla_t;
    assert!(
        (a_t - 4.048).abs() < 2e-3 && (tau - 0.638).abs() < 1e-3,
        "{a_t} {tau}"
    );

    let mut offsets = Vec::new();
    for h in [0.3, 0.6] {
        let mut last_gain = f64::INFINITY;
        for arm in [3.0, 4.0, 5.0] {
            let lt = arm * C;
            let xt = C / 4.0 + lt - TAIL_CHORD / 4.0;
            let estimate = -a_t * tau * s_t * lt / (s_w * C);
            let (_, cld, cmd) = solve_at(&file(xt, h * C, true), 0.0);
            let (_, cld_alone, cmd_alone) = solve_at(&file(xt, h * C, false), 0.0);
            // The tail alone is the same wherever it sits.
            assert!(
                (cld_alone - cld_t).abs() < 1e-10 * cld_t,
                "{h} {arm}: {cld_alone}"
            );
            // Its elevator load acts a fixed Δ behind its quarter chord.
            offsets.push((cmd_alone / estimate - 1.0) * lt);
            let r = cmd / estimate;
            assert!(r > 1.018 && r < 1.032, "{h} {arm}: Cm_δe {r}");
            // The wing's extra lift, falling with the arm, near the
            // reference point.
            let gain = cld / cld_alone - 1.0;
            assert!(
                gain > 0.019 && gain < 0.056 && gain < last_gain,
                "{h} {arm}: {gain}"
            );
            last_gain = gain;
            let drop = cmd / cmd_alone;
            assert!(drop > 0.995 && drop < 1.0, "{h} {arm}: {drop}");
        }
    }
    for d in &offsets {
        assert!((d / offsets[0] - 1.0).abs() < 1e-3, "{offsets:?}");
    }
    let delta = offsets[0] / TAIL_CHORD;
    assert!(delta > 0.2 && delta < 0.26, "Δ/c_t {delta}");
}
