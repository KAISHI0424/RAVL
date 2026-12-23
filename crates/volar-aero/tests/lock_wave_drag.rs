//! T1353 (plan C4, part of T1046): Lock's fourth-power wave drag
//! (`volar_aero::compress::lock_wave_drag`, `strip_wave_drags`).
//!
//! - Exactly 0 at and below the critical Mach number (also for a critical
//!   Mach above 1 and for Mach 0).
//! - At `M_cr + 0.05` it is `20 (0.05)^4` = 1.25e-4 to 1e-12 relative,
//!   and `20 d^4` bit for bit with `d = M - M_cr` as computed.
//! - Its slope at Korn's drag-divergence Mach number is Lock's 0.1 (to
//!   1e-6 by central differences), and it rises monotonically past M_cr.
//! - `strip_wave_drags` on b737 at Mach 0.78 with each strip's cl and a
//!   12 % section is the formula on each strip's `strip_critical_machs`
//!   bit for bit, zero on the strips below their critical Mach and
//!   positive above it.

mod common;

use volar_aero::compress::{
    KAPPA_CONVENTIONAL, KAPPA_SUPERCRITICAL, LOCK_FACTOR, drag_divergence_mach, drag_rise_offset,
    lock_wave_drag, strip_critical_machs, strip_wave_drags,
};

#[test]
fn zero_at_and_below_the_critical_mach() {
    for &mcr in &[0.0, 0.3, 0.65, 0.72, 0.9, 1.2] {
        for &m in &[0.0, mcr * 0.5, mcr - 1e-12, mcr] {
            assert_eq!(
                lock_wave_drag(m, mcr).to_bits(),
                0.0f64.to_bits(),
                "{m} {mcr}"
            );
        }
        let just = f64::from_bits(mcr.to_bits() + 1);
        assert!(lock_wave_drag(just, mcr) > 0.0 || mcr == 0.0);
    }
}

#[test]
fn the_law_at_mcr_plus_five_hundredths() {
    for &mcr in &[0.55, 0.6723, 0.7] {
        let m = mcr + 0.05;
        let d = m - mcr;
        let got = lock_wave_drag(m, mcr);
        assert_eq!(got.to_bits(), (LOCK_FACTOR * d.powi(4)).to_bits());
        let want = 20.0 * 0.05f64.powi(4);
        assert!((got - want).abs() <= 1e-12 * want, "{got} {want}");
        assert!((want - 1.25e-4).abs() < 1e-18);
    }
}

#[test]
fn slope_is_lock_s_tenth_at_drag_divergence() {
    for &(cl, t, k) in &[
        (0.5, 0.12, KAPPA_SUPERCRITICAL),
        (0.3, 0.10, KAPPA_CONVENTIONAL),
    ] {
        let mdd = drag_divergence_mach(cl, t, 0.0, k);
        let mcr = mdd - drag_rise_offset();
        let h = 1e-6;
        let slope = (lock_wave_drag(mdd + h, mcr) - lock_wave_drag(mdd - h, mcr)) / (2.0 * h);
        assert!((slope - 0.1).abs() < 1e-6, "{slope}");
        let mut last = 0.0;
        for i in 1..50 {
            let w = lock_wave_drag(mcr + 0.004 * f64::from(i), mcr);
            assert!(w > last);
            last = w;
        }
    }
}

#[test]
fn strips_of_b737() {
    let (_, mesh) = common::load_case("b737");
    let n = mesh.strips.len();
    // A spanwise cl spread from 0.2 to 0.8 and a 12 % section.
    let cl: Vec<f64> = (0..n)
        .map(|j| 0.2 + 0.6 * (j as f64) / (n as f64))
        .collect();
    let t = vec![0.12; n];
    let mach = 0.78;
    let got = strip_wave_drags(&mesh, &cl, &t, KAPPA_SUPERCRITICAL, mach);
    let mcr = strip_critical_machs(&mesh, &cl, &t, KAPPA_SUPERCRITICAL);
    assert_eq!(got.len(), n);
    let (mut zero, mut positive) = (0, 0);
    for j in 0..n {
        assert_eq!(got[j].to_bits(), lock_wave_drag(mach, mcr[j]).to_bits());
        if mach > mcr[j] {
            assert!(got[j] > 0.0);
            positive += 1;
        } else {
            assert_eq!(got[j].to_bits(), 0.0f64.to_bits());
            zero += 1;
        }
    }
    assert!(zero > 0 && positive > 0, "{zero} {positive}");
}
