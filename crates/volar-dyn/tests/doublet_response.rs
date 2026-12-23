//! T341: doublet and initial-state responses against the closed forms of a
//! first-order lag, and their superposition with step responses on every
//! sample system with a `sys.txt` dump.

use volar_dyn::response::{doublet_response, initial_response, step_response};
use volar_dyn::sysmat::{NSYS, SysInputs, sysmat};
use volar_testdata::{SYS_CASES, SysState, sys_dump};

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

/// Closed form of the lag `x' = -k x + bu` after a doublet of half period
/// `h`.
fn lag_doublet(k: f64, bu: f64, h: f64, t: f64) -> f64 {
    let s = |t: f64| {
        if t <= 0.0 {
            0.0
        } else {
            bu / k * (1.0 - (-k * t).exp())
        }
    };
    s(t) - 2.0 * s(t - h) + s(t - 2.0 * h)
}

#[test]
fn first_order_lag_doublet_and_release() {
    for k in [0.05, 1.0, 12.0] {
        let mut a = [[0.0; NSYS]; NSYS];
        a[5][5] = -k;
        let mut b = vec![vec![0.0]; NSYS];
        b[5] = vec![0.8];
        let h = 0.7;
        let times: Vec<f64> = (0..30).map(|i| 0.13 * f64::from(i)).collect();
        let x = doublet_response(&a, &b, &[1.0], h, &times);
        for (t, x) in times.iter().zip(&x) {
            let want = lag_doublet(k, 0.8, h, *t);
            assert!(
                (x[5] - want).abs() <= 1e-9 * (0.8 / k),
                "k {k} t {t}: {} vs {want}",
                x[5]
            );
        }
        // Released from x0: x0 exp(-k t).
        let mut x0 = [0.0; NSYS];
        x0[5] = -2.5;
        for (t, x) in times.iter().zip(initial_response(&a, &x0, &times)) {
            let want = -2.5 * (-k * t).exp();
            assert!(
                (x[5] - want).abs() <= 1e-9 * 2.5,
                "k {k} t {t}: {} vs {want}",
                x[5]
            );
        }
    }
}

#[test]
fn superposition_on_every_sample_system() {
    let mut systems = 0;
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let ss = sysmat(&inputs_of(&s.state)).unwrap();
            let nc = ss.b.first().map_or(0, Vec::len);
            let (b, u) = if nc == 0 {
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
            let h = 0.5;
            let times = [0.25, 0.5, 0.9, 1.0, 1.6, 3.0];
            let d = doublet_response(&ss.a, &b, &u, h, &times);
            for (k, &t) in times.iter().enumerate() {
                // After the doublet the state is the free response from the
                // state at its end: x(t) = exp(A (t - 2h)) x(2h).
                if t > 2.0 * h {
                    let end = doublet_response(&ss.a, &b, &u, h, &[2.0 * h])[0];
                    let free = initial_response(&ss.a, &end, &[t - 2.0 * h])[0];
                    let peak = free.iter().map(|v| v.abs()).fold(0.0, f64::max).max(1e-300);
                    for i in 0..NSYS {
                        assert!(
                            (d[k][i] - free[i]).abs() <= 1e-9 * peak,
                            "{name} run {} t {t} state {i}: {} vs {}",
                            s.run,
                            d[k][i],
                            free[i]
                        );
                    }
                }
                // Before the reversal it is the step response itself, bit
                // for bit.
                if t <= h {
                    assert_eq!(d[k], step_response(&ss.a, &b, &u, &[t])[0]);
                }
            }
            // The free response is linear in x0.
            let x0: [f64; NSYS] = std::array::from_fn(|i| 0.1 * (i as f64 - 3.0));
            let twice: [f64; NSYS] = std::array::from_fn(|i| 2.0 * x0[i]);
            let (r1, r2) = (
                initial_response(&ss.a, &x0, &[2.0])[0],
                initial_response(&ss.a, &twice, &[2.0])[0],
            );
            for i in 0..NSYS {
                assert!((r2[i] - 2.0 * r1[i]).abs() <= 1e-14 * r1[i].abs().max(1.0));
            }
            systems += 1;
        }
    }
    assert_eq!(systems, 39);
}
