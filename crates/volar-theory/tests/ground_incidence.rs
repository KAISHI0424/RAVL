//! T2047: incidence against α in ground effect.
//!
//! The 2D plate of T463 (chord 1, 4 equally spaced chordwise vortices, a
//! wing from AVL's `IYsym = 1` plane to a wall at y = 1 and the far
//! wall's 64 image pairs as one more surface) over AVL's ground plane
//! (`IZsym = 1`) at h/c 0.1 to 1, turned two ways: by section incidence
//! θ = ±1° at α = 0, and by α = ±1° at zero incidence. Odd parts give
//! the slopes, even parts the second-order lift (`cl_θθ`, `cl_αα`).
//!
//! Theory:
//! - α: `analytic::ground_flat_plate_2d` and
//!   `ground_flat_plate_2d_second_order` (T2040): the stream turns, the
//!   normals stay, and the second-order lift is the local-speed force
//!   `2 Σ Γ_i u_i` alone.
//! - Incidence: `analytic::plates_incidence_2d` with the ground image
//!   (T2044): AVL keeps the panels on the chord line and turns only the
//!   normal, so the tangency condition gains `u sin θ` from the image's
//!   streamwise velocity, a second second-order term.
//!
//! Findings:
//! - Both match their 2D models: slopes within 0.01%, `cl_θθ` within
//!   0.02% and `cl_αα` within 0.04% at every height.
//! - The ground's lift in θ² is 1.60 times its lift in α² at h/c 0.1,
//!   1.75 at 0.25, 1.86 at 0.5 and 1.95 at 1: far away the tangency term
//!   equals the force term, close in it is smaller. A wing set at
//!   incidence near the ground loses more lift to the second-order term
//!   than the same wing pitched by α (both terms are negative here).
//! - The odd parts at ±1° differ too (incidence 0.55% higher at h/c 0.1,
//!   0.02% at 1), from third-order terms: at small angles both slopes are
//!   the 2D plate's (lib test `plates_incidence_2d_limits`).
//! - With AVL's usual cosine spacing (`Cspace = 1`) the same plate is
//!   2.4% below the equal-panel model at h/c 0.1, so the check uses equal
//!   panels, as the lumped model does.

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{
    ground_flat_plate_2d, ground_flat_plate_2d_second_order, plates_incidence_2d,
};

const NC: usize = 4;
const PAIRS: u32 = 64;

/// The plate's cl at incidence `theta` and angle of attack `alpha`
/// (degrees), ground `h` below it.
fn avl_cl(h: f64, theta: f64, alpha: f64) -> f64 {
    let sec = |y: f64, m: u32| format!("SECTION\n0.0 {y} 0.0 1.0 {theta} {m} 0.0\n");
    let surf = |name: &str, y0: f64, y1: f64, m: u32| {
        format!(
            "SURFACE\n{name}\n{NC} 0.0\nCOMPONENT\n1\n{}{}",
            sec(y0, m),
            sec(y1, m)
        )
    };
    let text = format!(
        "G\n0.0\n1 1 {}\n1.0 1.0 2.0\n0.25 0.0 0.0\n{}{}",
        -h,
        surf("Test", 0.0, 1.0, 1),
        surf("Images", 1.0, 1.0 + 2.0 * f64::from(PAIRS), 2 * PAIRS)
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
    let sol = solve(&f, &mesh, &op, &[]).unwrap();
    assert_eq!(f.surfaces[0].name, "Test");
    sol.surfaces[0].cl
}

/// (odd, even) parts per radian of `cl(±1°)`.
fn split(at: impl Fn(f64) -> f64) -> (f64, f64) {
    let t = 1f64.to_radians();
    let (p, m) = (at(1.0), at(-1.0));
    ((p - m) / (2.0 * t), (p + m) / (2.0 * t * t))
}

#[test]
fn incidence_and_alpha_in_ground_effect() {
    let rel = |a: f64, b: f64| (a / b - 1.0).abs();
    let mut last_ratio = 0.0;
    for (hc, ratio) in [(0.1, 1.600), (0.25, 1.746), (0.5, 1.861), (1.0, 1.949)] {
        let (ti, tii) = split(|d| avl_cl(hc, d, 0.0));
        let (ta, taa) = split(|d| avl_cl(hc, 0.0, d));
        let (mi, mii) =
            split(|d| plates_incidence_2d(&[(0.0, 0.0, d.to_radians())], Some((-hc, -1.0)), NC)[0]);
        let (ga, _, _) = ground_flat_plate_2d(hc, NC);
        let (gaa, _) = ground_flat_plate_2d_second_order(hc, NC);
        println!(
            "h/c {hc}: incidence {ti:.4} {tii:.4} (2D {mi:.4} {mii:.4}); \
             alpha {ta:.4} {taa:.4} (2D {ga:.4} {gaa:.4}); cl_tt/cl_aa {:.4}",
            tii / taa
        );
        assert!(rel(ti, mi) < 1e-4, "h/c {hc}: {ti} {mi}");
        assert!(rel(tii, mii) < 2e-4, "h/c {hc}: {tii} {mii}");
        // The α slope at ±1° against the small-angle 2D slope: the cubic
        // part is below 1e-4 for α (the stream turns exactly).
        assert!(rel(ta, ga) < 1e-4, "h/c {hc}: {ta} {ga}");
        assert!(rel(taa, gaa) < 5e-4, "h/c {hc}: {taa} {gaa}");
        assert!(tii < 0.0 && taa < 0.0, "h/c {hc}: {tii} {taa}");
        let r = tii / taa;
        assert!((r - ratio).abs() < 2e-3, "h/c {hc}: {r}");
        assert!(r > last_ratio && r < 2.0, "h/c {hc}: {r}");
        last_ratio = r;
    }
}
