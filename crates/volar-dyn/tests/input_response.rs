//! T887: first-order-hold responses to sampled input histories. A ramp
//! into decoupled first-order states equals the closed form; a constant
//! history equals `step_response`; a ramp into every sample system equals
//! the exponential of the bordered matrix over the whole time; refusals
//! give exact messages.

mod common;

use common::inputs_of;
use faer::Mat;
use volar_dyn::response::{InputError, expm, input_response, step_response};
use volar_dyn::sysmat::{NSYS, sysmat};
use volar_testdata::{SYS_CASES, sys_dump};

fn peak(xs: &[[f64; NSYS]]) -> f64 {
    xs.iter()
        .flatten()
        .map(|v| v.abs())
        .fold(0.0, f64::max)
        .max(1e-300)
}

/// A named system: A, B and a control vector.
type System = (String, [[f64; NSYS]; NSYS], Vec<Vec<f64>>, Vec<f64>);

/// The sample systems' A and B (a made-up column when a case has no
/// controls) with a control vector of the right length.
fn systems() -> Vec<System> {
    let mut out = Vec::new();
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
            out.push((format!("{name} run {}", s.run), ss.a, b, u));
        }
    }
    out
}

#[test]
fn ramp_into_first_order_states_equals_the_closed_form() {
    // x_i' = -a_i x_i + u with u = s t: x_i = (s / a_i) (t - (1 - exp(-a_i t)) / a_i).
    let rates: [f64; NSYS] = std::array::from_fn(|i| 0.25 * (i as f64 + 1.0));
    let a: [[f64; NSYS]; NSYS] =
        std::array::from_fn(|i| std::array::from_fn(|j| if i == j { -rates[i] } else { 0.0 }));
    let b: Vec<Vec<f64>> = (0..NSYS).map(|_| vec![1.0]).collect();
    let slope = 0.3;
    let dt = 0.05;
    let times: Vec<f64> = (0..=100).map(|k| dt * f64::from(k)).collect();
    let inputs: Vec<Vec<f64>> = times.iter().map(|&t| vec![slope * t]).collect();
    let got = input_response(&a, &b, &times, &inputs).unwrap();
    let want: Vec<[f64; NSYS]> = times
        .iter()
        .map(|&t| {
            std::array::from_fn(|i| {
                let r = rates[i];
                slope / r * (t + (-r * t).exp_m1() / r)
            })
        })
        .collect();
    let p = peak(&want);
    let mut worst = 0.0f64;
    for (k, (g, w)) in got.iter().zip(&want).enumerate() {
        for i in 0..NSYS {
            let d = (g[i] - w[i]).abs() / p;
            worst = worst.max(d);
            assert!(d <= 1e-12, "k {k} state {i}: {} vs {} ({d:e})", g[i], w[i]);
        }
    }
    eprintln!("worst {worst:e} of peak");
}

#[test]
fn constant_history_equals_the_step_response_on_every_sample_system() {
    let (mut n, mut worst) = (0, 0.0f64);
    let t0 = 1.0;
    let dt = 0.1;
    let times: Vec<f64> = (0..=10).map(|k| t0 + dt * f64::from(k)).collect();
    for (what, a, b, u) in systems() {
        let got = input_response(&a, &b, &times, &vec![u.clone(); times.len()]).unwrap();
        let mut want = vec![[0.0; NSYS]];
        let since: Vec<f64> = times[1..].iter().map(|t| t - t0).collect();
        want.extend(step_response(&a, &b, &u, &since));
        let p = peak(&want);
        for (k, (g, w)) in got.iter().zip(&want).enumerate() {
            for i in 0..NSYS {
                let d = (g[i] - w[i]).abs() / p;
                worst = worst.max(d);
                assert!(d <= 1e-12, "{what} k {k} state {i}: {d:e}");
            }
        }
        n += 1;
    }
    assert_eq!(n, 39);
    eprintln!("worst {worst:e} of peak");
}

