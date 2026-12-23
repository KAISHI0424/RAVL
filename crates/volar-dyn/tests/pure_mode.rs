//! T890: an initial state along one mode stays in that mode: the free
//! response from `mode_initial_state` equals `Re(a v exp(lambda t))` at 20
//! times for every mode of plane's run case (real and oscillatory, stable
//! and growing), for two amplitudes, to 1e-10 of the peak plus the drift
//! the eigenvector's own residual allows (`10 |A v - lambda v| t`, which
//! matters only for the slowly growing spiral at 176 s).

mod common;

use common::inputs_of;
use volar_dyn::eigen::{Complex, eigenmodes};
use volar_dyn::response::{initial_response, mode_initial_state};
use volar_dyn::sysmat::{NSYS, ip, sysmat};
use volar_testdata::sys_dump;

#[test]
fn every_plane_mode_stays_pure() {
    let s = &sys_dump("plane").unwrap()[0];
    let inp = inputs_of(&s.state);
    let a = sysmat(&inp).unwrap().a;
    let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
    let (mut real, mut complex, mut worst) = (0, 0, 0.0f64);
    for m in &modes {
        let l = m.value;
        let size = l.re.hypot(l.im);
        // The eigenvector's own residual |A v - lambda v|: a state off the
        // mode by that much drifts out of it at about that rate.
        let res = (0..NSYS)
            .map(|i| {
                let (mut re, mut im) = (0.0, 0.0);
                for (aij, v) in a[i].iter().zip(&m.vector) {
                    re += aij * v.re;
                    im += aij * v.im;
                }
                re -= l.re * m.vector[i].re - l.im * m.vector[i].im;
                im -= l.re * m.vector[i].im + l.im * m.vector[i].re;
                re * re + im * im
            })
            .sum::<f64>()
            .sqrt();
        let times: Vec<f64> = (0..20).map(|k| 3.0 / size * f64::from(k) / 19.0).collect();
        for amp in [Complex { re: 1.0, im: 0.0 }, Complex { re: 0.3, im: -0.7 }] {
            let x0 = mode_initial_state(m, amp);
            let got = initial_response(&a, &x0, &times);
            let want: Vec<[f64; NSYS]> = times
                .iter()
                .map(|&t| {
                    // a exp(lambda t)
                    let g = (l.re * t).exp();
                    let (c, sn) = ((l.im * t).cos(), (l.im * t).sin());
                    let e = Complex {
                        re: g * (amp.re * c - amp.im * sn),
                        im: g * (amp.re * sn + amp.im * c),
                    };
                    std::array::from_fn(|i| e.re * m.vector[i].re - e.im * m.vector[i].im)
                })
                .collect();
            let peak = want.iter().flatten().fold(0.0f64, |x, y| x.max(y.abs()));
            for (k, (g, w)) in got.iter().zip(&want).enumerate() {
                for i in 0..NSYS {
                    let d = (g[i] - w[i]).abs() / peak;
                    worst = worst.max(d);
                    let growth = (l.re * times[k]).exp().max(1.0);
                    let tol = 1e-10 + 10.0 * res * times[k] * growth / peak;
                    assert!(d <= tol, "mode {l:?} k {k} state {i}: {d:e} > {tol:e}");
                }
            }
        }
        if l.im == 0.0 {
            real += 1;
        } else {
            complex += 1;
        }
    }
    // Plane: roll, spiral and three conjugate pairs.
    assert_eq!((real, complex), (2, 6));
    assert!(
        modes.iter().any(|m| m.value.re > 0.0),
        "a growing mode is covered"
    );
    eprintln!("worst {worst:e} of peak");
}
