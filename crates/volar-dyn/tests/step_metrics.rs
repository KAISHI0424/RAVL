//! T884: step-response metrics against the closed forms of a second-order
//! system (overshoot, peak time, final value) and of a first-order lag (no
//! overshoot, 5 % settling at ln(20) time constants), and on plane.

mod common;

use common::inputs_of;
use volar_dyn::response::step_metrics;
use volar_dyn::sysmat::{NSYS, sysmat};
use volar_testdata::sys_dump;

/// x'' + 2 zeta w x' + w^2 x = w^2 u in states 0 (x) and 1 (x'); the
/// other states decay on their own.
fn second_order(zeta: f64, w: f64) -> ([[f64; NSYS]; NSYS], Vec<Vec<f64>>) {
    let mut a = [[0.0; NSYS]; NSYS];
    a[0][1] = 1.0;
    a[1][0] = -w * w;
    a[1][1] = -2.0 * zeta * w;
    for (i, row) in a.iter_mut().enumerate().skip(2) {
        row[i] = -1.0;
    }
    let mut b = vec![vec![0.0]; NSYS];
    b[1] = vec![w * w];
    (a, b)
}

#[test]
fn second_order_closed_forms() {
    for (zeta, w) in [(0.1, 2.0), (0.3, 1.0), (0.5, 5.0), (0.7, 0.5)] {
        let (a, b) = second_order(zeta, w);
        let t_end = 40.0 / (zeta * w);
        let m = step_metrics(&a, &b, &[2.0], 0, t_end, 801);
        let wd = w * (1.0 - zeta * zeta).sqrt();
        let os = (-std::f64::consts::PI * zeta / (1.0 - zeta * zeta).sqrt()).exp();
        let tp = std::f64::consts::PI / wd;
        assert!(
            (m.final_value - 2.0).abs() <= 1e-9,
            "zeta {zeta}: final {}",
            m.final_value
        );
        assert!(
            (m.overshoot - os).abs() <= 1e-9,
            "zeta {zeta}: overshoot {} vs {os}",
            m.overshoot
        );
        assert!(
            (m.time_to_peak - tp).abs() <= 1e-9 * tp,
            "zeta {zeta}: peak time {} vs {tp}",
            m.time_to_peak
        );
        assert!(
            (m.peak - 2.0 * (1.0 + os)).abs() <= 1e-9,
            "zeta {zeta}: peak {}",
            m.peak
        );
        // Settling: just before it the response is outside the 5 % band,
        // just after it inside (and the band is never left again: the
        // envelope exp(-zeta w t) / sqrt(1 - zeta^2) is below 5 % from the
        // envelope's own settling time on).
        let ts = m.settling_time;
        let at = |t: f64| volar_dyn::response::step_response(&a, &b, &[2.0], &[t])[0][0];
        assert!(
            (at(ts - 1e-6) - 2.0).abs() > 0.1,
            "zeta {zeta}: inside before {ts}"
        );
        assert!(
            (at(ts + 1e-6) - 2.0).abs() <= 0.1,
            "zeta {zeta}: outside after {ts}"
        );
        let env_ts = (20.0 / (1.0 - zeta * zeta).sqrt()).ln() / (zeta * w);
        assert!(
            ts <= env_ts,
            "zeta {zeta}: settles at {ts}, after the envelope's {env_ts}"
        );
        if os > 0.05 {
            assert!(ts > tp, "zeta {zeta}: settles before its peak");
        }
    }
}

#[test]
fn first_order_lag() {
    let k = 0.8;
    let mut a = [[0.0; NSYS]; NSYS];
    for (i, row) in a.iter_mut().enumerate() {
        row[i] = -k;
    }
    let b: Vec<Vec<f64>> = (0..NSYS).map(|_| vec![k]).collect();
    let m = step_metrics(&a, &b, &[-3.0], 4, 60.0 / k, 601);
    assert!((m.final_value + 3.0).abs() <= 1e-12);
    // No overshoot beyond the round-off of the settled value.
    assert!(m.overshoot <= 1e-12, "{}", m.overshoot);
    // 5 % settling at ln(20) / k.
    let ts = 20f64.ln() / k;
    assert!(
        (m.settling_time - ts).abs() <= 1e-9 * ts,
        "{} vs {ts}",
        m.settling_time
    );
}

#[test]
fn plane_elevator_step() {
    let ss = sysmat(&inputs_of(&sys_dump("plane").unwrap()[0].state)).unwrap();
    let nc = ss.b[0].len();
    let mut u = vec![0.0; nc];
    u[nc.min(3) - 1] = 1.0;
    // Pitch rate (state 2): the short period settles in a few seconds.
    let m = step_metrics(&ss.a, &ss.b, &u, 2, 3.0, 301);
    assert!(m.time_to_peak > 0.0 && m.time_to_peak < 3.0);
    assert!(m.overshoot >= 0.0 && m.settling_time <= 3.0);
    assert!(m.peak.abs() >= m.final_value.abs());
}