#[test]
fn ramp_on_every_sample_system_equals_one_exponential() {
    // u = s t from 0: x(T) is the third block column of
    // exp([[A T, B T, 0], [0, 0, I], [0, 0, 0]]) times s T.
    let (mut n, mut worst) = (0, 0.0f64);
    let dt = 0.1;
    let times: Vec<f64> = (0..=10).map(|k| dt * f64::from(k)).collect();
    for (what, a, b, s) in systems() {
        let nc = s.len();
        let inputs: Vec<Vec<f64>> = times
            .iter()
            .map(|&t| s.iter().map(|v| v * t).collect())
            .collect();
        let got = input_response(&a, &b, &times, &inputs).unwrap();
        let want: Vec<[f64; NSYS]> = times
            .iter()
            .map(|&t| {
                let m = NSYS + 2 * nc;
                let e = expm(&Mat::<f64>::from_fn(m, m, |i, j| {
                    if i < NSYS && j < NSYS {
                        a[i][j] * t
                    } else if i < NSYS && j < NSYS + nc {
                        b[i][j - NSYS] * t
                    } else if i >= NSYS && i < NSYS + nc && j == i + nc {
                        1.0
                    } else {
                        0.0
                    }
                }));
                std::array::from_fn(|i| (0..nc).map(|c| e[(i, NSYS + nc + c)] * s[c] * t).sum())
            })
            .collect();
        let p = peak(&want);
        for (k, (g, w)) in got.iter().zip(&want).enumerate() {
            for i in 0..NSYS {
                let d = (g[i] - w[i]).abs() / p;
                worst = worst.max(d);
                assert!(d <= 1e-12, "{what} k {k} state {i}: {d:e}");
            }
        }
        n += 1;
    }
    assert_eq!(n, 39);
    eprintln!("worst {worst:e} of peak");
}

#[test]
fn refusals_have_exact_messages() {
    let a = [[0.0; NSYS]; NSYS];
    let b: Vec<Vec<f64>> = (0..NSYS).map(|_| vec![1.0]).collect();
    let u = |n: usize| vec![vec![0.0]; n];
    type Refusal<'a> = (&'a [f64], Vec<Vec<f64>>, InputError, &'a str);
    let cases: [Refusal; 6] = [
        (
            &[],
            u(0),
            InputError::TooFew(0),
            "an input history needs at least 2 times, got 0",
        ),
        (
            &[0.0],
            u(1),
            InputError::TooFew(1),
            "an input history needs at least 2 times, got 1",
        ),
        (
            &[0.0, 0.1, 0.2],
            u(2),
            InputError::Lengths {
                times: 3,
                inputs: 2,
            },
            "3 times but 2 input samples",
        ),
        (
            &[0.0, 0.0, 0.0],
            u(3),
            InputError::NotIncreasing(0.0),
            "times must increase: the first step is 0",
        ),
        (
            &[1.0, 0.5],
            u(2),
            InputError::NotIncreasing(-0.5),
            "times must increase: the first step is -0.5",
        ),
        (
            &[0.0, 0.5, 1.0, 1.75],
            u(4),
            InputError::Uneven {
                index: 3,
                found: 1.75,
                expected: 1.5,
            },
            "time 4 is 1.75, expected 1.5: times must be evenly spaced",
        ),
    ];
    for (times, inputs, err, text) in cases {
        let got = input_response(&a, &b, times, &inputs).unwrap_err();
        assert_eq!(got, err);
        assert_eq!(got.to_string(), text);
    }
    // A NaN time is uneven; times spaced to round-off are accepted.
    let got = input_response(&a, &b, &[0.0, 0.1, f64::NAN], &u(3)).unwrap_err();
    assert!(
        matches!(got, InputError::Uneven { index: 2, .. }),
        "{got:?}"
    );
    let times: Vec<f64> = (0..50).map(|k| 0.1 * f64::from(k)).collect();
    assert!(input_response(&a, &b, &times, &u(50)).is_ok());
}
