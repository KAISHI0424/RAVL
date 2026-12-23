//! T2044: the second-order lift of a flat plate in AVL's closed 2D tunnel.
//!
//! The tunnel of T464: a plate of chord 1 midway between walls a height
//! H apart, made in AVL from the plate (`Test0`, 1 strip, 4 chordwise
//! vortices), K explicit image plates above it at z = kH with incidence
//! (−1)^k θ (each wall reflection flips the circulation), the lower wall
//! as AVL's ground plane (`IZsym = 1` at z = −H/2), and N spanwise image
//! strips per level beside a y-symmetry plane so the flow is 2D. The
//! plates are turned by section incidence θ = ±1° (not α, which cannot
//! alternate between levels): the odd part of `Test0`'s CL gives `cl_θ`,
//! the even part the second-order lift `cl_θθ` (`cl ≈ cl_θ θ + cl_θθ θ²`).
//!
//! Theory: `analytic::plates_incidence_2d`, the 2D lumped-vortex plates
//! of the same truncated array (K + 1 plates and the ground image),
//! solved together at the finite angle. AVL keeps the panels on the
//! chord line and turns only the normal, so the tangency condition
//! picks up the induced streamwise velocity (`u sin θ`), and the
//! Kutta-Joukowski force uses the local speed (`Γ (1 + u)`). Both are
//! second order where the images induce `u`, and the two parts are about
//! equal: the force part alone (T2040's model) is half of AVL's.
//!
//! Findings:
//! - `cl_θ` matches the 2D model to 0.06%.
//! - `cl_θθ` is positive and follows the 2D model of the truncated
//!   array: within 0.2% at K = 1 and 1.5% at K = 5 with N = 64 side
//!   strips. With N = 16 it is 1% to 22% low, more for more levels and
//!   larger H (the far plates feel the finite span), and it does not
//!   depend on θ (1° and 2° agree to 0.1%).
//! - `cl_θθ` falls about as 1/K: the full image row of a closed tunnel
//!   is symmetric about the plate, so its `u` and `cl_θθ` vanish there;
//!   the second-order lift of a truncated AVL tunnel is the leftover of
//!   the missing images, not a property of the tunnel.

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::plates_incidence_2d;

/// The truncated tunnel of height `h` with `k_max` explicit image plates
/// and `n` image strips per side at incidence `theta` (degrees).
fn tunnel(h: f64, k_max: u32, n: u32, theta: f64) -> String {
    let mut s = format!("T\n0.0\n1 1 {}\n1.0 1.0 2.0\n0.25 0.0 0.0\n", -h / 2.0);
    for k in 0..=k_max {
        let z = f64::from(k) * h;
        let a = if k % 2 == 0 { theta } else { -theta };
        let sec = |y: f64, m: u32| format!("SECTION\n0.0 {y} {z} 1.0 {a} {m} 0.0\n");
        s += &format!(
            "SURFACE\nTest{k}\n4 1.0\nCOMPONENT\n1\n{}{}",
            sec(0.0, 1),
            sec(1.0, 1)
        );
        let m = 2 * n;
        let tip = 1.0 + 2.0 * f64::from(n);
        s += &format!(
            "SURFACE\nImages{k}\n4 1.0\nCOMPONENT\n1\n{}{}",
            sec(1.0, m),
            sec(tip, m)
        );
    }
    s
}

