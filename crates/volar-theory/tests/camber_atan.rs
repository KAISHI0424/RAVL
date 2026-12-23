//! T489: is AVL's lattice linear in camber? NACA 1412, 2412, 4412 (and
//! 8412) in the side-wall tunnel (T461 setup, cosine spacing), zero-lift
//! angles reduced over N 4..64 with [`tunnel_limit`].
//!
//! Findings:
//! - The lattice is exactly linear in camber: `cl(0)/m` is the same for
//!   m 1%, 2%, 4% to 1e-15 at any N. AVL tilts each normal by
//!   `atan z'`, and the tangency `w cos θ = −sin θ` (at α = 0) is
//!   `w = −tan θ = −z'`: the `atan` cancels. The row's guess that its cubic
//!   term would bend `α_L0(m)` is wrong; the thin-airfoil integral with
//!   `atan z'` bends 2.3 times as much as the lattice does.
//! - `α_L0/m` still bends with m (nc 4: −1.84205, −1.84143, −1.83894,
//!   −1.82909 for m 1, 2, 4, 8%) because the zero-lift angle itself is an
//!   arctangent: `tan α_L0 = −cl(0)/cl_α` is linear in m, so
//!   `α_L0/m ≈ k (1 − (k m)²/3)` with `k = tan α_L0/m`; the fitted
//!   quadratic coefficient 2.08 (nc 4) and 1.98 (nc 8, 16) equals `|k|³/3`
//!   within 1%.
//! - The lift slope falls with camber by a span term (8e-5 at N 16, 2e-5
//!   at N 64, m 4%), which vanishes in the N limit.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{naca4_camber_slope, thin_airfoil, tunnel_limit};

/// The T460 plate (chord 1, `IYsym = 1` plane to a wall at y = 1, `n`
/// image pairs to y = 1 + 2n, 1 strip per unit span, `nc` cosine chordwise
/// vortices) with `naca` camber ("" for flat); the `Test` cl at `alpha`.
fn loads(naca: &str, n: u32, nc: u32, alpha: f64) -> (f64, f64) {
    let camber = if naca.is_empty() {
        String::new()
    } else {
        format!("NACA\n{naca}\n")
    };
    let sec = |y: f64, m: u32| format!("SECTION\n0.0 {y} 0.0 1.0 0.0 {m} 0.0\n{camber}");
    let s = format!(
        "T\n0.0\n1 0 0.0\n1.0 1.0 2.0\n0.25 0.0 0.0\nSURFACE\nTest\n{nc} 1.0\nCOMPONENT\n1\n{}{}SURFACE\nImages\n{nc} 1.0\nCOMPONENT\n1\n{}{}",
        sec(0.0, 1),
        sec(1.0, 1),
        sec(1.0, 2 * n),
        sec(1.0 + 2.0 * f64::from(n), 2 * n)
    );
    let f = parse_avl(&s).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    (s.surfaces[0].cl, s.surfaces[0].cm.y)
}

/// `tan α_L0` limit of `naca` at `nc` (N 4..64).
fn tan_zero_lift(naca: &str, nc: u32) -> f64 {
    let h = 1e-4;
    let pts: Vec<(u32, f64)> = [4u32, 8, 16, 32, 64]
        .iter()
        .map(|&n| {
            let ((c0, _), (cp, _), (cm, _)) = (
                loads(naca, n, nc, 0.0),
                loads(naca, n, nc, h),
                loads(naca, n, nc, -h),
            );
            (n, -c0 * 2.0 * h.sin() / (cp - cm))
        })
        .collect();
    let (l, r) = tunnel_limit(&pts);
    assert!(r < 1e-7, "{naca}: residual {r}");
    l
}

const CAMBERS: [(&str, f64); 3] = [("1412", 0.01), ("2412", 0.02), ("4412", 0.04)];

#[test]
fn zero_lift_load_is_linear_in_camber() {
    for n in [4u32, 16] {
        let per_m: Vec<f64> = CAMBERS
            .iter()
            .map(|&(naca, m)| loads(naca, n, 4, 0.0).0 / m)
            .collect();
        println!("N {n}: cl(0)/m {per_m:?}");
        for v in &per_m {
            assert!((v / per_m[0] - 1.0).abs() < 1e-9, "N {n}: {per_m:?}");
        }
    }
}

#[test]
fn zero_lift_angle_bends_only_through_its_arctangent() {
    let k: Vec<f64> = CAMBERS
        .iter()
        .map(|&(naca, m)| tan_zero_lift(naca, 4) / m)
        .collect();
    println!("tan(alpha_L0)/m limits: {k:?}");
    for v in &k {
        assert!((v / k[0] - 1.0).abs() < 1e-6, "{k:?}");
    }
    let a: Vec<f64> = CAMBERS
        .iter()
        .zip(&k)
        .map(|(&(_, m), &k)| (k * m).atan() / m)
        .collect();
    let c2 = (a[1] - a[0]) / (0.02f64.powi(2) - 0.01f64.powi(2));
    let cubic = k[0].abs().powi(3) / 3.0;
    let thin_atan = |m: f64| thin_airfoil(|x| naca4_camber_slope(m, 0.4, x).atan(), 400).0 / m;
    let c2_thin = (thin_atan(0.02) - thin_atan(0.01)) / (0.02f64.powi(2) - 0.01f64.powi(2));
    println!(
        "alpha_L0/m {a:?}: quadratic {c2:.4}, |k|^3/3 {cubic:.4}, thin airfoil with atan {c2_thin:.4}"
    );
    assert!((c2 / cubic - 1.0).abs() < 0.01, "{c2} {cubic}");
    assert!(c2_thin / c2 > 2.0, "{c2_thin} {c2}");
}
