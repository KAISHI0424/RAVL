//! T1007: MODE's `X` animation with camera panning off (aplotmd.f's
//! `PLOTMD`): the trimmed aircraft's baseline flight path, integrated frame
//! by frame with AVL's predictor-corrector, plus the scaled mode. Level
//! flight moves `-V t / UNITL` along x with the trim attitude; a steady turn
//! turns the heading by `-r t` (AVL's body axes) and moves along the chords at the midpoint
//! headings, both to 1e-12; the moving frames are the path plus the panning
//! frames' mode part.

mod common;

use common::inputs_of;
use volar_dyn::animation::{baseline_path, mode_frames, moving_mode_frames};
use volar_dyn::eigen::eigenmodes;
use volar_dyn::sysmat::{ip, sysmat};
use volar_testdata::sys_dump;

const DTR: f64 = std::f64::consts::PI / 180.0;

fn parval(alpha: f64, theta: f64, rates: [f64; 3]) -> [f64; ip::TOT] {
    let mut p = [0.0; ip::TOT];
    p[ip::ALFA] = alpha;
    p[ip::THE] = theta;
    p[ip::ROTX..ip::ROTX + 3].copy_from_slice(&rates);
    p[ip::VEE] = 20.0;
    p
}

#[test]
fn level_flight_moves_straight_ahead() {
    for alpha in [0.0, 5.0, -3.0] {
        let p = parval(alpha, alpha, [0.0; 3]);
        let unitl = 0.5;
        let path = baseline_path(&p, 10.0, 1.0, unitl, 0.05, 41);
        assert_eq!(path.len(), 41);
        let mut t = 0.0;
        for (k, pt) in path.iter().enumerate() {
            if k > 0 {
                t += 0.05;
            }
            assert_eq!(pt.time, t);
            assert_eq!(pt.angles, [0.0, alpha * DTR, 0.0]);
            let want = -t * 20.0 / unitl;
            assert!((pt.position[0] - want).abs() <= 1e-12 * want.abs().max(1.0));
            assert!(pt.position[1].abs() <= 1e-12 * want.abs().max(1.0));
            assert!(pt.position[2].abs() <= 1e-12 * want.abs().max(1.0));
        }
    }
    assert!(baseline_path(&parval(0.0, 0.0, [0.0; 3]), 1.0, 1.0, 1.0, 0.1, 0).is_empty());
}

#[test]
fn steady_turn_follows_midpoint_chords() {
    let (bref, unitl, v, dtimed) = (10.0, 1.0, 20.0, 0.05);
    for rb in [0.05, -0.02, 0.3] {
        let p = parval(0.0, 0.0, [0.0, 0.0, rb]);
        let path = baseline_path(&p, bref, 1.0, unitl, dtimed, 30);
        let r = rb * 2.0 / bref;
        let dtime = dtimed * v / unitl;
        let ntime = ((r.abs() * dtime / 0.02) as usize).max(1);
        let dt = dtime / ntime as f64;
        let (mut psi, mut x, mut y) = (0.0f64, 0.0f64, 0.0f64);
        for (k, pt) in path.iter().enumerate() {
            if k > 0 {
                for _ in 0..ntime {
                    // AVL's body axes (x aft, z up) turn the heading by -r.
                    let mid = psi - 0.5 * dt * r;
                    x -= dt * mid.cos();
                    y += dt * mid.sin();
                    psi -= dt * r;
                }
            }
            let peak = x.abs().max(y.abs()).max(1.0);
            assert!(
                (pt.angles[2] - psi).abs() <= 1e-12 * psi.abs().max(1.0),
                "{rb} {k}"
            );
            assert_eq!(&pt.angles[..2], &[0.0, 0.0]);
            assert!((pt.position[0] - x).abs() <= 1e-12 * peak, "{rb} {k} x");
            assert!((pt.position[1] - y).abs() <= 1e-12 * peak, "{rb} {k} y");
            assert!(pt.position[2].abs() <= 1e-12 * peak);
            // On a circle of radius 1 / |r| about (0, -1 / r) up to the
            // chords' shortening (dpsi^2 / 24 per step).
            let rad = (x.powi(2) + (y + 1.0 / r).powi(2)).sqrt();
            assert!((rad * r.abs() - 1.0).abs() <= 1e-4 * k as f64 + 1e-12);
        }
    }
}

#[test]
fn moving_frames_are_the_path_plus_the_mode() {
    let st = &sys_dump("plane").unwrap()[0];
    let inp = inputs_of(&st.state);
    let a = sysmat(&inp).unwrap().a;
    let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
    let path = baseline_path(&inp.parval, inp.bref, inp.cref, inp.unitl, 0.025, 81);
    let times: Vec<f64> = path.iter().map(|p| p.time).collect();
    let trim = [
        inp.parval[ip::PHI] * DTR,
        inp.parval[ip::THE] * DTR,
        inp.parval[ip::PSI] * DTR,
    ];
    for m in &modes {
        for eigenf in [1.0, -2.0] {
            let moving = moving_mode_frames(
                m,
                &inp.parval,
                inp.bref,
                inp.cref,
                inp.unitl,
                eigenf,
                0.025,
                81,
            );
            let panning = mode_frames(m, &inp.parval, inp.bref, inp.unitl, eigenf, &times);
            for ((mv, pn), pt) in moving.iter().zip(&panning).zip(&path) {
                assert_eq!(mv.time, pt.time);
                let peak = pt
                    .position
                    .iter()
                    .chain(&pn.position)
                    .fold(1.0f64, |p, x| p.max(x.abs()));
                for (k, tk) in trim.iter().enumerate() {
                    let want = pt.position[k] + pn.position[k];
                    assert!((mv.position[k] - want).abs() <= 1e-12 * peak);
                    let want = pt.angles[k] + (pn.angles[k] - tk);
                    assert!((mv.angles[k] - want).abs() <= 1e-12 * 4.0);
                }
            }
        }
        // Zero amplitude: exactly the path.
        for (mv, pt) in moving_mode_frames(
            m,
            &inp.parval,
            inp.bref,
            inp.cref,
            inp.unitl,
            0.0,
            0.025,
            81,
        )
        .iter()
        .zip(&path)
        {
            assert_eq!(mv.position, pt.position);
            assert_eq!(mv.angles, pt.angles);
        }
    }
}
