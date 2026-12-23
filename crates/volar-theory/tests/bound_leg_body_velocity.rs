//! T2013: what AVL's near-field option `LNFLD_WV` (off by default,
//! `avl.f`; toggled in the `O` menu, `aoper.f`) would add on bd and supra
//! at α = 5°: the Kutta-Joukowski force of the body velocity at the
//! wings' bound legs (WV − VV, T2008's split), with the circulation the
//! bodies already set through the normalwash.
//!
//! A naive "dynamic pressure" estimate says a local speed-up `u` raises
//! a section's lift by `2u` (once through the circulation, once through
//! the force). The test compares the u-driven lift change with that
//! estimate: the circulation part is the change of `2 Σ Γ l_y / Sref`
//! (the free-stream lift, equal to the Trefftz CL; T496) when only the
//! body's x velocity is kept at the control points, and the force part
//! is `2 Σ Γ u l_y cos α / Sref` from the bound-leg u.
//!
//! Findings:
//! - Turning `LNFLD_WV` on would add CL +9.1e-4 on bd (0.10%) and
//!   +4.1e-5 on supra, and CD +1.5e-4 (bd) and +3.0e-4 (supra): the
//!   body's flow at the bound legs tilts the wing force.
//! - The naive `2u` estimate fails: the body's u changes sign along the
//!   root chord (fast beside the widest part, slow near the narrowing
//!   tail), so its effect through the circulation is small and of the
//!   other sign (−8.7e-5 and −9.1e-5, under 7% of the bodies' whole
//!   effect on the wing lift), and the sum is 0.45 (bd) and −0.17
//!   (supra) times the estimate. A body acts on a wing mainly through
//!   the upwash and downwash it induces (T2012), not through a change of
//!   dynamic pressure.

use volar_theory::body_field::bound_leg_split;

fn check(case: &str, wv_cl: [f64; 2], wv_cd: [f64; 2], ratio: [f64; 2]) {
    let s = bound_leg_split(case);
    let r = (s.d_u + s.wv_u) / s.naive;
    println!(
        "{case}: wings CL {:.5}, bodies' change {:.4e} (x velocity alone {:.3e}); \
         LNFLD_WV adds CL {:.4e} (u part {:.4e}), CD {:.4e}; naive 2u {:.4e}, ratio {r:.3}",
        s.cl, s.d_all, s.d_u, s.wv_cl, s.wv_u, s.wv_cd, s.naive
    );
    assert!(
        (wv_cl[0]..wv_cl[1]).contains(&s.wv_cl),
        "{case}: {}",
        s.wv_cl
    );
    assert!(
        (wv_cd[0]..wv_cd[1]).contains(&s.wv_cd),
        "{case}: {}",
        s.wv_cd
    );
    assert!((ratio[0]..ratio[1]).contains(&r), "{case}: {r}");
    // The x velocity's effect through the circulation is small and
    // opposite to the naive estimate.
    assert!(s.d_u < 0.0 && s.d_u.abs() < 0.07 * s.d_all.abs(), "{case}");
}

#[test]
fn bd() {
    check("bd", [9.0e-4, 9.4e-4], [1.4e-4, 1.8e-4], [0.43, 0.47]);
}

#[test]
fn supra() {
    check("supra", [3.8e-5, 4.4e-5], [2.8e-4, 3.2e-4], [-0.19, -0.15]);
}
