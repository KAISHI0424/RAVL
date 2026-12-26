//! T1239: `stability_margin_until_drop` on b737's Cn_v over scales -1 to 2.4
//! (a mode drops under the size filter at the last) equals
//! `stability_margin` over the range cut before that state and reports its
//! scale; a range without drops gives `stability_margin`'s answer bit for
//! bit.
//!
//! T3152: where the mode is back further on (b737's spiral, on to scale 3),
//! the search goes on past the gap: a crossing before it stays bit for bit,
//! one in it is found, one behind it too. A mode exactly at zero ends the
//! search as before.

mod common;

use common::inputs_of;
use volar_dyn::SysInputs;
use volar_dyn::eigen::{
    Derivative, MarginError, eigenmodes, stability_margin, stability_margin_until_drop,
};
use volar_dyn::eispack::rg_eigenvalues;
use volar_dyn::sysmat::{ip, sysmat};
use volar_testdata::sys_dump;

fn named(n: &str) -> Derivative {
    *Derivative::all().iter().find(|d| d.name() == n).unwrap()
}

#[test]
fn cut_at_the_dropped_mode() {
    let inp = inputs_of(&sys_dump("b737").unwrap()[0].state);
    let scales: Vec<f64> = (0..41).map(|i| -1.0 + 0.1 * f64::from(i)).collect();
    let d = named("Cn_v");
    let whole = &scales;
    let scales = &scales[..35];
    let MarginError::Tracking(e) = stability_margin(&inp, d, scales).unwrap_err() else {
        panic!("expected a tracking error");
    };
    assert_eq!(e.index, 34);
    let (m, stop) = stability_margin_until_drop(&inp, d, scales).unwrap();
    assert_eq!(stop, Some(scales[34]));
    assert_eq!(m, stability_margin(&inp, d, &scales[..34]).unwrap());
    // The mode is back at 2.5, and nothing is lost of what was found.
    assert!(m.is_some());
    assert_eq!(
        stability_margin_until_drop(&inp, d, whole).unwrap(),
        (m, None)
    );
    assert_eq!(stability_margin(&inp, d, whole).unwrap(), m);
}

/// The number of unstable modes of `inp` with `d` times `s`, by AVL's own
/// reduction and without its tolerance.
fn unstable(inp: &SysInputs, d: Derivative, s: f64) -> usize {
    let mut p = inp.clone();
    let t = if d.moment {
        &mut p.cmtot_u
    } else {
        &mut p.cftot_u
    };
    t[d.component][d.axis] *= s;
    let a = sysmat(&p).unwrap().a;
    let rows: Vec<Vec<f64>> = a.iter().map(|r| r.to_vec()).collect();
    let values = rg_eigenvalues(&rows).unwrap();
    assert_eq!(values.iter().filter(|v| **v != (0.0, 0.0)).count(), 8);
    values.iter().filter(|v| v.0 > 0.0).count()
}

/// plane's spiral is under the tolerance at one of the samples on each of
/// these ways through zero: the margin is where it changes sign.
#[test]
fn a_crossing_in_the_gap() {
    let inp = inputs_of(&sys_dump("plane").unwrap()[0].state);
    let scales: Vec<f64> = (0..41).map(|i| 1.0 + 0.05 * f64::from(i)).collect();
    for (n, near) in [("Cl_v", 1.4005), ("Cn_r", 1.4005)] {
        let d = named(n);
        let modes = |s: f64| {
            let mut p = inp.clone();
            p.cmtot_u[d.component][d.axis] *= s;
            let a = sysmat(&p).unwrap().a;
            eigenmodes(&a, p.parval[ip::VEE], p.bref, p.unitl).unwrap()
        };
        assert!(d.moment);
        let dropped: Vec<usize> = (0..41).filter(|&i| modes(scales[i]).len() == 7).collect();
        assert_eq!(dropped, [8], "{n}: at 1.4 alone");
        let (m, stop) = stability_margin_until_drop(&inp, d, &scales).unwrap();
        assert_eq!(stop, None);
        assert_eq!(stability_margin(&inp, d, &scales).unwrap(), m);
        let m = m.unwrap();
        assert!((m.scale - near).abs() < 1e-3, "{n}: {}", m.scale);
        assert_eq!((m.frequency, m.destabilizing), (0.0, false));
        assert_eq!(unstable(&inp, d, m.scale - 1e-9), 1, "{n}");
        assert_eq!(unstable(&inp, d, m.scale + 1e-9), 0, "{n}");
        // From behind the gap, the same place the other way.
        let back: Vec<f64> = scales.iter().rev().copied().collect();
        let b = stability_margin(&inp, d, &back).unwrap().unwrap();
        assert!((b.scale - m.scale).abs() < 3e-10 && b.destabilizing);
        // Up to the gap alone there is nothing to find.
        assert_eq!(
            stability_margin_until_drop(&inp, d, &scales[..9]).unwrap(),
            (None, Some(scales[8]))
        );
    }
}

/// Without any other lateral derivative the roll mode is `Cl_p`'s alone and
/// exactly zero with it: nothing leads across.
#[test]
fn a_mode_exactly_at_zero_stops_the_search() {
    let mut inp = inputs_of(&sys_dump("plane").unwrap()[0].state);
    for d in Derivative::all() {
        let n = d.name();
        let lateral = ["CY", "Cl", "Cn"].iter().any(|c| n.starts_with(c))
            && ["_v", "_p", "_r"].iter().any(|c| n.ends_with(c));
        if lateral && n != "Cl_p" {
            let t = if d.moment {
                &mut inp.cmtot_u
            } else {
                &mut inp.cftot_u
            };
            t[d.component][d.axis] = 0.0;
        }
    }
    let scales: Vec<f64> = (0..41).map(|i| f64::from(20 - i) / 20.0).collect();
    assert_eq!(scales[20], 0.0);
    let d = named("Cl_p");
    assert_eq!(
        stability_margin_until_drop(&inp, d, &scales).unwrap(),
        (None, Some(0.0))
    );
    let e = stability_margin(&inp, d, &scales).unwrap_err();
    assert!(
        matches!(&e, MarginError::Tracking(e) if e.index == 20),
        "{e}"
    );
}

#[test]
fn no_drop_no_change() {
    let inp = inputs_of(&sys_dump("b737").unwrap()[0].state);
    let scales: Vec<f64> = (0..21).map(|i| 0.1 * f64::from(i)).collect();
    for n in ["Cm_w", "Cl_p", "CZ_u", "CX_u"] {
        let d = named(n);
        let (m, stop) = stability_margin_until_drop(&inp, d, &scales).unwrap();
        assert_eq!(stop, None, "{n}");
        assert_eq!(m, stability_margin(&inp, d, &scales).unwrap(), "{n}");
    }
    assert!(
        stability_margin(&inp, named("Cm_w"), &scales)
            .unwrap()
            .is_some()
    );
    assert_eq!(
        stability_margin_until_drop(&inp, named("Cm_w"), &[]).unwrap(),
        (None, None)
    );
}
