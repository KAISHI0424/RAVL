//! T2028: bd's wing in ground effect against a lifting line with the
//! wing's image, and the pod's image lift (T2026) seen through it.
//!
//! For a ground plane 0.5, 1, 2 and 3 pod diameters below bd's pod axis,
//! `volar_theory::body_field::image_body_lift` solves bd at α = 5° with
//! and without its body, in free air and with the ground. The theory is
//! the discrete lifting line with the wing's ground image
//! (`analytic::ground_lifting_line`, Wieselsberger's image wing, 320
//! horseshoes) at the mean height of the wing strips' leading edges,
//! with bd's spanwise chord.
//!
//! Findings:
//! - bd's bare wing gains 16.6% CL at h/D = 0.5 (h/b = 0.063), 12.0% at
//!   1, 7.4% at 2 and 5.3% at 3. The image lifting line gives 8.2%,
//!   7.7%, 6.8% and 6.1%: half of AVL's gain closest to the ground and
//!   a little more than AVL's at h/D = 3.
//! - The gap is the chord-dominated ground effect that a lifting line
//!   leaves out. bd's root chord is 10.5 while the root sits only 2.5
//!   above the ground at h/D = 0.5 (h/c = 0.24). AVL's vortex lattice
//!   images every chordwise vortex, so it sees the ram effect under the
//!   inner wing, which grows quickly as the clearance shrinks. The
//!   polyhedral (the tips rise to z = 10.4) also puts the inner wing
//!   much closer to the ground than the mean height used here.
//! - Seen through the image lifting line (whole body flow with the
//!   ground, minus free air), the pod image's lift change comes out
//!   15-29% larger than AVL's, more than the free-air lifting line's
//!   9% (T2012). The plain free-air estimate of T2026 (0.98 to 0.83) is
//!   closer only because its errors partly cancel.

use volar_theory::body_field::image_body_lift;

#[test]
fn bd_wing_ground_effect_against_the_image_lifting_line() {
    let hs = image_body_lift("bd");
    let (mut last_gain, mut last_hb) = (f64::INFINITY, 0.0);
    for h in &hs {
        let gain = (h.k - 1.0) / (h.k_ll - 1.0);
        let image = h.image_ll_ground / h.d_image;
        println!(
            "h/D {:.1} (h/b {:.4}): AVL k {:.4}, image lifting line {:.4}, \
             gain ratio {gain:.3}; image lift AVL {:.6}, lifting line {:.6} ({image:.4})",
            h.hd, h.h_over_b, h.k, h.k_ll, h.d_image, h.image_ll_ground
        );
        assert!(h.h_over_b > last_hb, "{} {last_hb}", h.h_over_b);
        last_hb = h.h_over_b;
        assert!(h.k_ll > 1.0 && h.k > 1.0, "{} {}", h.k_ll, h.k);
        // AVL's gain over the lifting line's falls with height ...
        assert!(gain < last_gain, "{gain} {last_gain}");
        last_gain = gain;
        // ... from about twice to just below one.
        assert!(gain > 0.85 && gain < 2.1, "{gain}");
        assert!(image > 1.1 && image < 1.32, "{image}");
    }
    assert!(hs[0].k - 1.0 > 1.9 * (hs[0].k_ll - 1.0), "{:?}", hs[0]);
    assert!(hs[3].k < hs[3].k_ll, "{:?}", hs[3]);
}
