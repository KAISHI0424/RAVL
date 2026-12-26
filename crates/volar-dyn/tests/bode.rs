//! T878: Bode tables: magnitudes from `frequency_response`, phases
//! unwrapped without jumps and equal to the wrapped phase modulo 360, a
//! first-order lag's -45 degrees and -3 dB at its corner, and every
//! state-control pair of the sample systems.

// Index loops kept: state and control index several tables at once.
#![allow(clippy::needless_range_loop)]

mod common;

use common::inputs_of;
use volar_dyn::response::{bode, bode_summary, frequency_response, gust_inputs, log_frequencies};
use volar_dyn::sysmat::{NSYS, sysmat};
use volar_testdata::{SYS_CASES, sys_dump};

#[test]
fn first_order_lag_corner() {
    let k = 2.5;
    let mut a = [[0.0; NSYS]; NSYS];
    for (i, row) in a.iter_mut().enumerate() {
        row[i] = -k;
    }
    let b: Vec<Vec<f64>> = (0..NSYS).map(|_| vec![k]).collect();
    let p = bode(&a, &b, 0, 0, &[k / 100.0, k, 100.0 * k]);
    assert!((p[1].phase_deg + 45.0).abs() <= 1e-12, "{}", p[1].phase_deg);
    assert!(
        (p[1].magnitude_db + 10.0 * 2f64.log10()).abs() <= 1e-12,
        "{}",
        p[1].magnitude_db
    );
    assert!(p[0].magnitude_db.abs() < 1e-3 && p[0].phase_deg > -1.0);
    assert!((p[2].magnitude_db + 40.0).abs() < 1e-3 && p[2].phase_deg < -89.0);
}

#[test]
fn log_spacing() {
    let w = log_frequencies(0.01, 100.0, 9);
    assert_eq!(w.len(), 9);
    assert_eq!((w[0], w[8]), (0.01, 100.0));
    for (k, v) in w.iter().enumerate() {
        let want = 10f64.powf(-2.0 + 0.5 * k as f64);
        assert!((v - want).abs() <= 1e-14 * want, "{k}: {v}");
    }
    assert_eq!(log_frequencies(3.0, 5.0, 1), vec![3.0]);
    assert!(log_frequencies(3.0, 5.0, 0).is_empty());
}

#[test]
fn every_sample_pair_is_unwrapped() {
    let freqs = log_frequencies(1e-3, 1e3, 25);
    let mut pairs = 0;
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let ss = sysmat(&inputs_of(&s.state)).unwrap();
            let nc = ss.b[0].len();
            let responses: Vec<_> = freqs
                .iter()
                .map(|&w| frequency_response(&ss.a, &ss.b, w))
                .collect();
            for state in 0..8 {
                for control in 0..nc {
                    let p = bode(&ss.a, &ss.b, state, control, &freqs);
                    let g0 = responses[0][state][control];
                    if g0.re == 0.0 && g0.im == 0.0 {
                        continue; // no path from this control to this state
                    }
                    for (k, q) in p.iter().enumerate() {
                        let g = responses[k][state][control];
                        let db = 20.0 * g.re.hypot(g.im).log10();
                        assert!((q.magnitude_db - db).abs() <= 1e-12 * db.abs().max(1.0));
                        let wrapped = g.im.atan2(g.re).to_degrees();
                        let turns = (q.phase_deg - wrapped) / 360.0;
                        assert!(
                            (turns - turns.round()).abs() <= 1e-12,
                            "{name}: {} vs {wrapped}",
                            q.phase_deg
                        );
                        if k > 0 {
                            assert!(
                                (q.phase_deg - p[k - 1].phase_deg).abs() <= 180.0,
                                "{name}: jump at {}",
                                q.w
                            );
                        }
                    }
                    assert!(p[0].phase_deg > -180.0 && p[0].phase_deg <= 180.0);
                    pairs += 1;
                }
            }
        }
    }
    // The eight dynamic states of every control of the 39 systems.
    assert_eq!(pairs, 912);
}

