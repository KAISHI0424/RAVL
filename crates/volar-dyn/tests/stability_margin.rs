//! T1237: `stability_margin` equals the hand chain (sweep, `track_modes`,
//! `crossings`, `refine_crossing`) bit for bit on b737's Cm_w over 0..2;
//! a range without a crossing gives none; refusals name the state.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{
    Derivative, MarginError, SensitivitySweepError, crossings, eigenmodes, refine_crossing,
    stability_margin, stability_margin_until_drop, track_modes,
};
use volar_dyn::sysmat::{Missing, SysInputs, ip, sysmat};
use volar_testdata::sys_dump;

fn cm_w() -> Derivative {
    *Derivative::all()
        .iter()
        .find(|d| d.name() == "Cm_w")
        .unwrap()
}

fn modes_at(base: &SysInputs, s: f64) -> Vec<volar_dyn::eigen::Mode> {
    let mut inp = base.clone();
    inp.cmtot_u[2][1] *= s;
    let a = sysmat(&inp).unwrap().a;
    eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap()
}

#[test]
fn margin_equals_the_hand_chain() {
    let base = inputs_of(&sys_dump("b737").unwrap()[0].state);
    let scales: Vec<f64> = (0..21).map(|i| 0.1 * f64::from(i)).collect();
    let m = stability_margin(&base, cm_w(), &scales).unwrap().unwrap();
    let states: Vec<_> = scales.iter().map(|&s| modes_at(&base, s)).collect();
    let order = track_modes(&states).unwrap();
    let c = crossings(&states, &order, &scales)[0];
    let r = refine_crossing(
        |s| modes_at(&base, s),
        &c,
        scales[c.state],
        scales[c.state + 1],
        1e-10,
    )
    .unwrap();
    assert_eq!(m.scale, r.parameter);
    assert_eq!(m.frequency, r.frequency);
    assert_eq!(m.value, base.cmtot_u[2][1] * r.parameter);
    assert_eq!(m.destabilizing, c.destabilizing);
    assert!(!m.destabilizing);
    assert!(m.scale > 0.1 && m.scale < 0.2, "{}", m.scale);
}

#[test]
fn no_crossing_gives_none() {
    let base = inputs_of(&sys_dump("b737").unwrap()[0].state);
    let scales: Vec<f64> = (0..11).map(|i| 1.0 + 0.1 * f64::from(i)).collect();
    assert_eq!(stability_margin(&base, cm_w(), &scales).unwrap(), None);
    assert_eq!(stability_margin(&base, cm_w(), &[]).unwrap(), None);
    // plane: Cl_p from its value to twice it moves nothing across.
    let plane = inputs_of(&sys_dump("plane").unwrap()[0].state);
    let cl_p = *Derivative::all()
        .iter()
        .find(|d| d.name() == "Cl_p")
        .unwrap();
    assert_eq!(
        stability_margin(&plane, cl_p, &[1.0, 1.5, 2.0]).unwrap(),
        None
    );
}

#[test]
fn refusals_name_the_state() {
    let mut base = inputs_of(&sys_dump("b737").unwrap()[0].state);
    base.parval[ip::MASS] = 0.0;
    let e = stability_margin(&base, cm_w(), &[1.0, 2.0]).unwrap_err();
    assert_eq!(
        e,
        MarginError::State(SensitivitySweepError::Refused {
            index: 0,
            missing: vec![Missing::Mass]
        })
    );
    assert_eq!(e.to_string(), "state 1: SYSMAT refused it ([Mass])");
}

/// T2816: a pair that splits into two real roots inside the crossing's
/// bracket (found in b737, bd and supra by sweeping every derivative down
/// to minus its value, and up): the margin is where the number of unstable
/// modes changes, not a panic. Every other margin is the hand chain's.
#[test]
fn a_pair_that_splits_inside_the_bracket() {
    let unstable = |base: &SysInputs, d: Derivative, s: f64| {
        let mut p = base.clone();
        let t = if d.moment {
            &mut p.cmtot_u
        } else {
            &mut p.cftot_u
        };
        t[d.component][d.axis] *= s;
        let a = sysmat(&p).unwrap().a;
        let modes = eigenmodes(&a, p.parval[ip::VEE], p.bref, p.unitl).unwrap();
        (modes.iter().filter(|m| m.value.re > 0.0).count(), modes)
    };
    let mut split = Vec::new();
    let mut chained = 0;
    for name in ["plane", "b737", "bd", "supra"] {
        let base = inputs_of(&sys_dump(name).unwrap()[0].state);
        for d in Derivative::all() {
            for (step, count) in [(-0.1, 21), (-0.3, 7), (0.5, 11)] {
                let scales: Vec<f64> = (0..count).map(|k| 1.0 + step * f64::from(k)).collect();
                let (m, stop) = stability_margin_until_drop(&base, d, &scales).unwrap();
                let n = stop.map_or(scales.len(), |s| {
                    scales.iter().position(|x| *x == s).unwrap()
                });
                let states: Vec<_> = scales[..n]
                    .iter()
                    .map(|&s| unstable(&base, d, s).1)
                    .collect();
                let order = track_modes(&states).unwrap();
                let Some(c) = crossings(&states, &order, &scales[..n]).first().copied() else {
                    assert_eq!(m, None);
                    continue;
                };
                let (lo, hi) = (scales[c.state], scales[c.state + 1]);
                match refine_crossing(|s| unstable(&base, d, s).1, &c, lo, hi, 1e-10) {
                    Ok(r) => {
                        let m = m.unwrap();
                        assert_eq!((m.scale, m.frequency), (r.parameter, r.frequency));
                        chained += 1;
                    }
                    Err(_) => split.push((name, d, step, m)),
                }
            }
        }
    }
    assert!(chained > 50, "{chained}");
    // Steps of 0.1 and 0.3 find the same place.
    let scale = |step: f64| {
        let row = split
            .iter()
            .find(|r| r.0 == "supra" && r.1.name() == "Cm_w" && r.2 == step);
        row.and_then(|r| r.3).unwrap().scale
    };
    assert!((scale(-0.1) - scale(-0.3)).abs() < 1e-8);
    for (name, d, step, m) in split {
        let base = inputs_of(&sys_dump(name).unwrap()[0].state);
        let m = m.unwrap();
        let before = unstable(&base, d, m.scale - 1e-5 * step.signum()).0;
        let after = unstable(&base, d, m.scale + 1e-5 * step.signum()).0;
        assert_eq!(after > before, m.destabilizing);
        assert_ne!(after, before, "{name} {}", d.name());
    }
}
