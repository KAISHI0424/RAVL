//! T867: zero-order-hold responses against the continuous step and doublet
//! responses at the sample times, and `Phi = exp(A dt)`, on every sample
//! system with a `sys.txt` dump.

use faer::Mat;
use volar_dyn::response::{discretize, doublet_response, expm, sampled_response, step_response};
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

fn peak(xs: &[[f64; NSYS]]) -> f64 {
    xs.iter()
        .flatten()
        .map(|v| v.abs())
        .fold(0.0, f64::max)
        .max(1e-300)
}

#[test]
fn held_step_and_doublet_on_every_sample_system() {
    let (mut systems, mut worst) = (0, 0.0f64);
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let ss = sysmat(&inputs_of(&s.state)).unwrap();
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
            let dt = 0.05;
            let (phi, _) = discretize(&ss.a, &b, dt);
            let e = expm(&Mat::<f64>::from_fn(NSYS, NSYS, |i, j| ss.a[i][j] * dt));
            for i in 0..NSYS {
                for j in 0..NSYS {
                    assert!(
                        (phi[i][j] - e[(i, j)]).abs() <= 1e-13 * e[(i, j)].abs().max(1.0),
                        "{name} Phi ({i},{j})"
                    );
                }
            }
            let times: Vec<f64> = (0..=40).map(|k| dt * f64::from(k)).collect();
            // Held step.
            let held = sampled_response(&ss.a, &b, dt, &vec![u.clone(); 40]);
            let cont: Vec<[f64; NSYS]> = times
                .iter()
                .map(|&t| {
                    if t == 0.0 {
                        [0.0; NSYS]
                    } else {
                        step_response(&ss.a, &b, &u, &[t])[0]
                    }
                })
                .collect();
            let p = peak(&cont);
            for (k, (h, c)) in held.iter().zip(&cont).enumerate() {
                for i in 0..NSYS {
                    let d = (h[i] - c[i]).abs() / p;
                    assert!(
                        d <= 1e-12,
                        "{name} run {} step k {k} state {i}: {d:e}",
                        s.run
                    );
                    worst = worst.max(d);
                }
            }
            // Held doublet: +u for 10 samples, -u for 10, then 0.
            let neg: Vec<f64> = u.iter().map(|v| -v).collect();
            let zero = vec![0.0; u.len()];
            let us: Vec<Vec<f64>> = (0..40)
                .map(|k| {
                    if k < 10 {
                        u.clone()
                    } else if k < 20 {
                        neg.clone()
                    } else {
                        zero.clone()
                    }
                })
                .collect();
            let held = sampled_response(&ss.a, &b, dt, &us);
            let cont = doublet_response(&ss.a, &b, &u, 10.0 * dt, &times);
            let p = peak(&cont);
            for (k, (h, c)) in held.iter().zip(&cont).enumerate() {
                for i in 0..NSYS {
                    let d = (h[i] - c[i]).abs() / p;
                    assert!(
                        d <= 1e-12,
                        "{name} run {} doublet k {k} state {i}: {d:e}",
                        s.run
                    );
                    worst = worst.max(d);
                }
            }
            systems += 1;
        }
    }
    assert_eq!(systems, 39);
    eprintln!("worst {worst:e}");
}

#[test]
fn first_order_lag_samples() {
    let k = 2.0;
    let mut a = [[0.0; NSYS]; NSYS];
    a[0][0] = -k;
    let mut b = vec![vec![0.0]; NSYS];
    b[0] = vec![1.0];
    let dt = 0.1;
    let (phi, gamma) = discretize(&a, &b, dt);
    assert!((phi[0][0] - (-k * dt).exp()).abs() <= 1e-15);
    assert!((gamma[0][0] - (1.0 - (-k * dt).exp()) / k).abs() <= 1e-15);
    let x = sampled_response(&a, &b, dt, &[vec![1.0], vec![0.0], vec![-3.0]]);
    assert_eq!(x.len(), 4);
    let g = (1.0 - (-k * dt).exp()) / k;
    let p = (-k * dt).exp();
    let want = [0.0, g, p * g, p * p * g - 3.0 * g];
    for (x, w) in x.iter().zip(want) {
        assert!((x[0] - w).abs() <= 1e-15, "{} vs {w}", x[0]);
    }
}