/// T3075: a lag's bandwidth is its corner, its largest gain the slowest
/// frequency's; a gain that has not fallen by 3 dB has no bandwidth, a state
/// that does not move no peak either.
#[test]
fn a_lags_summary() {
    let mut a = [[0.0; NSYS]; NSYS];
    let corner = |i: usize| [2.5, 0.03, 40.0, 1.0][i % 4] * (1.0 + i as f64 / 7.0);
    for (i, row) in a.iter_mut().enumerate() {
        row[i] = -corner(i);
    }
    let b: Vec<Vec<f64>> = (0..NSYS)
        .map(|i| vec![9.0, if i == 5 { 0.0 } else { 3.0 * corner(i) }])
        .collect();
    // From 1e-7 rad/s the slowest gain is the steady one to 1e-11.
    for freqs in [
        log_frequencies(1e-7, 1e4, 30),
        vec![1e4, 1e-7],
        vec![1e-7, 1.0, 1e4, 1.0, 1e-7],
    ] {
        for (i, s) in bode_summary(&a, &b, 1, &freqs).iter().enumerate() {
            if i == 5 {
                assert_eq!((s.slowest_gain, s.peak_gain), (0.0, 0.0));
                assert_eq!((s.peak_frequency, s.bandwidth), (None, None));
                continue;
            }
            assert!((s.slowest_gain - 3.0).abs() <= 1e-10, "{i}: {s:?}");
            assert_eq!(s.peak_gain, s.slowest_gain);
            assert_eq!(s.peak_frequency, Some(1e-7));
            let w = s.bandwidth.unwrap();
            assert!((w / corner(i) - 1.0).abs() <= 1e-9, "{i}: {w}");
            let deg = s.to_degrees();
            assert_eq!(deg.slowest_gain, s.slowest_gain.to_degrees());
            assert_eq!(deg.peak_gain, s.peak_gain.to_degrees());
            assert_eq!(
                (deg.peak_frequency, deg.bandwidth),
                (s.peak_frequency, s.bandwidth)
            );
        }
    }
    // Up to just below and just above the corner.
    for (to, falls) in [(0.999, false), (1.001, true)] {
        let s = bode_summary(&a, &b, 1, &[1e-7, to * corner(0)]);
        assert_eq!(s[0].bandwidth.is_some(), falls);
    }
    let one = bode_summary(&a, &b, 1, &[corner(0)])[0];
    assert_eq!((one.peak_frequency, one.bandwidth), (Some(corner(0)), None));
}

/// T3075: a pair of damping ratio `zeta` has its largest gain
/// `1 / (2 zeta sqrt(1 - zeta^2))` at `wn sqrt(1 - 2 zeta^2)` and falls 3 dB
/// at the known corner, from two frequencies alone, however narrow the peak.
#[test]
fn a_pairs_summary() {
    for zeta in [1e-4f64, 0.004, 0.05, 0.3, 0.6] {
        for wn in [0.02f64, 3.0, 70.0] {
            let mut a = [[0.0; NSYS]; NSYS];
            for (i, row) in a.iter_mut().enumerate() {
                row[i] = -1.0;
            }
            // x' = v; v' = wn^2 (u - x) - 2 zeta wn v.
            a[0] = [0.0; NSYS];
            a[0][1] = 1.0;
            a[1] = [0.0; NSYS];
            (a[1][0], a[1][1]) = (-wn * wn, -2.0 * zeta * wn);
            let mut b = vec![vec![0.0]; NSYS];
            b[1][0] = wn * wn;
            let s = bode_summary(&a, &b, 0, &[1e-6 * wn, 1e3 * wn])[0];
            let want = 1.0 / (2.0 * zeta * (1.0 - zeta * zeta).sqrt());
            assert!(
                (s.peak_gain / want - 1.0).abs() <= 1e-10,
                "{zeta} {wn}: {s:?}"
            );
            let at = wn * (1.0 - 2.0 * zeta * zeta).sqrt();
            let peak = s.peak_frequency.unwrap();
            assert!((peak / at - 1.0).abs() <= 1e-10, "{zeta} {wn}: {peak} {at}");
            let c = 1.0 - 2.0 * zeta * zeta;
            let corner = wn * (c + (c * c + 1.0).sqrt()).sqrt();
            let w = s.bandwidth.unwrap();
            assert!(
                (w / corner - 1.0).abs() <= 1e-10,
                "{zeta} {wn}: {w} {corner}"
            );
        }
    }
}

