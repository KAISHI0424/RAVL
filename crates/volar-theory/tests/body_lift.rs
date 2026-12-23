//! T2012: how much the bodies of bd and supra change the wing lift, at
//! α = 5°, against lifting-line theory driven by the body's flow.
//!
//! AVL's surfaces feel a body only through the normalwash it adds at the
//! control points (the body velocity at the bound legs is left out of the
//! forces, `LNFLD_WV` off; T2008), so the "dynamic-pressure" part of a
//! body's effect is absent and only the angle change counts. The test
//! solves each sample with and without its `BODY` blocks and compares the
//! change in the wings' CL (right and image surfaces) with:
//!
//! - lifting-line theory ([`analytic::lifting_line_lift`], 320 terms)
//!   with each strip's angle change `Δα` = the body normalwash at its
//!   control points averaged with thin-airfoil weights `(1 − cos θ) dθ / π`
//!   (`x = c (1 − cos θ)/2`; Abbott and von Doenhoff §4.3, the zero-lift
//!   angle of a cambered section), interpolated linearly across the span;
//! - strip theory (`2π Δα` per strip, no induced relief).
//!
//! Findings:
//! - The bodies reduce the wing lift (bd −3.52e-3, supra −1.39e-3 on
//!   Sref). It is the displacement flow that does it: under both wings
//!   the pod narrows, so its sources draw the flow in and down. The
//!   crossflow part, a downwash only where |y| < Δz and an upwash
//!   further out, adds lift: it is −0.44 (bd) and −0.72 (supra) times the
//!   total change in strip theory. The tails gain lift (the wing's
//!   downwash weakens), bd +7.2e-4, supra +1.6e-4.
//! - Lifting line with thin-airfoil weights: bd 9.4% above AVL's change,
//!   supra 2.0% below. Strip theory: 22% and 10% above.
//! - With a plain chord average of the normalwash instead, lifting line
//!   is 33% low on bd and 28% high on supra: the body's flow varies a lot
//!   along the root chord, and its trailing part counts more.

use volar_theory::body_field::lift_change;

fn check(name: &str, ll: [f64; 2], strip: [f64; 2], plain_off: f64, share: [f64; 2]) {
    let c = lift_change(name);
    let (a, b, p, s) = (
        c.lifting_line / c.d_wing,
        c.strip / c.d_wing,
        c.lifting_line_plain / c.d_wing,
        c.d_rest,
    );
    println!(
        "{name}: wings dCL {:.4e}, rest {s:.3e}; lifting line / AVL {a:.4}, strip {b:.4}, plain-average lifting line {p:.4}, crossflow share {:.3}",
        c.d_wing, c.cross_share
    );
    assert!(c.d_wing < 0.0 && s > 0.0, "{name}");
    assert!((ll[0]..ll[1]).contains(&a), "{name}: {a}");
    assert!((strip[0]..strip[1]).contains(&b), "{name}: {b}");
    assert!((p - 1.0).abs() > plain_off, "{name}: {p}");
    assert!(
        (share[0]..share[1]).contains(&c.cross_share),
        "{name}: {}",
        c.cross_share
    );
}

#[test]
fn bd() {
    check("bd", [1.08, 1.11], [1.20, 1.24], 0.3, [-0.46, -0.42]);
}

#[test]
fn supra() {
    check("supra", [0.97, 0.99], [1.08, 1.12], 0.25, [-0.74, -0.69]);
}
