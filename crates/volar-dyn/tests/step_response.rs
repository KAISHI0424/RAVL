//! T340: the matrix exponential and the step response of the linear
//! system, against closed forms (a first-order lag, an undamped
//! oscillator, a pure integrator) and against the semigroup identity
//! `x(2t) = x(t) + exp(A t) x(t)` on every sample system with a `sys.txt`
//! dump.

use faer::Mat;
use proptest::prelude::*;
use volar_dyn::response::{expm, step_response};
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

fn zero_b(nc: usize) -> Vec<Vec<f64>> {
    vec![vec![0.0; nc]; NSYS]
}

#[test]
fn first_order_lag() {
    for k in [0.01, 0.5, 3.0, 40.0] {
        let mut a = [[0.0; NSYS]; NSYS];
        a[3][3] = -k;
        let mut b = zero_b(2);
        b[3] = vec![2.0, -0.5];
        let u = [0.3, 1.0];
        let times = [0.0, 0.01, 0.1, 1.0, 5.0, 30.0];
        for (t, x) in times.iter().zip(step_response(&a, &b, &u, &times)) {
            let bu = 2.0 * 0.3 - 0.5;
            let want = bu / k * (1.0 - (-k * t).exp());
            let scale = (bu / k).abs();
            assert!(
                (x[3] - want).abs() <= 1e-12 * scale,
                "k {k} t {t}: {} vs {want}",
                x[3]
            );
            for (i, v) in x.iter().enumerate().filter(|&(i, _)| i != 3) {
                assert_eq!(*v, 0.0, "state {i} moved");
            }
        }
    }
}

#[test]
fn undamped_oscillator() {
    // x0' = w x1, x1' = -w x0 + b u: x1 = (b u / w) sin(w t),
    // x0 = (b u / w) (1 - cos(w t)).
    for w in [0.2, 1.0, 7.5] {
        let mut a = [[0.0; NSYS]; NSYS];
        a[0][1] = w;
        a[1][0] = -w;
        let mut b = zero_b(1);
        b[1] = vec![1.5];
        let times: Vec<f64> = (0..40).map(|i| 0.37 * f64::from(i)).collect();
        for (t, x) in times.iter().zip(step_response(&a, &b, &[1.0], &times)) {
            let g = 1.5 / w;
            let (s, c) = (w * t).sin_cos();
            assert!(
                (x[1] - g * s).abs() <= 1e-9 * g,
                "w {w} t {t}: x1 {} vs {}",
                x[1],
                g * s
            );
            assert!(
                (x[0] - g * (1.0 - c)).abs() <= 1e-9 * g,
                "w {w} t {t}: x0 {}",
                x[0]
            );
        }
    }
}

#[test]
fn pure_integrator_and_zero_time() {
    let a = [[0.0; NSYS]; NSYS];
    let b: Vec<Vec<f64>> = (0..NSYS).map(|i| vec![i as f64 - 5.0]).collect();
    let x = step_response(&a, &b, &[2.0], &[0.0, 3.0]);
    assert!(x[0].iter().all(|&v| v == 0.0));
    for (i, v) in x[1].iter().enumerate() {
        let want = (i as f64 - 5.0) * 2.0 * 3.0;
        assert!((v - want).abs() <= 1e-14 * 36.0, "state {i}: {v} vs {want}");
    }
}