/// T3075: on every sample system and control, no gain of a list of 2,000
/// frequencies is above the peak, the peak is above the list's largest by
/// less than 1 % of it (a lightly damped mode's between two of the list), the gain at the peak's
/// frequency is the peak, the gain at the bandwidth is 3 dB down and every
/// frequency of the list before it is above that.
#[test]
fn every_sample_pairs_summary() {
    let freqs = log_frequencies(1e-2, 1e2, 2000);
    let few = log_frequencies(1e-2, 1e2, 41);
    let (mut inside, mut falls, mut still) = (0, 0, 0);
    for name in SYS_CASES {
        let s = &sys_dump(name).unwrap()[0];
        let ss = sysmat(&inputs_of(&s.state)).unwrap();
        for control in 0..ss.b[0].len() {
            let got = bode_summary(&ss.a, &ss.b, control, &few);
            // The longitudinal states and the lateral ones, of which a
            // symmetric airplane's control moves one kind alone (T3080).
            let kind = |of: [usize; 4]| of.map(|s| got[s].peak_frequency.is_some());
            for of in [kind([0, 1, 2, 3]), kind([4, 5, 6, 7])] {
                assert!(
                    of == [true; 4] || of == [false; 4],
                    "{name} {control}: {of:?}"
                );
            }
            for state in 0..8 {
                let (sum, table) = (got[state], bode(&ss.a, &ss.b, state, control, &freqs));
                let what = format!("{name} {state} {control}: {sum:?}");
                assert_eq!(sum.slowest_gain, table[0].gain, "{what}");
                let most = table.iter().map(|p| p.gain).fold(0.0, f64::max);
                if most == 0.0 {
                    assert_eq!((sum.peak_gain, sum.peak_frequency), (0.0, None), "{what}");
                    continue;
                }
                if sum.peak_frequency.is_none() {
                    // Only rounding moves it.
                    let gusts = gust_inputs(&ss.a);
                    let gust = |c| bode_summary(&ss.a, &gusts, c, &few)[state].peak_gain;
                    let largest = gust(0).max(gust(1)).max(gust(2));
                    assert!(sum.peak_gain <= 1e-8 * largest, "{what} {largest}");
                    assert_eq!(sum.bandwidth, None, "{what}");
                    still += 1;
                    continue;
                }
                assert!(sum.peak_gain >= most * (1.0 - 1e-12), "{what} {most}");
                assert!(sum.peak_gain <= most * (1.0 + 1e-2), "{what} {most}");
                let w = sum.peak_frequency.unwrap();
                let at = |w: f64| bode(&ss.a, &ss.b, state, control, &[w])[0].gain;
                assert!((at(w) / sum.peak_gain - 1.0).abs() <= 1e-12, "{what}");
                if w > 1e-2 && w < 1e2 {
                    inside += 1;
                    assert!(at(w * 0.9999) < sum.peak_gain, "{what}");
                    assert!(at(w * 1.0001) < sum.peak_gain, "{what}");
                }
                let down = sum.slowest_gain * std::f64::consts::FRAC_1_SQRT_2;
                let first = table.iter().find(|p| p.gain <= down);
                assert_eq!(first.is_some(), sum.bandwidth.is_some(), "{what}");
                if let Some(w) = sum.bandwidth {
                    falls += 1;
                    assert!((at(w) / down - 1.0).abs() <= 1e-9, "{what}");
                    let first = first.unwrap().w;
                    assert!(w <= first && w > first / 1.0047, "{what} {first}");
                }
            }
        }
    }
    assert!(inside >= 75 && falls >= 100, "{inside} {falls}");
    assert!(still >= 80, "{still}");
}
