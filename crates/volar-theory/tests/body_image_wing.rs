//! T2024: how bd's fuselage pod reaches the wing through its ground
//! image, against the image slender-body field.
//!
//! The test puts a ground plane (`IZSYM = 1`) 0.5, 1, 2 and 3 pod
//! diameters below the pod's axis and takes AVL's body velocity at the
//! wing's control points (`WCSRD_U`, `volar_aero::body_velocities`) with the ground
//! minus the same in free air: that is the field of the image body alone.
//! It splits it into the crossflow part (unit free stream along z) and
//! the displacement part (unit free stream along x).
//!
//! Theory (Milne-Thomson, *Theoretical Hydrodynamics*, method of images;
//! Katz & Plotkin §3.3 and §3.5; Ashley & Landahl ch. 6): a plane wall
//! reflects a source line as a source line of the same sign and a
//! doublet line pointing along the wall's normal as one of the opposite
//! sign. So the image's crossflow normalwash is minus
//! [`analytic::doublet_line_velocity`] on the mirrored axis, and its
//! displacement normalwash is [`analytic::source_line_velocity`] there
//! (20 000 midpoint steps each). The computation is
//! `volar_theory::body_field::body_image_wing`, shared with the theory page.
//!
//! The gap at each control point is `|w_avl − w_theory|` over the size
//! `|v|` of the theoretical image velocity there: the normalwash alone
//! crosses zero on the line where the wing passes the image's dipole
//! cone, so a ratio of the w values themselves means nothing near it.
//!
//! Findings:
//! - AVL mirrors the body correctly in the ground plane: the crossflow
//!   image changes sign and the source image keeps it, as theory says.
//! - Beyond 15 body radii from the image axis the image normalwash is
//!   slender-body theory within 0.7% (crossflow) and 0.2% (displacement)
//!   at every height. From 4 radii out the crossflow gap grows to 8%
//!   (h/D = 1) because AVL's body strengths are constant on each of its
//!   11 segments, as in free air (T2009).
//! - At the root strip the image's crossflow normalwash is 0.91 of the
//!   pod's own at h/D = 0.5, 0.54 at 1, 0.20 at 2 and 0.09 at 3 (largest
//!   |w| on the strip): close to the ground the image matters as much as
//!   the body, and it fades roughly as the inverse square of the height.

use volar_theory::body_field::body_image_wing;

#[test]
fn bd_body_image_at_the_wing_is_the_image_slender_body() {
    let hs = body_image_wing("bd");
    let mut last = f64::INFINITY;
    for h in &hs {
        println!(
            "h/D {:.1}: beyond 4R ({} pts) crossflow {:.4} displacement {:.4}; \
             beyond 15R ({} pts) {:.4} {:.4}; root image/own {:.3}",
            h.hd, h.n_near, h.near.0, h.near.1, h.n_far, h.far.0, h.far.1, h.root_ratio
        );
        assert!(h.n_near > 150 && h.n_far > 100, "{} {}", h.n_near, h.n_far);
        assert!(h.far.0 < 0.008 && h.far.1 < 0.003, "{:?}", h.far);
        assert!(h.near.0 < 0.09 && h.near.1 < 0.03, "{:?}", h.near);
        // The image weakens with height.
        assert!(h.root_ratio < last, "{} {last}", h.root_ratio);
        last = h.root_ratio;
    }
}
