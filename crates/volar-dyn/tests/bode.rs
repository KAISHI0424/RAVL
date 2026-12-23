//! T878: Bode tables: magnitudes from `frequency_response`, phases
//! unwrapped without jumps and equal to the wrapped phase modulo 360, a
//! first-order lag's -45 degrees and -3 dB at its corner, and every
//! state-control pair of the sample systems.

// Index loops kept: state and control index several tables at once.
#![allow(clippy::needless_range_loop)]

mod common;

use common::inputs_of;
use volar_dyn::response::{bode, frequency_response, log_frequencies};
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
