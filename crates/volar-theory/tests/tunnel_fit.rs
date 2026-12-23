//! T486: the T485 expansion `v = 1 − a/N − b ln N/N² + c/N²` (N image
//! pairs of the far side wall, N 16, 32, 64, 128) on other tunnels, each
//! against a 2D reference on the lattice's own chordwise positions (2
//! equal panels, `Cspace 0`, so the chordwise discretization cancels):
//! a `CLAF 0.8` plate ([`lumped_plate_lift_slope`] on `cspacer`'s moved
//! control points), a plate one chord under a free surface
//! ([`free_surface_flat_plate_2d`]) and a biplane with gap 0.5 c and
//! stagger 0.25 c ([`plates_flat_2d`]).
//!
//! Findings:
//! - The fitted limit is 1 within 6e-8 for `CLAF` (the row's 1e-7), 5e-6
//!   under the free surface and 1.0e-6 and 1.2e-6 for the biplane's
//!   plates: the larger the `1/N` term, the more higher-order terms the
//!   four points leave. Richardson in `1/N` alone leaves up to 1.1e-4
//!   under the surface.
//! - The `1/N` coefficient follows the lift slope of the tip vortices'
//!   source: `a` = 0.2000 = 0.25 `cl_α/2π` for `CLAF` (0.800), 0.4716 =
//!   0.498 `cl_α/2π` under the surface (the surface image doubles the far
//!   tips, T465), and 0.3718 and 0.3717 for the two plates, 0.25 times the
//!   pair's total `cl_α/2π` within 1%: each plate feels both plates' far
//!   tip vortices.

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_geom::spacing::cspacer;
use volar_io::avl::parse_avl;
#[cfg(feature = "theory-slow")]
use volar_theory::analytic::plates_flat_2d;
use volar_theory::analytic::{free_surface_flat_plate_2d, lumped_plate_lift_slope};

/// Plates `(x, z)` between side walls with `n` image pairs; header line 3
/// `sym`; CLAF `claf`; returns each plate's cl_alpha.
fn tunnel(plates: &[(f64, f64)], sym: &str, claf: f64, n: u32, nc: u32) -> Vec<f64> {
    let at = |a: f64| {
        let mut s = format!("T\n0.0\n{sym}\n1.0 1.0 2.0\n0.25 0.0 0.0\n");
        for (k, &(x, z)) in plates.iter().enumerate() {
            let sec =
                |y: f64, m: u32| format!("SECTION\n{x} {y} {z} 1.0 0.0 {m} 0.0\nCLAF\n{claf}\n");
            s += &format!(
                "SURFACE\nTest{k}\n{nc} 0.0\nCOMPONENT\n1\n{}{}SURFACE\nImages{k}\n{nc} 0.0\nCOMPONENT\n1\n{}{}",
                sec(0.0, 1),
                sec(1.0, 1),
                sec(1.0, 2 * n),
                sec(1.0 + 2.0 * f64::from(n), 2 * n)
            );
        }
        let f = parse_avl(&s).unwrap();
        let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
        let op = OperatingPoint {
            alpha: a,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        let sol = solve(&f, &mesh, &op, &[]).unwrap();
        (0..plates.len())
            .map(|k| sol.surfaces[2 * k].cl)
            .collect::<Vec<f64>>()
    };
    let h = 1e-4;
    let (p, m) = (at(h), at(-h));
    p.iter()
        .zip(&m)
        .map(|(p, m)| (p - m) / (2.0 * h.sin()))
        .collect()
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

const PAIRS: [u32; 4] = [16, 32, 64, 128];

#[test]
fn claf_plate_fits_to_its_model() {
    let c = cspacer(2, 0.0, 0.8);
    let model = lumped_plate_lift_slope(&c.vortex, &c.control);
    let pts: Vec<(u32, f64)> = PAIRS
        .iter()
        .map(|&n| (n, tunnel(&[(0.0, 0.0)], "1 0 0.0", 0.8, n, 2)[0] / model))
        .collect();
    let f = fit(&pts, true);
    println!("CLAF 0.8: fit {f:?}, model/2pi {:.6}", model / (2.0 * PI));
    assert!((f[0] - 1.0).abs() < 1e-7, "{f:?}");
    let a_expected = 0.25 * model / (2.0 * PI);
    assert!((f[1] / a_expected - 1.0).abs() < 2e-3, "{f:?} {a_expected}");
}

#[test]
fn free_surface_plate_fits_to_its_image_reference() {
    let r = free_surface_flat_plate_2d(1.0, 2).0;
    let pts: Vec<(u32, f64)> = PAIRS
        .iter()
        .map(|&n| (n, tunnel(&[(0.0, 0.0)], "1 -1 1.0", 1.0, n, 2)[0] / r))
        .collect();
    let f = fit(&pts, true);
    let rich: Vec<f64> = pts
        .windows(2)
        .map(|w| 2.0 * w[1].1 - w[0].1 - 1.0)
        .collect();
    println!("free surface: fit {f:?}, Richardson {rich:?}");
    assert!((f[0] - 1.0).abs() < 1e-5, "{f:?}");
    assert!(rich.iter().any(|r| r.abs() > 1e-4), "{rich:?}");
    // Twice the side-wall gap: the surface image doubles the far tips.
    let ratio = f[1] / (0.25 * r / (2.0 * PI));
    assert!((ratio - 2.0).abs() < 0.01, "{ratio}");
}

/// Two plates at N 128 (1028 vortices): in the slow set.
#[cfg(feature = "theory-slow")]
#[test]
fn biplane_fits_to_its_two_plate_reference() {
    let plates = [(0.0, 0.0), (0.25, -0.5)];
    let r = plates_flat_2d(&plates, None, 2);
    let l: Vec<Vec<f64>> = PAIRS
        .iter()
        .map(|&n| tunnel(&plates, "1 0 0.0", 1.0, n, 2))
        .collect();
    let total = (r[0].0 + r[1].0) / (2.0 * PI);
    for i in 0..2 {
        let pts: Vec<(u32, f64)> = PAIRS
            .iter()
            .zip(&l)
            .map(|(&n, v)| (n, v[i] / r[i].0))
            .collect();
        let f = fit(&pts, true);
        println!(
            "biplane plate {i}: fit {f:?}, 0.25 total {:.4}",
            0.25 * total
        );
        assert!((f[0] - 1.0).abs() < 2e-6, "{i}: {f:?}");
        assert!(
            (f[1] / (0.25 * total) - 1.0).abs() < 0.01,
            "{i}: {f:?} {total}"
        );
    }
}
