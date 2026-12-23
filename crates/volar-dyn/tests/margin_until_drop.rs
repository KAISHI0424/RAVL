//! T1239: `stability_margin_until_drop` on b737's Cn_v over scales -1 to 3
//! (a mode drops under the size filter at 2.4) equals `stability_margin`
//! over the range cut before that state and reports its scale; a range
//! without drops gives `stability_margin`'s answer bit for bit.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{Derivative, MarginError, stability_margin, stability_margin_until_drop};
use volar_testdata::sys_dump;

fn named(n: &str) -> Derivative {
    *Derivative::all().iter().find(|d| d.name() == n).unwrap()
}

#[test]
fn cut_at_the_dropped_mode() {
    let inp = inputs_of(&sys_dump("b737").unwrap()[0].state);
    let scales: Vec<f64> = (0..41).map(|i| -1.0 + 0.1 * f64::from(i)).collect();
    let d = named("Cn_v");
    let MarginError::Tracking(e) = stability_margin(&inp, d, &scales).unwrap_err() else {
        panic!("expected a tracking error");
    };
    assert_eq!(e.index, 34);
    let (m, stop) = stability_margin_until_drop(&inp, d, &scales).unwrap();
    assert_eq!(stop, Some(scales[34]));
    assert_eq!(m, stability_margin(&inp, d, &scales[..34]).unwrap());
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
