//! T2051: incidence against α under a free surface.
//!
//! T2047's 2D plate (chord 1, 4 equally spaced chordwise vortices, a
//! wing from AVL's `IYsym = 1` plane to a wall at y = 1 and the far
//! wall's 64 image pairs as one more surface) below AVL's
//! constant-pressure plane (`IZsym = −1`, a free surface at infinite
//! Froude number) at h/c 0.1 to 1, turned by section incidence θ = ±1°
//! at α = 0 and by α = ±1° at zero incidence. Odd parts give the slopes,
//! even parts the second-order lift (`cl_θθ`, `cl_αα`).
//!
//! Theory:
//! - α: `analytic::free_surface_flat_plate_2d`. Its `cl_αα` is for a
//!   plate above the plane; below it the image's streamwise velocity,
//!   and so `cl_αα`, changes sign (T2038).
//! - Incidence: `analytic::plates_incidence_2d` with a `+1` image at
//!   `z = h`, which also carries the turned-normal tangency term
//!   `u sin θ` (T2044, T2047).
//!
//! Findings:
//! - Under the surface the side-wall gap is about 0.5/N (T465), so the
//!   values are extrapolated in 1/N from 32 and 64 image pairs; then both
//!   turnings match their 2D models within 0.04% (slopes and second-order
//!   parts) at every height.
//! - Both second-order parts are negative (the image above, with the
//!   plate's own circulation, slows the flow at the plate), and
//!   `cl_θθ/cl_αα` is 1.38 at h/c 0.1, 1.61 at 0.25, 1.82 at 0.5 and
//!   1.94 at 1: like the ground's (T2047: 1.60, 1.75, 1.86, 1.95) it
//!   tends to 2 far away, but it falls faster close to the surface.

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{free_surface_flat_plate_2d, plates_incidence_2d};

const NC: usize = 4;

/// The plate's cl at incidence `theta` and angle of attack `alpha`
/// (degrees), free surface `h` above it.
fn avl_cl(h: f64, pairs: u32, theta: f64, alpha: f64) -> f64 {
    let sec = |y: f64, m: u32| format!("SECTION\n0.0 {y} 0.0 1.0 {theta} {m} 0.0\n");
    let surf = |name: &str, y0: f64, y1: f64, m: u32| {
        format!(
            "SURFACE\n{name}\n{NC} 0.0\nCOMPONENT\n1\n{}{}",
            sec(y0, m),
            sec(y1, m)
        )
    };
    let text = format!(
        "S\n0.0\n1 -1 {h}\n1.0 1.0 2.0\n0.25 0.0 0.0\n{}{}",
        surf("Test", 0.0, 1.0, 1),
        surf("Images", 1.0, 1.0 + 2.0 * f64::from(pairs), 2 * pairs)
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
fn incidence_and_alpha_under_a_free_surface() {
    let rel = |a: f64, b: f64| (a / b - 1.0).abs();
    let mut last = 0.0;
    for (hc, ratio) in [(0.1, 1.3816), (0.25, 1.6081), (0.5, 1.8199), (1.0, 1.9441)] {
        // Richardson in 1/N from 32 and 64 image pairs: under a free
        // surface the side-wall gap is about 0.5/N (T465).
        let rich = |f: &dyn Fn(u32, f64) -> f64| {
            let (a32, b32) = split(|d| f(32, d));
            let (a64, b64) = split(|d| f(64, d));
            println!("  N 32 {a32:.4} {b32:.4}, N 64 {a64:.4} {b64:.4}");
            (2.0 * a64 - a32, 2.0 * b64 - b32)
        };
        let (ti, tii) = rich(&|n, d| avl_cl(hc, n, d, 0.0));
        let (ta, taa) = rich(&|n, d| avl_cl(hc, n, 0.0, d));
        let (mi, mii) =
            split(|d| plates_incidence_2d(&[(0.0, 0.0, d.to_radians())], Some((hc, 1.0)), NC)[0]);
        let (fa, _, faa_above) = free_surface_flat_plate_2d(hc, NC);
        let faa = -faa_above;
        println!(
            "h/c {hc}: incidence {ti:.4} {tii:.4} (2D {mi:.4} {mii:.4}); \
             alpha {ta:.4} {taa:.4} (2D {fa:.4} {faa:.4}); cl_tt/cl_aa {:.4}",
            tii / taa
        );
        assert!(rel(ti, mi) < 5e-4, "h/c {hc}: {ti} {mi}");
        assert!(rel(tii, mii) < 5e-4, "h/c {hc}: {tii} {mii}");
        assert!(rel(ta, fa) < 5e-4, "h/c {hc}: {ta} {fa}");
        assert!(rel(taa, faa) < 5e-4, "h/c {hc}: {taa} {faa}");
        assert!(tii < 0.0 && taa < 0.0, "h/c {hc}: {tii} {taa}");
        let r = tii / taa;
        assert!(
            (r - ratio).abs() < 2e-3 && r > last && r < 2.0,
            "h/c {hc}: {r}"
        );
        last = r;
    }
}