/// AVL's `Test0` lift at incidence `theta` degrees.
fn avl_cl(h: f64, k_max: u32, n: u32, theta: f64) -> f64 {
    let f = parse_avl(&tunnel(h, k_max, n, theta)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let sol = solve(&f, &mesh, &op, &[]).unwrap();
    assert_eq!(f.surfaces[0].name, "Test0");
    sol.surfaces[0].cl
}

/// (odd, even) parts per radian of `cl(±deg)`.
fn split(at: impl Fn(f64) -> f64, deg: f64) -> (f64, f64) {
    let t = deg.to_radians();
    let (p, m) = (at(deg), at(-deg));
    ((p - m) / (2.0 * t), (p + m) / (2.0 * t * t))
}

/// The 2D model of the same array: (cl_θ, cl_θθ) of the plate at z = 0.
fn model(h: f64, k_max: u32) -> (f64, f64) {
    split(
        |deg| {
            let th = deg.to_radians();
            let plates: Vec<(f64, f64, f64)> = (0..=k_max)
                .map(|k| (0.0, f64::from(k) * h, if k % 2 == 0 { th } else { -th }))
                .collect();
            plates_incidence_2d(&plates, Some((-h / 2.0, -1.0)), 4)[0]
        },
        1.0,
    )
}

/// cl_θθ(AVL) / cl_θθ(2D) for each K, checking cl_θ on the way.
fn ratios(c_over_h: f64, n: u32, levels: &[u32]) -> Vec<f64> {
    let h = 1.0 / c_over_h;
    levels
        .iter()
        .map(|&k| {
            let (cla, claa) = split(|deg| avl_cl(h, k, n, deg), 1.0);
            let (ma, maa) = model(h, k);
            assert!(
                (cla / ma - 1.0).abs() < 6e-4,
                "c/H {c_over_h} K {k}: {cla} {ma}"
            );
            assert!(
                claa > 0.0 && maa > 0.0,
                "c/H {c_over_h} K {k}: {claa} {maa}"
            );
            println!("c/H {c_over_h} K {k} N {n}: cl_tt {claa:.5} 2D {maa:.5}");
            claa / maa
        })
        .collect()
}

#[test]
fn second_order_lift_follows_the_truncated_array() {
    // Measured with N = 16: 0.974, 0.890, 0.779 (c/H 0.3) and 0.990,
    // 0.952, 0.890 (c/H 0.5) for K = 1, 3, 5.
    let bands = [(0.3, [0.97, 0.88, 0.77]), (0.5, [0.985, 0.945, 0.88])];
    for (c_over_h, lows) in bands {
        let r = ratios(c_over_h, 16, &[1, 3, 5]);
        for (k, (&ri, lo)) in r.iter().zip(lows).enumerate() {
            assert!(ri > lo && ri < 1.0, "c/H {c_over_h} level {k}: ratio {ri}");
        }
        assert!(r[0] > r[1] && r[1] > r[2], "{r:?}");
    }
}

#[test]
fn second_order_lift_falls_with_more_images() {
    // The 2D model of the truncated array: cl_θθ about halves from K = 1
    // to 3 and falls by a third from 3 to 5, towards the full row's 0.
    for c_over_h in [0.3, 0.5] {
        let h = 1.0 / c_over_h;
        let v: Vec<f64> = [1, 3, 5, 21].iter().map(|&k| model(h, k).1).collect();
        assert!(v.windows(2).all(|w| w[1] < w[0]), "{v:?}");
        assert!((v[1] / v[0] - 0.495).abs() < 0.01, "{v:?}");
        assert!((v[2] / v[1] - 0.667).abs() < 0.01, "{v:?}");
        assert!(v[3] < 0.1 * v[0], "{v:?}");
    }
}

#[test]
fn second_order_lift_does_not_depend_on_the_angle() {
    let h = 1.0 / 0.5;
    let (_, at1) = split(|deg| avl_cl(h, 1, 16, deg), 1.0);
    let (_, at2) = split(|deg| avl_cl(h, 1, 16, deg), 2.0);
    assert!((at2 / at1 - 1.0).abs() < 1e-3, "{at1} {at2}");
}

#[cfg(feature = "theory-slow")]
#[test]
fn second_order_lift_converges_with_side_strips() {
    // Measured with N = 64: 0.998, 0.994, 0.985 (c/H 0.3) and 0.999,
    // 0.997, 0.994 (c/H 0.5).
    for c_over_h in [0.3, 0.5] {
        for (k, ri) in ratios(c_over_h, 64, &[1, 3, 5]).iter().enumerate() {
            assert!(
                ri - 1.0 < 0.0 && ri - 1.0 > -0.016,
                "c/H {c_over_h} level {k}: {ri}"
            );
        }
    }
}
