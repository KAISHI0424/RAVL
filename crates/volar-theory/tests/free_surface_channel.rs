//! T466: a two-dimensional flat plate midway between a rigid floor and a
//! free surface (a hydrofoil under the surface over a sea bed), depth H.
//! The T460 wing (chord 1, from AVL's `IYsym = 1` plane to a side wall at
//! y = 1, the far wall's N image pairs as one more surface to y = 1 + 2N)
//! sits at z = 0; the floor at z = −H/2 is AVL's `IZsym = 1` plane and the
//! surface at z = +H/2 is explicit images: copies of both surfaces at
//! z = kH, k = 1..K, with incidence `s(k) θ`, s = +, −, −, +, +, ... (the
//! floor reflects them into the rest of the row). α = 0 and θ = ±0.5°.
//! Against [`floor_and_surface_flat_plate_2d`] (the 2D plate with the
//! full mixed image row).
//!
//! Findings (4 chordwise vortices, 1 strip per unit span, K = 5, N = 16):
//! - In linear theory the odd image pairs have opposite signs and cancel
//!   at the plate, so the floor and surface act as a closed tunnel of
//!   twice the depth: the 2D gain is 0.9% and 2.5% at c/H 0.3 and 0.5,
//!   a quarter of the closed tunnel's 3.6% and 9.5% (T464).
//! - The lattice is within 0.12% of the reference's `cl_α` and 1.4% of
//!   its `cm_α`; the span gap is small already at N 8 (0.3%), so the
//!   row's Richardson step is not needed.
//! - Truncating the explicit row alternates about the full row: K 3 is
//!   0.18% above, K 5 0.09% below, K 7 0.08% above (`cm_α` 5%, 1.3%,
//!   0.4%).

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{channel_flat_plate_2d, floor_and_surface_flat_plate_2d};

/// Wing and side-wall images at z = 0, free-surface images at z = kH up
/// to `k_max` (incidence `s(k) theta` degrees), floor plane at −H/2.
fn tunnel(h: f64, k_max: u32, theta: f64, n: u32, nc: u32) -> String {
    let mut s = format!("T\n0.0\n1 1 {}\n1.0 1.0 2.0\n0.25 0.0 0.0\n", -h / 2.0);
    for k in 0..=k_max {
        let z = f64::from(k) * h;
        let a = SURFACE_SIGNS[k as usize] * theta;
        let sec = |y: f64, m: u32| format!("SECTION\n0.0 {y} {z} 1.0 {a} {m} 0.0\n");
        s += &format!(
            "SURFACE\nTest{k}\n{nc} 1.0\nCOMPONENT\n1\n{}{}",
            sec(0.0, 1),
            sec(1.0, 1)
        );
        if n > 0 {
            let m = 2 * n;
            s += &format!(
                "SURFACE\nImages{k}\n{nc} 1.0\nCOMPONENT\n1\n{}{}",
                sec(1.0, m),
                sec(1.0 + 2.0 * f64::from(n), m)
            );
        }
    }
    s
}

/// `Test0` surface `(cl_α, cm_α)` per radian of incidence.
fn lattice(h: f64, k_max: u32, n: u32, nc: u32) -> (f64, f64) {
    let at = |theta: f64| {
        let f = parse_avl(&tunnel(h, k_max, theta, n, nc)).unwrap();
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
        let s = solve(&f, &mesh, &op, &[]).unwrap();
        (s.surfaces[0].cl, s.surfaces[0].cm.y)
    };
    let (clp, cmp) = at(0.5);
    let (clm, cmm) = at(-0.5);
    let step = 1f64.to_radians();
    ((clp - clm) / step, (cmp - cmm) / step)
}

/// Signs `s(k)` of the images at z = kH, k >= 0, of a plate midway
/// between a floor (reflection −) and a free surface (reflection +):
/// +, +, −, −, +, +, ...
const SURFACE_SIGNS: [f64; 8] = [1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0];

#[test]
fn plate_between_floor_and_surface_matches_image_row() {
    println!("  c/H  2D gain   closed-tunnel gain   cl_a/ref   cm_a/ref");
    for c_h in [0.3, 0.5] {
        let h = 1.0 / c_h;
        let (cl, cm) = floor_and_surface_flat_plate_2d(h, 200, 1000);
        let (closed, _) = channel_flat_plate_2d(h, 200, 1000);
        let (a, m) = lattice(h, 5, 16, 4);
        let gain = cl / (2.0 * PI) - 1.0;
        let closed_gain = closed / (2.0 * PI) - 1.0;
        println!(
            "{c_h:5} {gain:9.5} {closed_gain:12.5} {:16.5} {:10.4}",
            a / cl,
            m / cm
        );
        // A free surface on top keeps a quarter of the closed tunnel's gain.
        assert!(
            gain > 0.0 && gain < 0.3 * closed_gain,
            "{c_h}: {gain} {closed_gain}"
        );
        // The row's 1% (here without Richardson: the span gap is small).
        assert!((a / cl - 1.0).abs() < 2e-3, "{c_h}: cl_a {}", a / cl);
        assert!((m / cm - 1.0).abs() < 0.02, "{c_h}: cm_a {}", m / cm);
    }
}

#[test]
fn span_gap_is_small_between_floor_and_surface() {
    let h = 1.0 / 0.3;
    let (cl, _) = floor_and_surface_flat_plate_2d(h, 200, 1000);
    let (a8, _) = lattice(h, 5, 8, 4);
    let (a16, _) = lattice(h, 5, 16, 4);
    println!("c/H 0.3: cl_a/ref N 8 {:.5}, N 16 {:.5}", a8 / cl, a16 / cl);
    assert!((a8 / cl - 1.0).abs() < 4e-3 && (a16 / cl - 1.0).abs() < (a8 / cl - 1.0).abs());
}

/// The explicit image row truncated at K = 3, 5, 7 (up to 1056 vortices):
/// the lattice brackets the full row, alternately above and below.
#[cfg(feature = "theory-slow")]
#[test]
fn image_row_truncation_alternates() {
    let h = 1.0 / 0.5;
    let (cl, cm) = floor_and_surface_flat_plate_2d(h, 200, 1000);
    let r: Vec<(f64, f64)> = [3, 5, 7]
        .iter()
        .map(|&k| {
            let (a, m) = lattice(h, k, 16, 4);
            (a / cl, m / cm)
        })
        .collect();
    println!("c/H 0.5, K 3/5/7: {r:?}");
    assert!(r[0].0 > 1.0 && r[1].0 < 1.0 && r[2].0 > 1.0, "{r:?}");
    assert!(
        (r[2].0 - 1.0).abs() < 1e-3 && (r[2].1 - 1.0).abs() < 5e-3,
        "{r:?}"
    );
    assert!(((r[1].0 + r[2].0) / 2.0 - 1.0).abs() < 2e-4, "{r:?}");
}
