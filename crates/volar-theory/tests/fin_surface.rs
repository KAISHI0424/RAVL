//! T2108: a fin below a free surface.
//!
//! The fin of T2105 (chord 0.2, height 0.3: aspect ratio 1.5) hanging
//! from its root below AVL's constant-pressure plane (`IZsym` −1), the
//! root 0, 0.05, 0.1 and 0.25 fin heights below the plane: a keel or a
//! rudder under a water surface at high Froude number. `CY_β` (α = 0,
//! β = ±0.01) over free air against a discrete lifting line of the fin
//! and its image across the gap; the constant-pressure image of a vortex
//! normal to the plane carries the opposite circulation, so the image
//! takes load off the fin's root.
//!
//! Findings:
//! - The surface takes side force off the fin: ×0.861 with the root at
//!   the surface, ×0.907, ×0.931 and ×0.964 at gaps of 0.05, 0.1 and
//!   0.25 fin heights (the ground, by contrast, adds: T2105).
//! - The image lifting line gives ×0.876, ×0.915, ×0.935 and ×0.963: its
//!   loss is 11%, 9% and 6% smaller than AVL's at gaps 0 to 0.1 (the
//!   row's 5% fails there, recorded) and the same at 0.25 (0.3%). The
//!   same lifting-line shortfall near the root shows over the ground at
//!   gap 0 (T2105); which part of the lattice causes it is not isolated
//!   here.

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const C_W: f64 = 0.25;
const C_F: f64 = 0.2;
const H_F: f64 = 0.3;
const X_F: f64 = 1.0;
const NC: usize = 8;

/// The fin's `CY_β` per radian, the free surface `gap` fin heights
/// above its root (None: free air).
fn cy_beta(gap: Option<f64>) -> f64 {
    let header = match gap {
        Some(g) => format!("0 -1 {}", g * H_F),
        None => "0 0 0.0".to_string(),
    };
    let text = format!(
        "F\n0.0\n{header}\n{} {C_W} 2.0\n{} 0.0 0.0\n\
         SURFACE\nFin\n{NC} 0.0 16 1.0\nSECTION\n{X_F} 0.0 0.0 {C_F} 0.0\nSECTION\n{X_F} 0.0 {} {C_F} 0.0\n",
        2.0 * C_W,
        0.25 * C_W,
        -H_F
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
/// image of opposite circulation across a constant-pressure plane `h`
/// from the root (None: free air).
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
                k -= leg(zc, -edges[j + 1]) - leg(zc, -edges[j]);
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
fn fin_below_a_free_surface() {
    let free = cy_beta(None);
    let free_line = fin_line(None, 200);
    println!("free air: CY_b {free:.5}");
    assert!((free + 0.24250).abs() < 2e-5, "{free}");
    // (gap, AVL, image line)
    let want = [
        (0.0, 0.8611, 0.8763),
        (0.05, 0.9068, 0.9151),
        (0.1, 0.9305, 0.9348),
        (0.25, 0.9635, 0.9634),
    ];
    for (gap, w_avl, w_line) in want {
        let gain = cy_beta(Some(gap)) / free;
        let model = fin_line(Some(gap * H_F), 200) / free_line;
        println!("gap {gap}: AVL {gain:.4}, image line {model:.4}");
        assert!(
            (gain - w_avl).abs() < 2e-4 && (model - w_line).abs() < 2e-4,
            "{gap}: {gain} {model}"
        );
        // The line's loss within 12% of AVL's (measured), and never more.
        let (loss, line_loss) = (1.0 - gain, 1.0 - model);
        assert!(
            line_loss <= loss * 1.005 && line_loss / loss > 0.88,
            "{gap}"
        );
    }
}
