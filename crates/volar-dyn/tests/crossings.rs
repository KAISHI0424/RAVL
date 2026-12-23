//! T1235: `crossings` on a b737 sweep of Cm_w scaled from 0 to 2 (built
//! from the reference inputs, steps of 0.02): one complex pair turns stable once, both of
//! its tracks report it, and the interpolated parameter is within 1e-3 of
//! a bisection with 40 SYSMAT solves; the stable part of the sweep has no
//! crossings; hand-made modes check the interpolation and the direction.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{Complex, Crossing, Eigenvalue, Mode, crossings, eigenmodes, track_modes};
use volar_dyn::sysmat::{SysInputs, ip, sysmat};
use volar_testdata::sys_dump;

fn modes_at(base: &SysInputs, scale: f64) -> Vec<Mode> {
    let mut inp = base.clone();
    inp.cmtot_u[2][1] *= scale;
    let a = sysmat(&inp).unwrap().a;
    eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap()
}

#[test]
fn b737_pair_turns_stable_once() {
    let base = inputs_of(&sys_dump("b737").unwrap()[0].state);
    // Steps of 0.02: the linear interpolation's error is about 0.3 of the
    // step squared here.
    let params: Vec<f64> = (0..101).map(|i| 0.02 * f64::from(i)).collect();
    let states: Vec<_> = params.iter().map(|&p| modes_at(&base, p)).collect();
    let order = track_modes(&states).unwrap();
    let found = crossings(&states, &order, &params);
    assert_eq!(found.len(), 2, "{found:?}");
    let (c, d) = (found[0], found[1]);
    assert_eq!(c.state, d.state);
    assert_eq!(c.parameter, d.parameter);
    assert_eq!(c.frequency, -d.frequency);
    assert!(c.frequency.abs() > 0.0);
    assert!(!c.destabilizing && !d.destabilizing);
    // Bisection on the real part of the eigenvalue nearest the crossing.
    let re_at = |p: f64| {
        modes_at(&base, p)
            .iter()
            .map(|m| m.value)
            .min_by(|a, b| {
                let dist = |e: &Eigenvalue| e.re.hypot(e.im - c.frequency);
                dist(a).total_cmp(&dist(b))
            })
            .unwrap()
            .re
    };
    let (mut lo, mut hi) = (params[c.state], params[c.state + 1]);
    assert!(re_at(lo) > 0.0 && re_at(hi) < 0.0);
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if re_at(mid) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    assert!((c.parameter - lo).abs() < 1e-3, "{} vs {lo}", c.parameter);
    // After the crossing nothing crosses.
    let k = c.state + 1;
    assert!(crossings(&states[k..], &order[k..], &params[k..]).is_empty());
}

fn mode(re: f64, im: f64) -> Mode {
    let mut vector = [Complex { re: 0.0, im: 0.0 }; 12];
    vector[0].re = 1.0;
    Mode {
        value: Eigenvalue { re, im },
        vector,
    }
}

#[test]
fn interpolation_and_direction() {
    let states = vec![
        vec![mode(-1.0, 2.0)],
        vec![mode(3.0, 6.0)],
        vec![mode(0.0, 1.0)],
        vec![mode(-2.0, 1.0)],
    ];
    let order = vec![vec![0]; 4];
    let found = crossings(&states, &order, &[10.0, 20.0, 30.0, 40.0]);
    assert_eq!(
        found,
        vec![
            Crossing {
                track: 0,
                state: 0,
                parameter: 12.5,
                frequency: 3.0,
                destabilizing: true
            },
            Crossing {
                track: 0,
                state: 2,
                parameter: 30.0,
                frequency: 1.0,
                destabilizing: false
            },
        ]
    );
    assert!(crossings(&[], &[], &[]).is_empty());
}
