//! T1237: `stability_margin` equals the hand chain (sweep, `track_modes`,
//! `crossings`, `refine_crossing`) bit for bit on b737's Cm_w over 0..2;
//! a range without a crossing gives none; refusals name the state.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{
    Derivative, MarginError, SensitivitySweepError, crossings, eigenmodes, refine_crossing,
    stability_margin, track_modes,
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
