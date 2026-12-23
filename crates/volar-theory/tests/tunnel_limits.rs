//! T487: [`tunnel_limit`] (the T485 four-point fit with a five-point
//! residual) on the side-wall tunnel.
//!
//! Findings:
//! - Flat plate, 2 chordwise vortices, N 8 to 128: limit `cl_α/2π` =
//!   1 within 7e-10 (T485's value, the last four points); the five-point
//!   residual is 1.2e-7, the size of the terms the N 8 point adds.
//! - NACA 2412 and 4412 zero-lift angles (from `cl(0)` and the slope at
//!   ±1e-4 rad), N 4 to 64: the limits are −0.0368286 and −0.0735575 rad
//!   at nc 4 (1.6% and 1.4% beyond thin-airfoil theory) and −0.0362069
//!   and −0.0723191 at nc 8 (0.13% and 0.26% short of it), residuals 2e-8
//!   to 5e-8. T461's "0.1% to 0.4% beyond" at nc 8 came from the secant
//!   between α 0 and 0.05 rad, not from the lattice's limit.

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{naca4_camber_slope, thin_airfoil, tunnel_limit};

/// The T460 plate (chord 1, `IYsym = 1` plane to a wall at y = 1, `n`
/// image pairs to y = 1 + 2n, 1 strip per unit span, `nc` cosine chordwise
/// vortices) with `naca` camber ("" for flat); the `Test` cl at `alpha`.
fn cl(naca: &str, n: u32, nc: u32, alpha: f64) -> f64 {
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
    solve(&f, &mesh, &op, &[]).unwrap().surfaces[0].cl
}

/// Zero-lift angles at N 4..64 (cl(0) over the central slope).
fn zero_lift(naca: &str, nc: u32) -> Vec<(u32, f64)> {
    let h = 1e-4;
    [4u32, 8, 16, 32, 64]
        .iter()
        .map(|&n| {
            let (c0, cp, cm) = (
                cl(naca, n, nc, 0.0),
                cl(naca, n, nc, h),
                cl(naca, n, nc, -h),
            );
            (n, (-c0 * 2.0 * h.sin() / (cp - cm)).atan())
        })
        .collect()
}

#[test]
fn flat_plate_limit_is_two_pi() {
    let h = 1e-4;
    let pts: Vec<(u32, f64)> = [8u32, 16, 32, 64, 128]
        .iter()
        .map(|&n| {
            (
                n,
                (cl("", n, 2, h) - cl("", n, 2, -h)) / (2.0 * h.sin()) / (2.0 * PI),
            )
        })
        .collect();
    let (l, r) = tunnel_limit(&pts);
    println!("flat: limit {l:.12}, residual {r:.1e}");
    assert!((l - 1.0).abs() < 1e-8 && r < 3e-7, "{l} {r}");
}

#[test]
fn cambered_limits_at_four_vortices() {
    for ((naca, m, p), want) in [("2412", 0.02, 0.4), ("4412", 0.04, 0.4)]
        .into_iter()
        .zip([0.0158, 0.0145])
    {
        let (thin, _) = thin_airfoil(|x| naca4_camber_slope(m, p, x), 400);
        let (l, r) = tunnel_limit(&zero_lift(naca, 4));
        let gap = l / thin - 1.0;
        println!("{naca} nc 4: limit {l:.8}, residual {r:.1e}, gap to thin airfoil {gap:.4}");
        assert!(
            r < 1e-7 && (gap - want).abs() < 5e-4,
            "{naca}: {l} {r} {gap}"
        );
    }
}

/// Eight chordwise vortices at N 64 (1032 vortices): in the slow set.
#[cfg(feature = "theory-slow")]
#[test]
fn cambered_limits_at_eight_vortices() {
    for ((naca, m, p), want) in [("2412", 0.02, 0.4), ("4412", 0.04, 0.4)]
        .into_iter()
        .zip([-0.0013, -0.0026])
    {
        let (thin, _) = thin_airfoil(|x| naca4_camber_slope(m, p, x), 400);
        let (l, r) = tunnel_limit(&zero_lift(naca, 8));
        let gap = l / thin - 1.0;
        println!("{naca} nc 8: limit {l:.8}, residual {r:.1e}, gap to thin airfoil {gap:.4}");
        assert!(
            r < 1e-7 && (gap - want).abs() < 2e-4,
            "{naca}: {l} {r} {gap}"
        );
    }
}
