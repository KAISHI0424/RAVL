//! T464: a two-dimensional flat plate midway between the floor and
//! ceiling of a closed tunnel. The T460 wing (chord 1, from AVL's
//! `IYsym = 1` plane to a side wall at y = 1, the far wall's N image
//! pairs as one more surface to y = 1 + 2N) sits at z = 0; the floor at
//! z = −H/2 is AVL's `IZsym = 1` plane and the ceiling at z = +H/2 is
//! explicit images: copies of both surfaces at z = kH, k = 1..K, with
//! incidence `(−1)^k θ` (the floor reflects them into the rest of the
//! row). α = 0 and θ = ±0.5° (as T437), so the free stream is mirror
//! symmetric. Against [`channel_flat_plate_2d`] (the 2D plate with the
//! full image row) and the classical small-chord correction
//! `cl_α ≈ 2π (1 + 2σ)`, `σ = (π²/48)(c/H)²`.
//!
//! Findings (4 chordwise vortices, 1 strip per unit span, K = 5, N = 16):
//! - The 2D reference gains 1.6%, 3.6%, 9.5% of lift slope at c/H 0.2,
//!   0.3, 0.5; `2σ` is within 1.3% and 3% of that gain at 0.2 and 0.3 and
//!   8% above it at 0.5 (higher-order terms).
//! - The lattice is within 0.07% of the reference's `cl_α` and 0.2% of
//!   its `cm_α` (the walls move the load aft, `cm_α` −0.013 to −0.073),
//!   so the tunnel gain itself is matched to 0.6-4%.
//! - Unlike the open side-wall tunnel (T460) the span gap is small at
//!   N 8 already: the alternating floor and ceiling images cancel most of
//!   the trailing legs' downwash. At c/H 0.3 the tunnel gain overshoots
//!   the full image row by 7.2% with K = 1, 2.4% with K = 3, 1.8% with
//!   K = 5.
//! - 2 chordwise vortices put `cm_α` 0.5% off at c/H 0.2; 8 and 16 agree
//!   to 1e-5 (probe).

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::channel_flat_plate_2d;

/// Wing and side-wall images at z = 0, ceiling images at z = kH up to
/// `k_max`, floor plane at −H/2, incidence `theta` degrees.
fn tunnel(h: f64, k_max: u32, theta: f64, n: u32, nc: u32) -> String {
    let mut s = format!("T\n0.0\n1 1 {}\n1.0 1.0 2.0\n0.25 0.0 0.0\n", -h / 2.0);
    for k in 0..=k_max {
        let z = f64::from(k) * h;
        let a = if k % 2 == 0 { theta } else { -theta };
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

#[test]
fn plate_in_closed_tunnel_matches_image_row() {
    println!("  c/H   ref gain     2 sigma    cl_a/ref   gain/ref   cm_a/ref");
    for c_h in [0.2, 0.3, 0.5] {
        let h = 1.0 / c_h;
        let (cl, cm) = channel_flat_plate_2d(h, 200, 1000);
        let gain = cl / (2.0 * PI) - 1.0;
        let sigma2 = PI * PI / 24.0 * c_h * c_h;
        let (a, m) = lattice(h, 5, 16, 4);
        let lattice_gain = a / (2.0 * PI) - 1.0;
        println!(
            "{c_h:5} {gain:11.5e} {sigma2:11.5e} {:10.5} {:10.4} {:10.4}",
            a / cl,
            lattice_gain / gain,
            m / cm
        );
        // The row: cl_alpha within 1% of the image row, Glauert within 5%
        // for c/H <= 0.3.
        assert!((a / cl - 1.0).abs() < 1e-3, "{c_h}: cl_a {}", a / cl);
        assert!((m / cm - 1.0).abs() < 3e-3, "{c_h}: cm_a {}", m / cm);
        assert!((lattice_gain / gain - 1.0).abs() < 0.05, "{c_h}: gain");
        if c_h <= 0.3 {
            assert!((sigma2 / gain - 1.0).abs() < 0.05, "{c_h}: 2 sigma");
        } else {
            assert!(sigma2 / gain > 1.05, "{c_h}: 2 sigma overshoots at 0.5");
        }
    }
}

#[test]
fn truncated_image_row_overshoots() {
    let h = 1.0 / 0.3;
    let (cl, _) = channel_flat_plate_2d(h, 200, 1000);
    let gain = cl / (2.0 * PI) - 1.0;
    let over = |k| (lattice(h, k, 16, 4).0 / (2.0 * PI) - 1.0) / gain - 1.0;
    let (k1, k3, k5) = (over(1), over(3), over(5));
    println!("c/H 0.3: gain over the image row: K 1 {k1:.4}, K 3 {k3:.4}, K 5 {k5:.4}");
    assert!(
        k1 > 0.05 && k1 > k3 && k3 > k5 && k5 > 0.0,
        "{k1} {k3} {k5}"
    );
}

/// c/H 0.1 with 4 chordwise vortices (1584 vortices).
#[cfg(feature = "theory-slow")]
#[test]
fn plate_in_tall_closed_tunnel() {
    let (cl, cm) = channel_flat_plate_2d(10.0, 200, 1000);
    let (a, m) = lattice(10.0, 5, 16, 4);
    println!("c/H 0.1: cl_a/ref {:.5}, cm_a/ref {:.4}", a / cl, m / cm);
    assert!((a / cl - 1.0).abs() < 1e-3, "cl_a {}", a / cl);
    assert!((m / cm - 1.0).abs() < 5e-3, "cm_a {}", m / cm);
}
