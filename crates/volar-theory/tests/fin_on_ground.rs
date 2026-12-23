//! T2105: a fin standing on the ground plane.
//!
//! The fin of T2104 alone (chord 0.2, height 0.3: aspect ratio 1.5)
//! with AVL's ground plane (`IZsym` 1) at its root (gap 0) and 0.05 and
//! 0.1 fin heights below it. `CY_β` (α = 0, β = ±0.01) over free air
//! against the fin and its image across the gap in a discrete lifting
//! line (T2104; at gap 0 a fin of twice the aspect ratio) and, at gap 0,
//! against Helmbold's slope at twice the aspect ratio over that at the
//! fin's own (`analytic::helmbold_lift_slope`).
//!
//! Findings:
//! - Standing on the ground (gap 0) the fin's `CY_β` rises ×1.556: the
//!   fin and its image are one surface of twice the aspect ratio, whose
//!   root trailing legs cancel. Helmbold's slope ratio at aspect ratios
//!   3 and 1.5 gives ×1.606 (3.2% high); the discrete lifting line only
//!   ×1.387 (10.9% low: the row's 3% fails, recorded), as lifting-line
//!   theory overestimates the slope of the AR 1.5 fin more than that of
//!   the AR 3 pair.
//! - A small gap undoes most of it: ×1.124 at 0.05 and ×1.084 at 0.1 fin
//!   heights (image line ×1.110 and ×1.078, 1.2% and 0.5% low), as the
//!   root trailing legs no longer cancel.

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::helmbold_lift_slope;

const C_W: f64 = 0.25;
const C_F: f64 = 0.2;
const H_F: f64 = 0.3;
const X_F: f64 = 1.0;
const NC: usize = 8;

/// The fin alone's `CY_β` per radian, ground `gap` fin heights below
/// its root (None: free air).
fn cy_beta(gap: Option<f64>) -> f64 {
    let header = match gap {
        Some(g) => format!("0 1 {}", -g * H_F),
        None => "0 0 0.0".to_string(),
    };
    let text = format!(
        "F\n0.0\n{header}\n{} {C_W} 2.0\n{} 0.0 0.0\n\
         SURFACE\nFin\n{NC} 0.0 16 1.0\nSECTION\n{X_F} 0.0 0.0 {C_F} 0.0\nSECTION\n{X_F} 0.0 {H_F} {C_F} 0.0\n",
        2.0 * C_W,
        0.25 * C_W,
    );
    let file = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&file, Path::new("."), false).unwrap();
    let at = |beta: f64| {
        let op = OperatingPoint {
            alpha: 0.0,
            beta,
            wrot: Vec3::ZERO,
            delcon: vec![],
            mach: 0.0,
            xyz_ref: file.header.xyz_ref,
            cdref: 0.0,
        };
        solve(&file, &mesh, &op, &[]).unwrap().totals.loads.cy
    };
    (at(0.01) - at(-0.01)) / 0.02
}

/// The fin's side force (per unit sideslip, arbitrary units) from a
/// discrete lifting line of `n` horseshoes on the fin, with its mirror
/// image across a ground `h` below the root (None: free air).
fn fin_line(h: Option<f64>, n: usize) -> f64 {
    let z0 = h.unwrap_or(0.0);
    let edges: Vec<f64> = (0..=n)
        .map(|k| z0 + H_F * (1.0 - (PI * k as f64 / n as f64).cos()) / 2.0)
        .collect();
    let mids: Vec<f64> = (0..n).map(|k| 0.5 * (edges[k] + edges[k + 1])).collect();
    let leg = |zc: f64, zl: f64| 1.0 / (zc - zl);
    let mut a = vec![vec![0.0; n + 1]; n];
    let half = PI * C_F; // a0 c/2
    for (i, row) in a.iter_mut().enumerate() {
        let zc = mids[i];
        for (j, cell) in row.iter_mut().take(n).enumerate() {
            let mut k = leg(zc, edges[j]) - leg(zc, edges[j + 1]);
            if h.is_some() {
                k += leg(zc, -edges[j + 1]) - leg(zc, -edges[j]);
            }
            *cell = half * k / (4.0 * PI);
        }
        row[i] += 1.0;
        row[n] = half;
    }
    let gamma = solve_dense(a);
    gamma
        .iter()
        .enumerate()
        .map(|(k, g)| g * (edges[k + 1] - edges[k]))
        .sum()
}

/// Gaussian elimination with partial pivoting on the augmented matrix.
fn solve_dense(mut a: Vec<Vec<f64>>) -> Vec<f64> {
    let n = a.len();
    for c in 0..n {
        let p = (c..n)
            .max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))
            .unwrap();
        a.swap(c, p);
        let pivot = a[c].clone();
        for row in a.iter_mut().skip(c + 1) {
            let f = row[c] / pivot[c];
            for (x, y) in row.iter_mut().zip(&pivot).skip(c) {
                *x -= f * y;
            }
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|j| a[i][j] * x[j]).sum();
        x[i] = (a[i][n] - s) / a[i][i];
    }
    x
}

#[test]
fn fin_on_the_ground_plane() {
    let free = cy_beta(None);
    let free_line = fin_line(None, 200);
    let helmbold = helmbold_lift_slope(2.0 * H_F / C_F, 1.0) / helmbold_lift_slope(H_F / C_F, 1.0);
    println!("free air: CY_b {free:.5}; Helmbold gain at twice the aspect ratio {helmbold:.4}");
    assert!(
        (free + 0.24250).abs() < 2e-5 && (helmbold - 1.6056).abs() < 1e-4,
        "{free} {helmbold}"
    );
    // (gap, AVL gain, image line)
    let want = [
        (0.0, 1.5558, 1.3866),
        (0.05, 1.1240, 1.1102),
        (0.1, 1.0835, 1.0776),
    ];
    for (gap, w_gain, w_model) in want {
        let gain = cy_beta(Some(gap)) / free;
        let model = fin_line(Some(gap * H_F), 200) / free_line;
        println!("gap {gap}: AVL gain {gain:.4}, image line {model:.4}");
        assert!(
            (gain - w_gain).abs() < 2e-4 && (model - w_model).abs() < 2e-4,
            "{gap}: {gain} {model}"
        );
        if gap == 0.0 {
            // Helmbold within 4% (the line is 11% low: recorded).
            assert!((helmbold / gain - 1.0).abs() < 0.04, "{gain}");
        } else {
            assert!((model / gain - 1.0).abs() < 0.015, "{gap}");
        }
    }
}
