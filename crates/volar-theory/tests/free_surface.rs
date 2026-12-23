//! T436: a wing under a constant-pressure plane (AVL's `IZsym = −1`, an
//! image with the SAME circulation: a free surface at high Froude number,
//! or an open-jet boundary) against the method of images, beside ground
//! effect (`IZsym = 1`, T417), on an elliptic wing (AR 6, span 2) at
//! heights h/b 0.05 to 1 from the plane.
//!
//! The wing and its same-sign image are an unstaggered biplane of gap
//! 2h with equal lifts, so Prandtl's factor gives the Trefftz-plane drag:
//! `CDi/CL² = (1 + σ(2h/b))` times the free-air value ([`biplane_sigma`]);
//! ground effect is the opposite-sign image, `1 − σ` (Wieselsberger's
//! form). The lift slope estimate is Helmbold's at the effective aspect
//! ratio `AR/(1 ± σ)`.
//!
//! Findings (8 chordwise vortices, 16 strips per half wing):
//! - Free surface: the drag factor is within 0.7% of `1 + σ` at every
//!   height (32 strips: 0.3%). Ground: up to 12% below `1 − σ` at
//!   h/b 0.05 (the load is far from elliptic so close to the ground),
//!   within 2% from h/b 0.2.
//! - The two images act oppositely at every height: less lift and more
//!   drag under the free surface. Their drag factors add up to 2 within
//!   5e-3 from h/b 0.2 (to 1e-4 at h/b 0.5): the image's effect is
//!   linear in its sign there.
//! - Free-surface lift slope against Helmbold at `AR/(1 + σ)`: 13% and
//!   5.2% low at h/b 0.05 and 0.1 (the lifting surface feels the image
//!   along its chord, as for ground effect in T417; the row's 5% fails
//!   at h/b 0.1), within 1% from h/b 0.2.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{biplane_sigma, helmbold_lift_slope};
use volar_theory::wings::EllipticWing;

const AR: f64 = 6.0;
const HEIGHTS: [f64; 6] = [0.05, 0.1, 0.2, 0.3, 0.5, 1.0];

/// Elliptic half wing (y symmetry) of span 2 with z-image flag `izsym`
/// at the plane z = −`h`.
fn text(izsym: i32, h: f64) -> String {
    let w = EllipticWing {
        aspect_ratio: AR,
        span: 2.0,
        intervals: 16,
        n_span: 1,
        n_chord: 8,
        ..Default::default()
    };
    let t = w.avl_text().unwrap();
    assert!(t.contains("1 0 0.0\n"));
    t.replacen("1 0 0.0\n", &format!("1 {izsym} {}\n", -h), 1)
}

/// `(CL_α, CDi/CL²)`: lift slope by central differences at α = ±0.02,
/// Trefftz-plane drag factor at α = 0.02.
fn run(text: &str) -> (f64, f64) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let at = |alpha: f64| {
        let op = OperatingPoint {
            alpha,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        solve(&f, &mesh, &op, &[]).unwrap()
    };
    let (p, m) = (at(0.02), at(-0.02));
    let ff = p.far_field.value;
    (
        (p.totals.loads.cl - m.totals.loads.cl) / 0.04,
        ff.cd / (ff.cl * ff.cl),
    )
}

#[test]
fn free_surface_and_ground_against_images() {
    let (a0, k0) = run(&text(0, 0.0));
    let helmbold = |ar: f64| helmbold_lift_slope(ar, 1.0) / helmbold_lift_slope(AR, 1.0);
    let (mut last_free, mut last_sum) = (0.0, f64::INFINITY);
    for hb in HEIGHTS {
        let h = 2.0 * hb;
        let sigma = biplane_sigma(2.0 * hb);
        let (af, kf) = run(&text(-1, h));
        let (ag, kg) = run(&text(1, h));
        let (lift_f, drag_f) = (af / a0, kf / k0);
        let (lift_g, drag_g) = (ag / a0, kg / k0);
        // Images act oppositely.
        assert!(lift_f < 1.0 && drag_f > 1.0, "h/b {hb}: {lift_f} {drag_f}");
        assert!(lift_g > 1.0 && drag_g < 1.0, "h/b {hb}: {lift_g} {drag_g}");
        // Prandtl's biplane factor for the same-sign image.
        assert!(
            (drag_f / (1.0 + sigma) - 1.0).abs() < 0.007,
            "h/b {hb}: {drag_f} against {}",
            1.0 + sigma
        );
        // Ground: below 1 − σ, close from h/b 0.2.
        let g = drag_g / (1.0 - sigma) - 1.0;
        assert!(g < 0.0 && g > -0.13, "h/b {hb}: {g}");
        if hb >= 0.2 {
            assert!(g > -0.02, "h/b {hb}: {g}");
        }
        // The two drag factors add to 2 once the image is weak.
        let sum = (drag_f + drag_g - 2.0).abs();
        assert!(sum < last_sum, "h/b {hb}: {sum}");
        last_sum = sum;
        if hb >= 0.2 {
            assert!(sum < 5e-3, "h/b {hb}: {sum}");
        }
        // Lift slope: the effective aspect ratio estimate.
        let est = helmbold(AR / (1.0 + sigma));
        let r = lift_f / est - 1.0;
        if hb >= 0.2 {
            assert!(r.abs() < 0.01, "h/b {hb}: {lift_f} against {est}");
        } else {
            assert!(r < -0.04 && r > -0.15, "h/b {hb}: {lift_f} against {est}");
        }
        // Free air is the limit far from the plane.
        assert!(lift_f > last_free, "h/b {hb}: {lift_f}");
        last_free = lift_f;
    }
    assert!(1.0 - last_free < 0.01, "h/b 1: {last_free}");
}
