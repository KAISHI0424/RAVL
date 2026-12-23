//! T1236: `refine_crossing` on the b737 Cm_w sweep in steps of 0.1: the
//! refined real part at round-off level (below 1e-10) and the parameter
//! within 1e-8 of a 60-step bisection, in at most 12 solves with glibc (16 off it); a bracket where the mode does not cross is refused.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{Eigenvalue, Mode, crossings, eigenmodes, refine_crossing, track_modes};
use volar_dyn::sysmat::{SysInputs, ip, sysmat};
use volar_testdata::sys_dump;

fn modes_at(base: &SysInputs, scale: f64) -> Vec<Mode> {
    let mut inp = base.clone();
    inp.cmtot_u[2][1] *= scale;
    let a = sysmat(&inp).unwrap().a;
    eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap()
}

#[test]
fn refined_parameter_equals_bisection() {
    let base = inputs_of(&sys_dump("b737").unwrap()[0].state);
    let params: Vec<f64> = (0..21).map(|i| 0.1 * f64::from(i)).collect();
    let states: Vec<_> = params.iter().map(|&p| modes_at(&base, p)).collect();
    let order = track_modes(&states).unwrap();
    let found = crossings(&states, &order, &params);
    assert_eq!(found.len(), 2);
    for c in &found {
        let (lo, hi) = (params[c.state], params[c.state + 1]);
        let r = refine_crossing(|p| modes_at(&base, p), c, lo, hi, 1e-10).unwrap();
        // Near the crossing the real part is round-off noise (about
        // 1e-11), so the last steps follow libm: 10 solves with glibc,
        // 13 on macOS. Kaishi's rule (2026-12-13): 12 with glibc, 16 off it.
        let cap = if volar_testdata::GLIBC_MATH { 12 } else { 16 };
        assert!(r.solves <= cap, "{} solves", r.solves);
        // Bisection, 60 halvings of the same bracket.
        let re_at = |p: f64| {
            modes_at(&base, p)
                .iter()
                .map(|m| m.value)
                .min_by(|a, b| {
                    let d = |e: &Eigenvalue| e.re.hypot(e.im - c.frequency);
                    d(a).total_cmp(&d(b))
                })
                .unwrap()
                .re
        };
        let (mut a, mut b) = (lo, hi);
        let pos_lo = re_at(a) > 0.0;
        for _ in 0..60 {
            let m = 0.5 * (a + b);
            if (re_at(m) > 0.0) == pos_lo {
                a = m;
            } else {
                b = m;
            }
        }
        // Near the zero the real part jitters by round-off (here about
        // 1e-12, a slope of 0.1), so two exact methods can stop up to
        // about 1e-9 apart: the refined real part must be at round-off
        // level, and the two parameters within 1e-8.
        let residual = re_at(r.parameter).abs();
        assert!(
            residual < 1e-10,
            "real part {residual:e} at the refined parameter"
        );
        let allow = 1e-8;
        assert!((r.parameter - a).abs() < allow, "{} vs {a}", r.parameter);
        // The frequency is the pair member's own sign.
        assert_eq!(r.frequency.signum(), c.frequency.signum());
        assert!((r.frequency - c.frequency).abs() < 0.1 * c.frequency.abs());
        eprintln!(
            "{} solves, {:e} from bisection",
            r.solves,
            (r.parameter - a).abs()
        );
    }
}

#[test]
fn a_bracket_without_crossing_is_refused() {
    let base = inputs_of(&sys_dump("b737").unwrap()[0].state);
    let params: Vec<f64> = (0..21).map(|i| 0.1 * f64::from(i)).collect();
    let states: Vec<_> = params.iter().map(|&p| modes_at(&base, p)).collect();
    let order = track_modes(&states).unwrap();
    let c = crossings(&states, &order, &params)[0];
    let e = refine_crossing(|p| modes_at(&base, p), &c, 1.0, 2.0, 1e-9).unwrap_err();
    assert!(e.at_lo < 0.0 && e.at_hi < 0.0, "{e:?}");
    assert!(
        e.to_string()
            .starts_with("the mode does not cross: real part -"),
        "{e}"
    );
}