#[test]
fn expm_closed_forms() {
    // Diagonal (scaling path for the large entries), rotation, nilpotent.
    let d = Mat::<f64>::from_fn(4, 4, |i, j| {
        if i == j {
            [-60.0, -1.0, 0.0, 2.5][i]
        } else {
            0.0
        }
    });
    let e = expm(&d);
    for i in 0..4 {
        let want = [-60.0f64, -1.0, 0.0, 2.5][i].exp();
        assert!(
            (e[(i, i)] - want).abs() <= 1e-13 * want.max(1e-300),
            "diag {i}: {} vs {want}",
            e[(i, i)]
        );
    }
    for th in [0.3, 2.0, 25.0] {
        let r = Mat::<f64>::from_fn(2, 2, |i, j| [[0.0, th], [-th, 0.0]][i][j]);
        let e = expm(&r);
        let (s, c) = th.sin_cos();
        let want = [[c, s], [-s, c]];
        for i in 0..2 {
            for j in 0..2 {
                assert!(
                    (e[(i, j)] - want[i][j]).abs() <= 1e-12 * th.max(1.0),
                    "theta {th} ({i},{j})"
                );
            }
        }
    }
    let n = Mat::<f64>::from_fn(3, 3, |i, j| if j == i + 1 { 2.0 } else { 0.0 });
    let e = expm(&n);
    let want = [[1.0, 2.0, 2.0], [0.0, 1.0, 2.0], [0.0, 0.0, 1.0]];
    for i in 0..3 {
        for j in 0..3 {
            assert!(
                (e[(i, j)] - want[i][j]).abs() <= 1e-14,
                "nilpotent ({i},{j})"
            );
        }
    }
}

fn expm_state(a: &[[f64; NSYS]; NSYS], t: f64) -> Mat<f64> {
    expm(&Mat::<f64>::from_fn(NSYS, NSYS, |i, j| a[i][j] * t))
}

#[test]
fn semigroup_on_every_sample_system() {
    let mut systems = 0;
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let ss = sysmat(&inputs_of(&s.state)).unwrap();
            let nc = ss.b.first().map_or(0, Vec::len);
            let u: Vec<f64> = (0..nc).map(|n| 0.01 * (n as f64 + 1.0)).collect();
            // A unit control step when there are no controls: drive the
            // states through B = identity-like column instead.
            let (b, u) = if nc == 0 {
                (
                    (0..NSYS).map(|i| vec![1.0 / (i as f64 + 1.0)]).collect(),
                    vec![1.0],
                )
            } else {
                (ss.b.clone(), u)
            };
            for t in [0.1, 1.0, 4.0] {
                let x = step_response(&ss.a, &b, &u, &[t, 2.0 * t]);
                let e = expm_state(&ss.a, t);
                let peak = x[1].iter().map(|v| v.abs()).fold(0.0, f64::max).max(1e-300);
                for i in 0..NSYS {
                    let ex: f64 = (0..NSYS).map(|j| e[(i, j)] * x[0][j]).sum();
                    let want = x[0][i] + ex;
                    assert!(
                        (x[1][i] - want).abs() <= 1e-9 * peak,
                        "{name} run {} t {t} state {i}: {} vs {want}",
                        s.run,
                        x[1][i]
                    );
                }
            }
            systems += 1;
        }
    }
    assert_eq!(systems, 39);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// exp(A) exp(-A) = I and exp(A)^2 = exp(2A) for random matrices.
    #[test]
    fn expm_inverse_and_square(r in prop::collection::vec(-2.0f64..2.0, 36)) {
        let a = Mat::<f64>::from_fn(6, 6, |i, j| r[i * 6 + j]);
        let (e, ei, e2) = (expm(&a), expm(&(&a * faer::Scale(-1.0))), expm(&(&a * faer::Scale(2.0))));
        let p = &e * &ei;
        let sq = &e * &e;
        let peak = (0..6).flat_map(|i| (0..6).map(move |j| (i, j))).map(|(i, j)| e2[(i, j)].abs()).fold(0.0, f64::max);
        for i in 0..6 {
            for j in 0..6 {
                let id = if i == j { 1.0 } else { 0.0 };
                prop_assert!((p[(i, j)] - id).abs() <= 1e-9, "inverse ({}, {}): {}", i, j, p[(i, j)]);
                prop_assert!((sq[(i, j)] - e2[(i, j)]).abs() <= 1e-11 * peak, "square ({}, {})", i, j);
            }
        }
    }
}
