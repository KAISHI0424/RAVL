//! T485: the side-wall tunnel's leftover after Richardson. T460 and T484
//! found that Richardson in `1/N` (N image pairs of the far wall) leaves
//! 1e-5 to 1e-4 of `cl_α/2π`. Here the T460 plate (chord 1, from AVL's
//! `IYsym = 1` plane to the wall at y = 1, 2 cosine chordwise vortices)
//! with N 16, 32, 64, 128 and 1 or 2 strips per unit span.
//!
//! Findings:
//! - The leftover is the span expansion, not the strips: Richardson in
//!   `1/N` leaves 2.0e-5, 1.5e-5, 6.3e-6 for N 16/32, 32/64, 64/128, and
//!   two strips per unit span leave the same 1.3e-5 after a three-point
//!   step (they move `cl_α` by 5e-5 at N 16 and 3e-6 at N 64).
//! - The long wing's tip loads add a logarithm, as in lifting-line theory
//!   for rectangular wings: `cl_α/2π = 1 − a/N − b ln N/N² + c/N²` fits
//!   the four points with the limit 1 within 7e-10 and `a` = 0.250008
//!   (the two far tip vortices, `c/(4N)`). Without the logarithm (powers
//!   of `1/N`, or of `1/s`, s = 1 + 2N) the fitted limit stays 1.8e-6 to
//!   1.9e-6 off.

use std::f64::consts::PI;
use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

fn tunnel(n: u32, nc: u32, ns: u32) -> String {
    let sec = |y: f64, m: u32| format!("SECTION\n0.0 {y} 0.0 1.0 0.0 {m} 0.0\n");
    format!(
        "T\n0.0\n1 0 0.0\n1.0 1.0 2.0\n0.25 0.0 0.0\nSURFACE\nTest\n{nc} 1.0\nCOMPONENT\n1\n{}{}SURFACE\nImages\n{nc} 1.0\nCOMPONENT\n1\n{}{}",
        sec(0.0, ns),
        sec(1.0, ns),
        sec(1.0, 2 * n * ns),
        sec(1.0 + 2.0 * f64::from(n), 2 * n * ns)
    )
}
fn cla(n: u32, nc: u32, ns: u32) -> f64 {
    let f = parse_avl(&tunnel(n, nc, ns)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let at = |a: f64| {
        let op = OperatingPoint {
            alpha: a,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        solve(&f, &mesh, &op, &[]).unwrap().surfaces[0].cl
    };
    let h = 1e-4;
    (at(h) - at(-h)) / (2.0 * h.sin()) / (2.0 * PI)
}
/// Solve the 4 x 4 system `a x = b` (Gaussian elimination).
fn solve4(mut a: [[f64; 5]; 4]) -> [f64; 4] {
    for c in 0..4 {
        let p = (c..4)
            .max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))
            .unwrap();
        a.swap(c, p);
        let pivot = a[c];
        for row in a.iter_mut().skip(c + 1) {
            let f = row[c] / pivot[c];
            for (x, p) in row.iter_mut().zip(pivot).skip(c) {
                *x -= f * p;
            }
        }
    }
    let mut x = [0.0; 4];
    for r in (0..4).rev() {
        let s: f64 = (r + 1..4).map(|k| a[r][k] * x[k]).sum();
        x[r] = (a[r][4] - s) / a[r][r];
    }
    x
}

/// The fitted `[limit, a, b, c]` of `v = limit − a/N − b ln N/N² + c/N²`
/// (`log` true) or `v = limit − a/N + b/N² + c/N³`.
fn fit(pts: &[(u32, f64)], log: bool) -> [f64; 4] {
    let mut m = [[0.0; 5]; 4];
    for (row, &(n, v)) in m.iter_mut().zip(pts) {
        let n = f64::from(n);
        *row = if log {
            [1.0, -1.0 / n, -n.ln() / (n * n), 1.0 / (n * n), v]
        } else {
            [1.0, -1.0 / n, 1.0 / (n * n), 1.0 / (n * n * n), v]
        };
    }
    solve4(m)
}

#[test]
fn leftover_is_the_logarithmic_span_term() {
    let pts: Vec<(u32, f64)> = [16, 32, 64, 128]
        .iter()
        .map(|&n| (n, cla(n, 2, 1)))
        .collect();
    println!("cl_a/2pi: {pts:?}");
    let rich: Vec<f64> = pts
        .windows(2)
        .map(|w| 2.0 * w[1].1 - w[0].1 - 1.0)
        .collect();
    println!("Richardson in 1/N: {rich:?}");
    assert!(rich.iter().all(|&r| r > 5e-6 && r < 3e-5), "{rich:?}");
    let with_log = fit(&pts, true);
    let powers = fit(&pts, false);
    println!("fit with ln N/N^2: {with_log:?}; powers only: {powers:?}");
    assert!((with_log[0] - 1.0).abs() < 1e-8, "{with_log:?}");
    assert!((with_log[1] - 0.25).abs() < 1e-4, "{with_log:?}");
    assert!((powers[0] - 1.0).abs() > 1e-6, "{powers:?}");
}

#[test]
fn strips_do_not_carry_the_leftover() {
    let one: Vec<f64> = [16, 32, 64].iter().map(|&n| cla(n, 2, 1)).collect();
    let two: Vec<f64> = [16, 32, 64].iter().map(|&n| cla(n, 2, 2)).collect();
    let three_point = |v: &[f64]| (8.0 * v[2] - 6.0 * v[1] + v[0]) / 3.0 - 1.0;
    let (r1, r2) = (three_point(&one), three_point(&two));
    println!("three-point Richardson: 1 strip {r1:.2e}, 2 strips {r2:.2e}");
    assert!(r1 > 1e-5 && (r1 - r2).abs() < 1e-6, "{r1} {r2}");
    assert!((one[0] - two[0]).abs() < 1e-4 && (one[2] - two[2]).abs() < 1e-5);
}
