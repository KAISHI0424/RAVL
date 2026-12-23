//! T110: an independent check of the time responses on plane (every run
//! case of its `sys.txt` dump): the matrix-exponential responses
//! (`initial_response`, `step_response`) against classical fourth-order
//! Runge-Kutta integration of `x' = A x + B u`, and the free response of
//! the eight dynamic states against the modal solution
//! `sum v_k (w_k^H x0) exp(lambda_k t)` (left and right eigenvectors, T866).

// Index loops kept: they read like the matrix formulas they check.
#![allow(clippy::needless_range_loop)]

use volar_dyn::eigen::{eigenmodes, left_modes};
use volar_dyn::response::{initial_response, step_response};
use volar_dyn::sysmat::{NSYS, SysInputs, ip, sysmat};
use volar_testdata::{SysState, sys_dump};

fn inputs_of(st: &SysState) -> SysInputs {
    let half = |v: &[f64; 6], m: usize| [v[3 * m], v[3 * m + 1], v[3 * m + 2]];
    SysInputs {
        parval: st.parval.clone().try_into().unwrap(),
        unitl: st.refs[0],
        sref: st.refs[1],
        cref: st.refs[2],
        bref: st.refs[3],
        amass: st.amass,
        ainer: st.ainer,
        vinf: st.vinf,
        wrot: st.wrot,
        cftot: half(&st.ftot, 0),
        cmtot: half(&st.ftot, 1),
        cftot_u: st.ftot_u.map(|r| half(&r, 0)),
        cmtot_u: st.ftot_u.map(|r| half(&r, 1)),
        cftot_d: st.ftot_d.iter().map(|r| half(r, 0)).collect(),
        cmtot_d: st.ftot_d.iter().map(|r| half(r, 1)).collect(),
    }
}

type State = [f64; NSYS];

/// RK4 of `x' = A x + f` from `x0` over `steps` steps of `dt`.
fn rk4(a: &[[f64; NSYS]; NSYS], f: &State, x0: &State, dt: f64, steps: usize) -> State {
    let rhs = |x: &State| -> State {
        std::array::from_fn(|i| a[i].iter().zip(x).map(|(p, v)| p * v).sum::<f64>() + f[i])
    };
    let axpy = |x: &State, k: &State, h: f64| -> State { std::array::from_fn(|i| x[i] + h * k[i]) };
    let mut x = *x0;
    for _ in 0..steps {
        let k1 = rhs(&x);
        let k2 = rhs(&axpy(&x, &k1, dt / 2.0));
        let k3 = rhs(&axpy(&x, &k2, dt / 2.0));
        let k4 = rhs(&axpy(&x, &k3, dt));
        x = std::array::from_fn(|i| x[i] + dt / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]));
    }
    x
}

fn peak(x: &State) -> f64 {
    x.iter().map(|v| v.abs()).fold(0.0, f64::max).max(1e-300)
}

#[test]
fn plane_responses_agree_three_ways() {
    let dumps = sys_dump("plane").unwrap();
    assert!(!dumps.is_empty());
    let (mut worst_rk, mut worst_modal) = (0.0f64, 0.0f64);
    for s in &dumps {
        let inp = inputs_of(&s.state);
        let ss = sysmat(&inp).unwrap();
        let a = ss.a;
        // A perturbation of the eight dynamic states (u, w, q, theta, v, p,
        // r, phi), as a gust or a release from a held attitude.
        let mut x0 = [0.0; NSYS];
        x0[..8].copy_from_slice(&[0.5, -0.3, 0.02, 0.01, 0.4, -0.05, 0.03, 0.02]);
        let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
        assert_eq!(modes.len(), 8, "run {}", s.run);
        let left = left_modes(&a, &modes).unwrap();
        for t in [0.5, 2.0, 10.0] {
            let steps = (t / 1e-3_f64).round() as usize;
            let dt = t / steps as f64;
            let ex = initial_response(&a, &x0, &[t])[0];
            let rk = rk4(&a, &[0.0; NSYS], &x0, dt, steps);
            let p = peak(&ex);
            for i in 0..NSYS {
                let d = (ex[i] - rk[i]).abs() / p;
                assert!(
                    d <= 1e-6,
                    "run {} t {t} state {i}: exp {} rk4 {}",
                    s.run,
                    ex[i],
                    rk[i]
                );
                worst_rk = worst_rk.max(d);
            }
            // Modal solution of the dynamic states.
            for i in 0..8 {
                let (mut re, mut im) = (0.0, 0.0);
                for (m, l) in modes.iter().zip(&left) {
                    let (mut cr, mut ci) = (0.0, 0.0);
                    for (k, w) in l.vector.iter().enumerate() {
                        cr += w.re * x0[k];
                        ci -= w.im * x0[k];
                    }
                    let g = (m.value.re * t).exp();
                    let (es, ec) = (m.value.im * t).sin_cos();
                    let (er, ei) = (g * ec, g * es);
                    let (vr, vi) = (m.vector[i].re, m.vector[i].im);
                    let (pr, pi) = (vr * cr - vi * ci, vr * ci + vi * cr);
                    re += pr * er - pi * ei;
                    im += pr * ei + pi * er;
                }
                let d = (re - ex[i]).hypot(im) / p;
                assert!(
                    d <= 1e-6,
                    "run {} t {t} state {i}: modal {re} {im} vs exp {}",
                    s.run,
                    ex[i]
                );
                worst_modal = worst_modal.max(d);
            }
        }
        // A control step (or, without controls, a unit forcing).
        let nc = ss.b.first().map_or(0, Vec::len);
        let (b, u): (Vec<Vec<f64>>, Vec<f64>) = if nc == 0 {
            (
                (0..NSYS).map(|i| vec![1.0 / (i as f64 + 1.0)]).collect(),
                vec![1.0],
            )
        } else {
            (
                ss.b.clone(),
                (0..nc).map(|n| 0.01 * (n as f64 + 1.0)).collect(),
            )
        };
        let f: State = std::array::from_fn(|i| b[i].iter().zip(&u).map(|(x, y)| x * y).sum());
        for t in [1.0, 5.0] {
            let steps = (t / 1e-3_f64).round() as usize;
            let st = step_response(&a, &b, &u, &[t])[0];
            let rk = rk4(&a, &f, &[0.0; NSYS], t / steps as f64, steps);
            let p = peak(&st);
            for i in 0..NSYS {
                let d = (st[i] - rk[i]).abs() / p;
                assert!(
                    d <= 1e-6,
                    "run {} step t {t} state {i}: exp {} rk4 {}",
                    s.run,
                    st[i],
                    rk[i]
                );
                worst_rk = worst_rk.max(d);
            }
        }
    }
    eprintln!(
        "runs {}, worst rk4 {worst_rk:e}, worst modal {worst_modal:e}",
        dumps.len()
    );
}
