//! T1241: `mass_margin` equals the hand chain (sweep of the scaled mass
//! property, `track_modes`, `crossings`, `refine_crossing`) bit for bit on
//! plane's mass and Iyy over scales 0.25 to 4 (its phugoid turns unstable
//! near 1.6); b737 has no crossing there; a zero scale is refused with
//! its state.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{
    MarginError, MassParameter, Mode, SensitivitySweepError, crossings, eigenmodes, mass_margin,
    refine_crossing, track_modes,
};
use volar_dyn::sysmat::{Missing, SysInputs, ip, sysmat};
use volar_testdata::sys_dump;

fn scales() -> Vec<f64> {
    (0..32).map(|i| 0.25 * 1.0937f64.powi(i)).collect()
}

fn modes_at(base: &SysInputs, k: usize, s: f64) -> Vec<Mode> {
    let mut inp = base.clone();
    inp.parval[k] *= s;
    let a = sysmat(&inp).unwrap().a;
    eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap()
}

#[test]
fn plane_equals_the_hand_chain() {
    let inp = inputs_of(&sys_dump("plane").unwrap()[0].state);
    let sc = scales();
    assert!(sc[31] > 4.0);
    for p in [MassParameter::Mass, MassParameter::Iyy] {
        let k = p.index();
        let (m, stop) = mass_margin(&inp, p, &sc).unwrap();
        assert_eq!(stop, None);
        let m = m.unwrap();
        let states: Vec<_> = sc.iter().map(|&s| modes_at(&inp, k, s)).collect();
        let order = track_modes(&states).unwrap();
        let c = crossings(&states, &order, &sc)[0];
        let r = refine_crossing(
            |s| modes_at(&inp, k, s),
            &c,
            sc[c.state],
            sc[c.state + 1],
            1e-10,
        )
        .unwrap();
        assert_eq!(m.scale, r.parameter, "{p:?}");
        assert_eq!(m.frequency, r.frequency);
        assert_eq!(m.value, inp.parval[k] * r.parameter);
        assert!(m.destabilizing);
        assert!(m.scale > 1.5 && m.scale < 1.7, "{p:?} {}", m.scale);
    }
    // Roll and yaw inertia: no crossing.
    for p in [MassParameter::Ixx, MassParameter::Izz] {
        assert_eq!(mass_margin(&inp, p, &sc).unwrap(), (None, None));
    }
}

#[test]
fn b737_has_none_and_zero_is_refused() {
    let inp = inputs_of(&sys_dump("b737").unwrap()[0].state);
    for p in MassParameter::all() {
        assert_eq!(
            mass_margin(&inp, p, &scales()).unwrap(),
            (None, None),
            "{p:?}"
        );
    }
    let e = mass_margin(&inp, MassParameter::Izz, &[1.0, 0.5, 0.0]).unwrap_err();
    assert_eq!(
        e,
        MarginError::State(SensitivitySweepError::Refused {
            index: 2,
            missing: vec![Missing::Izz]
        })
    );
}
