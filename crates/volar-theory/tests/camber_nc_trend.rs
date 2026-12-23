//! T488: the cambered section's 2D limit against the chordwise vortex
//! count. NACA 2412 in the side-wall tunnel (T461 setup, cosine spacing,
//! 1 strip per unit span), N 4 to 64 reduced with [`tunnel_limit`]; the
//! zero-lift angle from `cl(0)` over the slope at ±1e-4 rad and `cm_c/4`
//! at α = 0, against thin-airfoil theory (−0.0362547 rad, −0.0531195).
//!
//! Findings (residuals 2e-8 to 4e-8 at every nc):
//!
//! | nc | α_L0 limit | vs theory | cm_c/4 limit | vs theory |
//! |---|---|---|---|---|
//! | 2 | −0.0367798 | +1.45% | −0.0489515 | −7.8% |
//! | 4 | −0.0368286 | +1.58% | −0.0517617 | −2.6% |
//! | 8 | −0.0362069 | −0.13% | −0.0532317 | +0.21% |
//! | 16 | −0.0362398 | −0.04% | −0.0531112 | −0.016% |
//!
//! - The zero-lift angle does not converge monotonically in nc (beyond
//!   theory at 2 and 4, short of it at 8 and 16), so a Richardson step in
//!   nc is not meaningful; nc 16 alone is within 0.04% (the row's 0.1%)
//!   and `cm_c/4` within 0.016%. The NACA camber line's curvature jumps
//!   at its maximum-camber point p = 0.4, which may explain the change
//!   between 4 and 8 (not checked here).
//! - What is left at nc 16 is the same size as AVL's `atan` tilt of the
//!   normals (T430: 0.1-0.4% at this camber) and the discretization; it is
//!   not separated further here.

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

/// `(α_L0 limit, cm_c/4 limit)` of NACA 2412 at `nc`, each with a
/// residual below 1e-7.
fn limits(nc: u32) -> (f64, f64) {
    let h = 1e-4;
    let rows: Vec<(u32, f64, f64)> = [4u32, 8, 16, 32, 64]
        .iter()
        .map(|&n| {
            let ((c0, m0), (cp, _), (cm, _)) = (
                loads("2412", n, nc, 0.0),
                loads("2412", n, nc, h),
                loads("2412", n, nc, -h),
            );
            (n, (-c0 * 2.0 * h.sin() / (cp - cm)).atan(), m0)
        })
        .collect();
    let a: Vec<(u32, f64)> = rows.iter().map(|r| (r.0, r.1)).collect();
    let m: Vec<(u32, f64)> = rows.iter().map(|r| (r.0, r.2)).collect();
    let ((la, ra), (lm, rm)) = (tunnel_limit(&a), tunnel_limit(&m));
    assert!(ra < 1e-7 && rm < 1e-7, "nc {nc}: residuals {ra} {rm}");
    (la, lm)
}

/// `(α_L0, cm_c/4)` gaps to thin-airfoil theory.
fn gaps(nc: u32) -> (f64, f64) {
    let (thin, cm_thin) = thin_airfoil(|x| naca4_camber_slope(0.02, 0.4, x), 400);
    let (a, m) = limits(nc);
    let g = (a / thin - 1.0, m / cm_thin - 1.0);
    println!(
        "nc {nc}: alpha_L0 {a:.8} ({:+.4}%), cm {m:.8} ({:+.4}%)",
        100.0 * g.0,
        100.0 * g.1
    );
    g
}

#[test]
fn coarse_chordwise_limits() {
    let (a2, m2) = gaps(2);
    let (a4, m4) = gaps(4);
    assert!(
        (a2 - 0.0145).abs() < 3e-4 && (m2 + 0.0785).abs() < 1e-3,
        "{a2} {m2}"
    );
    assert!(
        (a4 - 0.0158).abs() < 3e-4 && (m4 + 0.0256).abs() < 1e-3,
        "{a4} {m4}"
    );
}

/// nc 8 and 16 at N 64 (up to 2064 vortices): in the slow set.
#[cfg(feature = "theory-slow")]
#[test]
fn fine_chordwise_limits() {
    let (a8, m8) = gaps(8);
    let (a16, m16) = gaps(16);
    assert!(
        (a8 + 0.0013).abs() < 2e-4 && (m8 - 0.0021).abs() < 3e-4,
        "{a8} {m8}"
    );
    // The row's 0.1% at nc 16.
    assert!(a16.abs() < 1e-3 && m16.abs() < 1e-3, "{a16} {m16}");
    assert!(a16.abs() < a8.abs() && m16.abs() < m8.abs());
}
