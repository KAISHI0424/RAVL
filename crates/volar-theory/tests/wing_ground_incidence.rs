//! T2049: incidence against α on a 3D wing near the ground.
//!
//! The flat rectangular half wings of T2038/T2040 (span 2, 8 chordwise
//! vortices with AVL's cosine spacing, 24 strips per side) at AR 4, 8
//! and 16 over AVL's ground plane at h/c = 0.1, 0.25 and 1, turned by
//! section incidence θ = ±1° at α = 0 (both sections) and by α = ±1° at
//! zero incidence. Odd parts give `CL_θ` and `CL_α`, even parts `CL_θθ`
//! and `CL_αα`.
//!
//! Theory: T2047's 2D ratio `cl_θθ/cl_αα` of the plate over the ground
//! (`analytic::plates_incidence_2d` over
//! `ground_flat_plate_2d_second_order`, 8 panels). AVL turns only the
//! normal for an incidence, so its tangency condition gains `u sin θ`
//! from the images' streamwise velocity on top of the local-speed force
//! both turnings share.
//!
//! Findings:
//! - The 3D ratio follows the 2D one and closes on it as AR grows:
//!   within 2.6% at AR 4, 0.9% at AR 8 and 0.3% at AR 16, always a
//!   little below it (1.62 against 1.64 at AR 8, h/c 0.1).
//! - The slopes at ±1° differ by 0.25% to 0.45% at h/c 0.1 (incidence higher, a
//!   third-order effect as in T2047) and 0.02% at h/c 1.
//! - A wing set at incidence near the ground has about 1.6 to 1.95 times
//!   the second-order lift loss of the same wing pitched by α: a wing's
//!   built-in incidence and its α are not interchangeable in AVL near an
//!   image plane, although they are in free air.

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{ground_flat_plate_2d_second_order, plates_incidence_2d};

/// CL of the AR `ar` wing, ground `hc` chords below, at incidence
/// `theta` and α `alpha` (degrees).
fn run(ar: f64, hc: f64, theta: f64, alpha: f64) -> f64 {
    let c = 2.0 / ar;
    let text = format!(
        "W\n0.0\n1 1 {}\n{} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n8 1.0 24 -2.0\n\
         SECTION\n0.0 0.0 0.0 {c} {theta}\nSECTION\n0.0 1.0 0.0 {c} {theta}\n",
        -hc * c,
        2.0 * c,
        0.25 * c
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: alpha.to_radians(),
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    solve(&f, &mesh, &op, &[]).unwrap().totals.loads.cl
}

/// (odd, even) parts per radian of `cl(±1°)`.
fn split(at: impl Fn(f64) -> f64) -> (f64, f64) {
    let t = 1f64.to_radians();
    let (p, m) = (at(1.0), at(-1.0));
    ((p - m) / (2.0 * t), (p + m) / (2.0 * t * t))
}

#[test]
fn incidence_and_alpha_on_a_wing_near_the_ground() {
    for hc in [0.1, 0.25, 1.0] {
        let (_, mii) =
            split(|d| plates_incidence_2d(&[(0.0, 0.0, d.to_radians())], Some((-hc, -1.0)), 8)[0]);
        let (gaa, _) = ground_flat_plate_2d_second_order(hc, 8);
        let ratio_2d = mii / gaa;
        let mut last = 0.0;
        for (ar, tol) in [(4.0, 0.027), (8.0, 0.01), (16.0, 0.004)] {
            let (ct, ctt) = split(|d| run(ar, hc, d, 0.0));
            let (ca, caa) = split(|d| run(ar, hc, 0.0, d));
            let r = (ctt / caa) / ratio_2d;
            println!(
                "AR {ar} h/c {hc}: CL_t {ct:.4} CL_a {ca:.4} CL_tt {ctt:.4} CL_aa {caa:.4} \
                 ratio {:.4} (2D {ratio_2d:.4})",
                ctt / caa
            );
            assert!(ctt < 0.0 && caa < 0.0, "AR {ar} h/c {hc}: {ctt} {caa}");
            assert!(r < 1.0 && r > 1.0 - tol, "AR {ar} h/c {hc}: {r}");
            assert!(r > last, "AR {ar} h/c {hc}: {r} after {last}");
            last = r;
            let slope_gap = ct / ca - 1.0;
            assert!(
                slope_gap > 0.0 && slope_gap < 5e-3,
                "AR {ar} h/c {hc}: {slope_gap}"
            );
        }
    }
}
