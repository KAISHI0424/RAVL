//! T2026: how much of bd's wing lift the fuselage pod's ground image
//! takes, against lifting-line theory driven by the image's flow.
//!
//! For a ground plane 0.5, 1, 2 and 3 pod diameters below the pod axis,
//! the test solves bd with and without its body, in free air and with
//! the ground, at α = 5° (`volar_theory::body_field::image_body_lift`).
//! The image's part of the lift change is the body's change with the
//! ground minus its change in free air. The theory is Prandtl's lifting
//! line (`analytic::lifting_line_lift`) driven by the angle change the
//! image body induces on each strip (the body field with the ground
//! minus free air, thin-airfoil chord weights `(1 − cos θ)` as in T2012).
//! The lifting line has no image of the wing itself.
//!
//! Findings:
//! - The image body takes lift from the wing, more than doubling the
//!   pod's free-air loss at h/D = 0.5 (−0.0043 on top of −0.0035) and
//!   adding a fifth of it at h/D = 3.
//! - Lifting line driven by the image's flow gives 0.98, 0.94, 0.90 and
//!   0.83 of that part at h/D = 0.5, 1, 2 and 3.
//! - The plain difference also holds the wing's own ground effect acting
//!   on the pod's free-air loss: the bare wing's CL is 1.17 times its
//!   free-air value at h/D = 0.5 and 1.05 times at h/D = 3. If the whole
//!   body effect is scaled by that factor (`d_ground / k − d_free`), the
//!   lifting line overshoots by 18-32%, more than its 9% in free air
//!   (T2012). A local twist near the root gains less from ground effect
//!   than the whole wing does, so neither split is exact; the truth lies
//!   between, and a lifting line with the wing's ground image would be
//!   needed to separate the two.

use volar_theory::body_field::image_body_lift;

#[test]
fn bd_image_body_lift_is_lifting_line() {
    let hs = image_body_lift("bd");
    let mut last = f64::NEG_INFINITY;
    for h in &hs {
        let plain = h.lifting_line / h.d_image;
        let scaled = h.lifting_line / (h.d_ground / h.k - h.d_free);
        println!(
            "h/D {:.1}: free {:.6} ground {:.6} image {:.6} k {:.4}; \
             lifting line {:.6}: plain {plain:.4}, scaled {scaled:.4}",
            h.hd, h.d_free, h.d_ground, h.d_image, h.k, h.lifting_line
        );
        // The image takes lift, less with height.
        assert!(h.d_image < 0.0 && h.d_free < 0.0, "{h:?}");
        assert!(h.d_image > last, "{} {last}", h.d_image);
        last = h.d_image;
        assert!(h.k > 1.0, "{}", h.k);
        assert!((plain - 1.0).abs() < 0.18, "{plain}");
        assert!(scaled > 1.0 && scaled < 1.35, "{scaled}");
    }
    // The plain split's gap grows with height (the wing's own ground
    // effect on the free-air loss weighs more as the image weakens).
    let r: Vec<f64> = hs.iter().map(|h| h.lifting_line / h.d_image).collect();
    assert!(r.windows(2).all(|w| w[1] < w[0]), "{r:?}");
}
